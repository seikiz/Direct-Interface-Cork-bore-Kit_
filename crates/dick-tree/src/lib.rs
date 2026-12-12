//! Tree-structured conversation history compatible with DICK `saves/*.json`,
//! plus cycle-free `MemoryDag` and `MemoryIndex` for logic-safe memory retrieval.

pub mod dag;
pub use dag::{DagEdge, DagError, EdgeKind, MemoryDag, MemoryIndex};

use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum TreeError {
    #[error("node not found: {0}")]
    NodeNotFound(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, TreeError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageNode {
    pub id: String,
    pub role: String,
    pub content: String,
    pub parent_id: Option<String>,
    #[serde(default)]
    pub children_ids: Vec<String>,
    #[serde(default = "now_iso")]
    pub timestamp: String,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
}

fn now_iso() -> String {
    Local::now().to_rfc3339()
}

impl MessageNode {
    pub fn new(
        role: impl Into<String>,
        content: impl Into<String>,
        parent_id: Option<String>,
        metadata: Option<HashMap<String, Value>>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            role: role.into(),
            content: content.into(),
            parent_id,
            children_ids: Vec::new(),
            timestamp: now_iso(),
            metadata: metadata.unwrap_or_default(),
        }
    }

    pub fn speaker(&self) -> Option<&str> {
        self.metadata.get("speaker").and_then(|v| v.as_str())
    }

    pub fn epoch_secs(&self) -> Option<i64> {
        DateTime::parse_from_rfc3339(&self.timestamp)
            .map(|dt| dt.timestamp())
            .ok()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TreeSnapshot {
    pub nodes: HashMap<String, MessageNode>,
    pub root_id: Option<String>,
    pub current_leaf_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TreeManager {
    pub nodes: HashMap<String, MessageNode>,
    pub root_id: Option<String>,
    pub current_leaf_id: Option<String>,
    version: u64,
}

impl TreeManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    fn bump(&mut self) {
        self.version += 1;
    }

    /// Adds a node under `parent_id` (or as root if `parent_id` is None and tree is empty).
    pub fn add_node(
        &mut self,
        role: impl Into<String>,
        content: impl Into<String>,
        parent_id: Option<String>,
        metadata: Option<HashMap<String, Value>>,
    ) -> String {
        let mut node = MessageNode::new(role, content, parent_id.clone(), metadata);
        let id = node.id.clone();

        if let Some(pid) = parent_id.as_ref().filter(|pid| self.nodes.contains_key(*pid)) {
            if let Some(parent) = self.nodes.get_mut(pid) {
                if !parent.children_ids.contains(&id) {
                    parent.children_ids.push(id.clone());
                }
            }
        } else {
            node.parent_id = None;
            if self.root_id.is_none() {
                self.root_id = Some(id.clone());
            }
        }

        self.nodes.insert(id.clone(), node);
        self.current_leaf_id = Some(id.clone());
        self.bump();
        id
    }

    /// Appends a node to the current leaf.
    pub fn append_to_leaf(
        &mut self,
        role: impl Into<String>,
        content: impl Into<String>,
        metadata: Option<HashMap<String, Value>>,
    ) -> String {
        let parent = self.current_leaf_id.clone();
        self.add_node(role, content, parent, metadata)
    }

    /// Updates an existing node's content in-place.
    pub fn edit_node(&mut self, id: &str, new_content: impl Into<String>) -> Result<()> {
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| TreeError::NodeNotFound(id.to_string()))?;
        node.content = new_content.into();
        self.bump();
        Ok(())
    }

    /// Switches `current_leaf_id` to `target_id` (walking down to its latest leaf if it has children).
    pub fn switch_branch(&mut self, target_id: &str) -> Result<String> {
        if !self.nodes.contains_key(target_id) {
            return Err(TreeError::NodeNotFound(target_id.to_string()));
        }
        let mut cur = target_id.to_string();
        let mut visited = HashSet::new();
        while visited.insert(cur.clone()) {
            let next = self
                .nodes
                .get(&cur)
                .and_then(|n| n.children_ids.last())
                .cloned();
            match next {
                Some(child) if self.nodes.contains_key(&child) => cur = child,
                _ => break,
            }
        }
        self.current_leaf_id = Some(cur.clone());
        self.bump();
        Ok(cur)
    }

    /// Deletes a node and its entire subtree, moving `current_leaf_id` to its parent.
    pub fn delete_subtree(&mut self, id: &str) -> Result<Vec<String>> {
        if !self.nodes.contains_key(id) {
            return Err(TreeError::NodeNotFound(id.to_string()));
        }
        let parent_id = self.nodes.get(id).and_then(|n| n.parent_id.clone());
        if let Some(pid) = &parent_id {
            if let Some(parent) = self.nodes.get_mut(pid) {
                parent.children_ids.retain(|c| c != id);
            }
        }

        let mut stack = vec![id.to_string()];
        let mut removed = Vec::new();
        while let Some(cur) = stack.pop() {
            if let Some(node) = self.nodes.remove(&cur) {
                removed.push(cur);
                stack.extend(node.children_ids);
            }
        }

        if self.root_id.as_deref() == Some(id) {
            self.root_id = None;
        }
        if self
            .current_leaf_id
            .as_ref()
            .is_some_and(|leaf| removed.contains(leaf))
        {
            self.current_leaf_id = parent_id;
        }
        self.bump();
        Ok(removed)
    }

    /// Returns the linear chain from root to `leaf_id` (defaults to `current_leaf_id`), cycle-safe.
    pub fn get_chain(&self, leaf_id: Option<&str>) -> Vec<&MessageNode> {
        let mut cur = leaf_id.or(self.current_leaf_id.as_deref());
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        while let Some(id) = cur {
            if !seen.insert(id) {
                break;
            }
            let Some(node) = self.nodes.get(id) else {
                break;
            };
            chain.push(node);
            cur = node.parent_id.as_deref();
        }
        chain.reverse();
        chain
    }

    /// Repairs broken `children_ids` and missing `current_leaf_id` after loading external saves.
    pub fn repair_links(&mut self) {
        let keys: Vec<String> = self.nodes.keys().cloned().collect();
        for node in self.nodes.values_mut() {
            node.children_ids.retain(|c| keys.contains(c));
        }
        let edges: Vec<(String, String)> = self
            .nodes
            .values()
            .filter_map(|n| n.parent_id.as_ref().map(|p| (p.clone(), n.id.clone())))
            .collect();
        for (pid, cid) in edges {
            if let Some(parent) = self.nodes.get_mut(&pid) {
                if !parent.children_ids.contains(&cid) {
                    parent.children_ids.push(cid);
                }
            }
        }
        if self.current_leaf_id.as_ref().is_none_or(|id| !self.nodes.contains_key(id)) {
            self.current_leaf_id = self.root_id.clone();
            if let Some(rid) = self.root_id.clone() {
                let _ = self.switch_branch(&rid);
            }
        }
    }

    pub fn to_snapshot(&self) -> TreeSnapshot {
        TreeSnapshot {
            nodes: self.nodes.clone(),
            root_id: self.root_id.clone(),
            current_leaf_id: self.current_leaf_id.clone(),
        }
    }

    pub fn from_snapshot(snap: TreeSnapshot) -> Self {
        let mut mgr = Self {
            nodes: snap.nodes,
            root_id: snap.root_id,
            current_leaf_id: snap.current_leaf_id,
            version: 1,
        };
        mgr.repair_links();
        mgr
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(&self.to_snapshot())?;
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        let snap: TreeSnapshot = serde_json::from_str(&raw)?;
        Ok(Self::from_snapshot(snap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_and_chain_order() {
        let mut tree = TreeManager::new();
        let sys = tree.add_node("system", "sys", None, None);
        let u1 = tree.add_node("user", "hi", Some(sys.clone()), None);
        let a1 = tree.add_node("assistant", "hello", Some(u1.clone()), None);
        let a2 = tree.add_node("assistant", "hey there", Some(u1.clone()), None);

        let chain2: Vec<&str> = tree.get_chain(None).iter().map(|n| n.content.as_str()).collect();
        assert_eq!(chain2, vec!["sys", "hi", "hey there"]);

        tree.switch_branch(&a1).unwrap();
        let chain1: Vec<&str> = tree.get_chain(None).iter().map(|n| n.content.as_str()).collect();
        assert_eq!(chain1, vec!["sys", "hi", "hello"]);
        assert_ne!(a1, a2);
    }

    #[test]
    fn delete_subtree_updates_leaf() {
        let mut tree = TreeManager::new();
        let r = tree.add_node("system", "sys", None, None);
        let u = tree.add_node("user", "u", Some(r), None);
        let a = tree.add_node("assistant", "a", Some(u.clone()), None);
        let removed = tree.delete_subtree(&a).unwrap();
        assert_eq!(removed, vec![a]);
        assert_eq!(tree.current_leaf_id.as_deref(), Some(u.as_str()));
    }
}

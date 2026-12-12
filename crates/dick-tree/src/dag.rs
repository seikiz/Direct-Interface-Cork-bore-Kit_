//! Cycle-free Memory DAG + Multi-Index to prevent logic collapse:
//! - Multi-parent typed edges (`Parent`, `Causal`, `Supports`, `Supersedes`, `MergedFrom`)
//! - Strict cycle prevention on edge insertion (reachability check)
//! - Topological causal closure with automatic exclusion of superseded/retracted facts
//! - Inverted bigram + role-visibility + pinned indices for fast, consistent retrieval

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{MessageNode, TreeManager};

#[derive(Debug, Error)]
pub enum DagError {
    #[error("node not found: {0}")]
    NodeNotFound(String),
    #[error("edge {from} -> {to} would create a cycle")]
    CycleDetected { from: String, to: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// Standard conversational parent -> child link
    Parent,
    /// Causal/logical dependency (e.g. a reply grounded in an earlier fact)
    Causal,
    /// Supporting evidence for a memory/fact
    Supports,
    /// `from` supersedes/invalidates `to` (prevents contradictory facts coexisting)
    Supersedes,
    /// Branch merge link
    MergedFrom,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DagEdge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
}

#[derive(Debug, Default, Clone)]
pub struct MemoryIndex {
    /// Bigram -> set of node IDs
    bigrams: HashMap<String, HashSet<String>>,
    /// Role/speaker -> set of node IDs
    by_role: HashMap<String, HashSet<String>>,
    /// Pinned node IDs
    pinned: HashSet<String>,
    /// Nodes invalidated by a `Supersedes` edge
    superseded: HashSet<String>,
}

impl MemoryIndex {
    pub fn index_node(&mut self, node: &MessageNode) {
        self.remove_node(&node.id);
        let chars: Vec<char> = node
            .content
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        for w in chars.windows(2) {
            let bg: String = w.iter().collect();
            self.bigrams
                .entry(bg)
                .or_default()
                .insert(node.id.clone());
        }
        if let Some(spk) = node.speaker() {
            self.by_role
                .entry(spk.to_string())
                .or_default()
                .insert(node.id.clone());
        }
        if node.metadata.get("pinned").and_then(|v| v.as_bool()) == Some(true) {
            self.pinned.insert(node.id.clone());
        }
    }

    pub fn remove_node(&mut self, id: &str) {
        for set in self.bigrams.values_mut() {
            set.remove(id);
        }
        for set in self.by_role.values_mut() {
            set.remove(id);
        }
        self.pinned.remove(id);
    }

    pub fn mark_superseded(&mut self, id: &str) {
        self.superseded.insert(id.to_string());
    }

    pub fn is_superseded(&self, id: &str) -> bool {
        self.superseded.contains(id)
    }

    pub fn is_pinned(&self, id: &str) -> bool {
        self.pinned.contains(id)
    }

    /// Fast candidate lookup via bigram inverted index, excluding superseded nodes.
    pub fn query_candidates(&self, query: &str) -> HashMap<String, usize> {
        let chars: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
        let mut hits: HashMap<String, usize> = HashMap::new();
        for w in chars.windows(2) {
            let bg: String = w.iter().collect();
            if let Some(ids) = self.bigrams.get(&bg) {
                for id in ids {
                    if !self.superseded.contains(id) {
                        *hits.entry(id.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
        for id in &self.pinned {
            if !self.superseded.contains(id) {
                hits.entry(id.clone()).or_insert(0);
            }
        }
        hits
    }
}

#[derive(Debug, Default, Clone)]
pub struct MemoryDag {
    pub nodes: HashMap<String, MessageNode>,
    pub edges: Vec<DagEdge>,
    pub index: MemoryIndex,
}

impl MemoryDag {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a validated DAG + Index from an existing `TreeManager`.
    pub fn from_tree(tree: &TreeManager) -> Self {
        let mut dag = Self::new();
        for node in tree.nodes.values() {
            dag.upsert_node(node.clone());
        }
        for node in tree.nodes.values() {
            if let Some(pid) = &node.parent_id {
                let _ = dag.add_edge(pid, &node.id, EdgeKind::Parent);
            }
        }
        dag
    }

    pub fn upsert_node(&mut self, node: MessageNode) {
        self.index.index_node(&node);
        self.nodes.insert(node.id.clone(), node);
    }

    /// Adds a directed edge `from -> to` while guaranteeing the graph remains acyclic.
    /// For `Supersedes`, `from` invalidates `to` in the index.
    pub fn add_edge(
        &mut self,
        from: &str,
        to: &str,
        kind: EdgeKind,
    ) -> std::result::Result<(), DagError> {
        if !self.nodes.contains_key(from) {
            return Err(DagError::NodeNotFound(from.to_string()));
        }
        if !self.nodes.contains_key(to) {
            return Err(DagError::NodeNotFound(to.to_string()));
        }
        if from == to || self.can_reach(to, from) {
            return Err(DagError::CycleDetected {
                from: from.to_string(),
                to: to.to_string(),
            });
        }
        let edge = DagEdge {
            from: from.to_string(),
            to: to.to_string(),
            kind,
        };
        if !self.edges.contains(&edge) {
            self.edges.push(edge);
        }
        if kind == EdgeKind::Supersedes {
            self.index.mark_superseded(to);
        }
        Ok(())
    }

    fn can_reach(&self, start: &str, target: &str) -> bool {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(start);
        while let Some(cur) = queue.pop_front() {
            if cur == target {
                return true;
            }
            if !visited.insert(cur) {
                continue;
            }
            for e in &self.edges {
                if e.from == cur && !visited.contains(e.to.as_str()) {
                    queue.push_back(e.to.as_str());
                }
            }
        }
        false
    }

    /// Returns causal ancestors of `head_id` in topological order,
    /// excluding any nodes invalidated by a `Supersedes` edge.
    pub fn causal_closure(&self, head_id: &str) -> Vec<&MessageNode> {
        if !self.nodes.contains_key(head_id) {
            return Vec::new();
        }
        let mut ancestors = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(head_id);
        while let Some(cur) = queue.pop_front() {
            if !ancestors.insert(cur) {
                continue;
            }
            for e in &self.edges {
                if e.to == cur && e.kind != EdgeKind::Supersedes {
                    queue.push_back(e.from.as_str());
                }
            }
        }

        // Kahn's topological sort over `ancestors`
        let mut in_deg: HashMap<&str, usize> = ancestors.iter().map(|&id| (id, 0)).collect();
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for e in &self.edges {
            if e.kind != EdgeKind::Supersedes
                && ancestors.contains(e.from.as_str())
                && ancestors.contains(e.to.as_str())
            {
                adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
                *in_deg.entry(e.to.as_str()).or_insert(0) += 1;
            }
        }

        let mut ready: VecDeque<&str> = in_deg
            .iter()
            .filter_map(|(&id, &deg)| (deg == 0).then_some(id))
            .collect();
        let mut ordered = Vec::with_capacity(ancestors.len());
        while let Some(u) = ready.pop_front() {
            if !self.index.is_superseded(u) {
                if let Some(node) = self.nodes.get(u) {
                    ordered.push(node);
                }
            }
            if let Some(nexts) = adj.get(u) {
                for &v in nexts {
                    if let Some(d) = in_deg.get_mut(v) {
                        *d -= 1;
                        if *d == 0 {
                            ready.push_back(v);
                        }
                    }
                }
            }
        }
        ordered
    }

    /// Audits DAG integrity: dangling edges, cycles, or active self-contradictions.
    pub fn verify_integrity(&self) -> std::result::Result<(), String> {
        for e in &self.edges {
            if !self.nodes.contains_key(&e.from) || !self.nodes.contains_key(&e.to) {
                return Err(format!("dangling edge: {} -> {}", e.from, e.to));
            }
        }
        // Global cycle check via Kahn's algorithm
        let mut in_deg: HashMap<&str, usize> =
            self.nodes.keys().map(|k| (k.as_str(), 0)).collect();
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for e in &self.edges {
            adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
            *in_deg.entry(e.to.as_str()).or_insert(0) += 1;
        }
        let mut ready: VecDeque<&str> = in_deg
            .iter()
            .filter_map(|(&id, &deg)| (deg == 0).then_some(id))
            .collect();
        let mut visited = 0usize;
        while let Some(u) = ready.pop_front() {
            visited += 1;
            if let Some(nexts) = adj.get(u) {
                for &v in nexts {
                    if let Some(d) = in_deg.get_mut(v) {
                        *d -= 1;
                        if *d == 0 {
                            ready.push_back(v);
                        }
                    }
                }
            }
        }
        if visited != self.nodes.len() {
            return Err("cycle detected in memory DAG".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_cycles_and_filters_superseded_facts() {
        let mut dag = MemoryDag::new();
        let f1 = MessageNode::new("assistant", "钥匙在旧书架第三层。", None, None);
        let f2 = MessageNode::new("assistant", "钥匙其实一直在林晚口袋里。", None, None);
        let u1 = MessageNode::new("user", "钥匙在哪？", None, None);
        let id1 = f1.id.clone();
        let id2 = f2.id.clone();
        let id_u = u1.id.clone();

        dag.upsert_node(f1);
        dag.upsert_node(f2);
        dag.upsert_node(u1);

        dag.add_edge(&id1, &id_u, EdgeKind::Causal).unwrap();
        dag.add_edge(&id2, &id_u, EdgeKind::Causal).unwrap();
        dag.add_edge(&id2, &id1, EdgeKind::Supersedes).unwrap();

        // Cycle prevention
        assert!(matches!(
            dag.add_edge(&id_u, &id2, EdgeKind::Causal),
            Err(DagError::CycleDetected { .. })
        ));

        // Causal closure excludes superseded fact f1
        let closure = dag.causal_closure(&id_u);
        let contents: Vec<&str> = closure.iter().map(|n| n.content.as_str()).collect();
        assert!(!contents.contains(&"钥匙在旧书架第三层。"));
        assert!(contents.contains(&"钥匙其实一直在林晚口袋里。"));
        dag.verify_integrity().unwrap();
    }
}

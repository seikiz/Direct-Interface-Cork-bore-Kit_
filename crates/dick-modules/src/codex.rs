use std::sync::Arc;

use dick_kernel::{KernelError, Module, ModuleManifest, Result, ServiceRegistry};
use dick_tree::TreeSnapshot;
use serde_json::{json, Value};

pub struct CodexModule;

impl Module for CodexModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: "codex".into(),
            version: "0.1.0.0".into(),
            provides_services: vec!["codex.analyze".into()],
            requires: vec![],
        }
    }

    fn register(&self, registry: &ServiceRegistry) -> Result<()> {
        registry.register_service(
            "codex.analyze",
            Arc::new(|v| {
                let snap: TreeSnapshot = serde_json::from_value(v)
                    .map_err(|e| KernelError::InvalidPayload(e.to_string()))?;
                Ok(analyze_snapshot(&snap))
            }),
        )?;
        Ok(())
    }
}

pub fn analyze_snapshot(snap: &TreeSnapshot) -> Value {
    let total_nodes = snap.nodes.len();
    let branches = snap
        .nodes
        .values()
        .filter(|n| n.children_ids.len() > 1)
        .count();
    let leaves = snap
        .nodes
        .values()
        .filter(|n| n.children_ids.is_empty())
        .count();
    let total_chars: usize = snap.nodes.values().map(|n| n.content.chars().count()).sum();
    json!({
        "total_nodes": total_nodes,
        "branches": branches,
        "leaves": leaves,
        "total_chars": total_chars,
    })
}

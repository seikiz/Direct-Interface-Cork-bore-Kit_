use std::sync::Arc;

use dick_kernel::{Module, ModuleManifest, Result, ServiceRegistry};
use serde_json::Value;

pub struct WorkshopModule;

impl Module for WorkshopModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: "workshop".into(),
            version: "0.1.0.0".into(),
            provides_services: vec!["workshop.strip_local_state".into()],
            requires: vec![],
        }
    }

    fn register(&self, registry: &ServiceRegistry) -> Result<()> {
        registry.register_service(
            "workshop.strip_local_state",
            Arc::new(|v| Ok(strip_local_state(v))),
        )?;
        Ok(())
    }
}

/// Strips local-only state (api_key, proxy, local paths, affection snapshot) before workshop upload.
pub fn strip_local_state(mut card: Value) -> Value {
    if let Some(obj) = card.as_object_mut() {
        for key in [
            "api_key",
            "proxy",
            "local_path",
            "mechanism_state",
            "affection",
            "save_id",
        ] {
            obj.remove(key);
        }
    }
    card
}

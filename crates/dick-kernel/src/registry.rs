use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{KernelError, Result};

/// Service handler signature: takes JSON payload, returns JSON result.
pub type ServiceFn = Arc<dyn Fn(Value) -> Result<Value> + Send + Sync>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleManifest {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub provides_services: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
}

pub trait Module: Send + Sync {
    fn manifest(&self) -> ModuleManifest;
    fn register(&self, registry: &ServiceRegistry) -> Result<()>;
}

/// Thread-safe service registry enforcing module boundaries.
#[derive(Default, Clone)]
pub struct ServiceRegistry {
    services: Arc<RwLock<HashMap<String, ServiceFn>>>,
    loaded_modules: Arc<RwLock<Vec<ModuleManifest>>>,
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_service(&self, name: impl Into<String>, handler: ServiceFn) -> Result<()> {
        let name = name.into();
        let mut guard = self.services.write().expect("registry lock poisoned");
        if guard.contains_key(&name) {
            return Err(KernelError::DuplicateService(name));
        }
        guard.insert(name, handler);
        Ok(())
    }

    pub fn call(&self, name: &str, payload: Value) -> Result<Value> {
        let handler = {
            let guard = self.services.read().expect("registry lock poisoned");
            guard
                .get(name)
                .cloned()
                .ok_or_else(|| KernelError::ServiceNotFound(name.to_string()))?
        };
        handler(payload)
    }

    pub fn has_service(&self, name: &str) -> bool {
        self.services
            .read()
            .expect("registry lock poisoned")
            .contains_key(name)
    }

    /// Degradable module registration: logs and returns error without panicking kernel.
    pub fn load_module(&self, module: &dyn Module) -> Result<()> {
        let manifest = module.manifest();
        if let Err(e) = module.register(self) {
            tracing::warn!(module = %manifest.id, error = %e, "module registration degraded");
            return Err(KernelError::ModuleInit(manifest.id, e.to_string()));
        }
        for svc in &manifest.provides_services {
            if !self.has_service(svc) {
                return Err(KernelError::ModuleInit(
                    manifest.id,
                    format!("declared service '{svc}' was not registered"),
                ));
            }
        }
        self.loaded_modules
            .write()
            .expect("modules lock poisoned")
            .push(manifest);
        Ok(())
    }

    pub fn loaded_modules(&self) -> Vec<ModuleManifest> {
        self.loaded_modules
            .read()
            .expect("modules lock poisoned")
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct DummyMod;
    impl Module for DummyMod {
        fn manifest(&self) -> ModuleManifest {
            ModuleManifest {
                id: "dummy".into(),
                version: "0.1.0.0".into(),
                provides_services: vec!["dummy.echo".into()],
                requires: vec![],
            }
        }
        fn register(&self, reg: &ServiceRegistry) -> Result<()> {
            reg.register_service("dummy.echo", Arc::new(|v| Ok(v)))
        }
    }

    #[test]
    fn register_and_call_service() {
        let reg = ServiceRegistry::new();
        reg.load_module(&DummyMod).unwrap();
        let out = reg.call("dummy.echo", json!({"ok": true})).unwrap();
        assert_eq!(out["ok"], true);
    }
}

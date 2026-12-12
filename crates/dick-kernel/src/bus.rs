use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub topic: String,
    pub payload: Value,
}

pub type EventListener = Arc<dyn Fn(&Event) + Send + Sync>;

/// Lightweight synchronous pub/sub event bus for decoupled module communication.
#[derive(Default, Clone)]
pub struct EventBus {
    listeners: Arc<RwLock<HashMap<String, Vec<EventListener>>>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self, topic: impl Into<String>, listener: EventListener) {
        let mut guard = self.listeners.write().expect("bus lock poisoned");
        guard.entry(topic.into()).or_default().push(listener);
    }

    pub fn publish(&self, topic: impl Into<String>, payload: Value) {
        let evt = Event {
            topic: topic.into(),
            payload,
        };
        let subs = {
            let guard = self.listeners.read().expect("bus lock poisoned");
            guard.get(&evt.topic).cloned().unwrap_or_default()
        };
        for cb in subs {
            cb(&evt);
        }
    }
}

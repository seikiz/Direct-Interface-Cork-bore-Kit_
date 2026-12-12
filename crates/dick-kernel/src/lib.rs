//! Microkernel for DICK desktop: service registry, event bus, module lifecycle, and config/paths.
//!
//! Strictly business-agnostic: no knowledge of cards, worlds, RP, or UI.

pub mod bus;
pub mod config;
pub mod error;
pub mod paths;
pub mod registry;

pub use bus::{Event, EventBus};
pub use config::AppConfig;
pub use error::{KernelError, Result};
pub use paths::AppPaths;
pub use registry::{Module, ModuleManifest, ServiceFn, ServiceRegistry};

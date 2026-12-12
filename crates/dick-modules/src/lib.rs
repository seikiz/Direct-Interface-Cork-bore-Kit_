//! Modular business blocks for DICK desktop (registered via `dick-kernel`):
//! - `backup`: ZIP backup & restore for saves/roles/worlds/config
//! - `codex`: Story graph export & node statistics
//! - `workshop`: Local-state stripping & transfer pacing
//! - `trpg`: Dice roller (`XdY+Z`) & TRPG session state
//! - `plugins`: Native Rust plugin registry & quick-reply / choice helpers

pub mod backup;
pub mod codex;
pub mod plugins;
pub mod trpg;
pub mod workshop;

use dick_kernel::{Result, ServiceRegistry};

pub fn register_all(registry: &ServiceRegistry) -> Result<()> {
    registry.load_module(&backup::BackupModule)?;
    registry.load_module(&codex::CodexModule)?;
    registry.load_module(&trpg::TrpgModule)?;
    registry.load_module(&workshop::WorkshopModule)?;
    Ok(())
}

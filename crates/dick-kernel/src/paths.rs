use std::path::{Path, PathBuf};

/// Resolves local-first data directories (saves, roles, worlds, presets, web).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub base_dir: PathBuf,
    pub web_dir: PathBuf,
    pub saves_dir: PathBuf,
    pub roles_dir: PathBuf,
    pub worlds_dir: PathBuf,
    pub personas_dir: PathBuf,
    pub presets_dir: PathBuf,
    pub config_path: PathBuf,
}

impl AppPaths {
    pub fn discover(base_dir: impl AsRef<Path>, web_dir: impl AsRef<Path>) -> Self {
        let base = base_dir.as_ref().to_path_buf();
        Self {
            web_dir: web_dir.as_ref().to_path_buf(),
            saves_dir: base.join("saves"),
            roles_dir: base.join("roles"),
            worlds_dir: base.join("worlds"),
            personas_dir: base.join("personas"),
            presets_dir: base.join("prompt_presets"),
            config_path: base.join("config.json"),
            base_dir: base,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for d in [
            &self.saves_dir,
            &self.roles_dir,
            &self.worlds_dir,
            &self.personas_dir,
            &self.presets_dir,
        ] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}

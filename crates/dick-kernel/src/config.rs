use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

/// Compatible with DICK's `config.json` while keeping unknown fields intact.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
    pub proxy: Option<String>,
    pub relay_base: Option<String>,
    pub language: String,
    pub theme_idx: usize,
    pub accent_idx: usize,
    pub font_idx: usize,
    pub context_budget: Option<usize>,
    pub rolling_summary_enabled: bool,
    pub humanize: bool,
    pub style_guard: bool,
    pub style_guard_long: bool,
    pub sycophancy_guard: bool,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub stop_sequences: Vec<String>,
    pub time_scale: f64,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            provider: "deepseek".into(),
            model: "deepseek-chat".into(),
            base_url: "https://api.deepseek.com".into(),
            api_key: String::new(),
            proxy: None,
            relay_base: None,
            language: "zh".into(),
            theme_idx: 0,
            accent_idx: 0,
            font_idx: 0,
            context_budget: Some(16384),
            rolling_summary_enabled: true,
            humanize: true,
            style_guard: true,
            style_guard_long: false,
            sycophancy_guard: true,
            temperature: None,
            top_p: None,
            stop_sequences: vec![],
            time_scale: 1.0,
            extra: HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        let cfg = serde_json::from_str(&raw)?;
        Ok(cfg)
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(self)?;
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

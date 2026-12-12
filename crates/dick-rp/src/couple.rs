//! Coupled-pack validation, exclusive mode guards, and deterministic tiered setting scheduler.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PackError {
    #[error("coupled pack invalid: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingTier {
    Core,
    Secondary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingEntry {
    pub id: String,
    pub text: String,
    pub tier: SettingTier,
    #[serde(default = "default_weight")]
    pub weight: f64,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_weight() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PackRules {
    #[serde(default = "default_budget_chars")]
    pub budget_chars: usize,
}

fn default_budget_chars() -> usize {
    1200
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoupledPack {
    pub id: String,
    pub version: String,
    pub main: Value,
    pub world: Value,
    pub mechanics: Value,
    pub settings: Vec<SettingEntry>,
    #[serde(default)]
    pub rules: PackRules,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelectionResult {
    pub text: String,
    pub picked: Vec<String>,
    pub skipped: Vec<String>,
    pub chars: usize,
    pub budget: usize,
    pub core: usize,
}

const EXCLUSIVE_GROUP: &[&str] = &["single", "group", "coupled"];

pub fn can_enable(mode: &str, active: &[String]) -> (bool, String) {
    if EXCLUSIVE_GROUP.contains(&mode) {
        let others: Vec<&str> = active
            .iter()
            .map(String::as_str)
            .filter(|m| EXCLUSIVE_GROUP.contains(m) && *m != mode)
            .collect();
        if !others.is_empty() {
            return (
                false,
                format!("「{mode}」与已开启的「{}」不兼容，请先关闭它们", others.join("、")),
            );
        }
    }
    (true, String::new())
}

pub fn validate_pack(pack: &CoupledPack) -> Result<(), PackError> {
    if pack.id.trim().is_empty() {
        return Err(PackError::Invalid("缺少 id".into()));
    }
    if pack.version.split('.').count() != 4 {
        return Err(PackError::Invalid("version 必须是四段版号，例如 1.0.0.0".into()));
    }
    if pack.settings.is_empty() {
        return Err(PackError::Invalid("settings 必须是非空数组".into()));
    }
    let mut seen = HashSet::new();
    for entry in &pack.settings {
        if !seen.insert(entry.id.as_str()) {
            return Err(PackError::Invalid(format!("settings id 重复：{}", entry.id)));
        }
    }
    Ok(())
}

pub fn select_settings(
    pack: &CoupledPack,
    turn: usize,
    recent_text: &str,
    used_recently: &HashSet<String>,
    budget_override: Option<usize>,
) -> Result<SelectionResult, PackError> {
    validate_pack(pack)?;
    let budget = budget_override.unwrap_or(pack.rules.budget_chars);
    let recent_norm: String = recent_text.split_whitespace().collect();

    let mut picked: Vec<&SettingEntry> = pack
        .settings
        .iter()
        .filter(|e| matches!(e.tier, SettingTier::Core))
        .collect();
    let core_count = picked.len();
    let mut chars: usize = picked.iter().map(|e| e.text.chars().count()).sum();

    let mut secondary: Vec<(&SettingEntry, f64)> = pack
        .settings
        .iter()
        .filter(|e| matches!(e.tier, SettingTier::Secondary))
        .map(|e| {
            let mut hit = 0.0;
            let body_norm: String = e.text.split_whitespace().collect();
            for tag in &e.tags {
                if !tag.is_empty() && recent_norm.contains(tag.as_str()) {
                    hit += 1.0;
                }
                if !tag.is_empty() && body_norm.contains(tag.as_str()) {
                    hit += 0.2;
                }
            }
            let mut score = e.weight * (1.0 + hit);
            if used_recently.contains(&e.id) {
                score -= 0.75;
            }
            score -= ((turn + e.id.len()) % 7) as f64 * 0.001;
            (e, score)
        })
        .collect();

    secondary.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.id.cmp(&b.0.id))
    });

    let mut skipped = Vec::new();
    for (entry, _) in secondary {
        let len = entry.text.chars().count();
        if chars + len <= budget {
            picked.push(entry);
            chars += len;
        } else {
            skipped.push(entry.id.clone());
        }
    }

    let text = picked
        .iter()
        .map(|e| e.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    Ok(SelectionResult {
        text,
        picked: picked.iter().map(|e| e.id.clone()).collect(),
        skipped,
        chars,
        budget,
        core: core_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn core_always_kept_secondary_budgeted() {
        let pack = CoupledPack {
            id: "test".into(),
            version: "1.0.0.0".into(),
            main: json!({}),
            world: json!({}),
            mechanics: json!({}),
            rules: PackRules { budget_chars: 12 },
            settings: vec![
                SettingEntry { id: "c1".into(), text: "核心设定".into(), tier: SettingTier::Core, weight: 1.0, tags: vec![] },
                SettingEntry { id: "s1".into(), text: "雨夜咖啡馆".into(), tier: SettingTier::Secondary, weight: 2.0, tags: vec!["雨夜".into()] },
                SettingEntry { id: "s2".into(), text: "很长很长的次要设定文本".into(), tier: SettingTier::Secondary, weight: 1.0, tags: vec![] },
            ],
        };
        let res = select_settings(&pack, 1, "今晚雨夜真冷", &HashSet::new(), None).unwrap();
        assert_eq!(res.picked, vec!["c1", "s1"]);
        assert_eq!(res.skipped, vec!["s2"]);
    }
}

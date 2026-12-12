use std::sync::Arc;

use dick_kernel::{Module, ModuleManifest, Result, ServiceRegistry};
use rand::Rng;
use serde_json::json;

pub struct TrpgModule;

impl Module for TrpgModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: "trpg".into(),
            version: "0.1.0.0".into(),
            provides_services: vec!["trpg.roll".into()],
            requires: vec![],
        }
    }

    fn register(&self, registry: &ServiceRegistry) -> Result<()> {
        registry.register_service(
            "trpg.roll",
            Arc::new(|v| {
                let expr = v.get("expr").and_then(|s| s.as_str()).unwrap_or("1d100");
                let (total, rolls, mod_val) = roll_dice(expr);
                Ok(json!({ "expr": expr, "total": total, "rolls": rolls, "mod": mod_val }))
            }),
        )?;
        Ok(())
    }
}

/// Parses and rolls standard `XdY+Z` / `XdY-Z` expressions (defaults to `1d100`).
pub fn roll_dice(expr: &str) -> (i64, Vec<i64>, i64) {
    let s = expr.trim().to_lowercase();
    let (dice_part, mod_val) = if let Some(pos) = s.find('+') {
        (&s[..pos], s[pos + 1..].trim().parse::<i64>().unwrap_or(0))
    } else if let Some(pos) = s.rfind('-') {
        (&s[..pos], -s[pos + 1..].trim().parse::<i64>().unwrap_or(0))
    } else {
        (s.as_str(), 0)
    };

    let (count, sides) = if let Some((c, f)) = dice_part.split_once('d') {
        let c = c.trim().parse::<usize>().unwrap_or(1).clamp(1, 100);
        let f = f.trim().parse::<i64>().unwrap_or(100).clamp(2, 10000);
        (c, f)
    } else {
        (1, 100)
    };

    let mut rng = rand::thread_rng();
    let rolls: Vec<i64> = (0..count).map(|_| rng.gen_range(1..=sides)).collect();
    let total: i64 = rolls.iter().sum::<i64>() + mod_val;
    (total, rolls, mod_val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roll_3d6_plus_2_in_bounds() {
        let (total, rolls, m) = roll_dice("3d6+2");
        assert_eq!(rolls.len(), 3);
        assert_eq!(m, 2);
        assert!((5..=20).contains(&total));
    }
}

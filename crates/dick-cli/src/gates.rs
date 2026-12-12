use std::collections::HashMap;
use std::path::Path;

use dick_kernel::ServiceRegistry;
use dick_rp::couple::{select_settings, CoupledPack, PackRules, SettingEntry, SettingTier};
use dick_rp::mech::eval_battle_formula;
use dick_rp::style_guard::{style_guard, StyleGuardConfig};
use serde_json::json;

pub struct GateOutcome {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

pub fn run_all_gates() -> Vec<GateOutcome> {
    vec![
        gate_architecture(),
        gate_truth(),
        gate_ui_copy(),
        gate_modules(),
        gate_rp(),
    ]
}

/// 1. Architecture & file-size gate (Cargo enforces acyclic deps; we verify kernel purity & <=800 lines).
fn gate_architecture() -> GateOutcome {
    let kernel_toml = std::fs::read_to_string("crates/dick-kernel/Cargo.toml").unwrap_or_default();
    let deps_section = kernel_toml.split("[dependencies]").nth(1).unwrap_or("");
    if deps_section.contains("dick-") {
        return GateOutcome {
            name: "architecture",
            ok: false,
            detail: "dick-kernel must not depend on any business crate".into(),
        };
    }
    let mut oversized = Vec::new();
    let mut count = 0usize;
    walk_rs(Path::new("crates"), &mut |p, lines| {
        count += 1;
        if lines > 800 {
            oversized.push(format!("{} ({lines})", p.display()));
        }
    });
    if !oversized.is_empty() {
        return GateOutcome {
            name: "architecture",
            ok: false,
            detail: format!("oversized files (>800 lines): {}", oversized.join(", ")),
        };
    }
    GateOutcome {
        name: "architecture",
        ok: true,
        detail: format!("kernel pure, {count} .rs files <= 800 lines"),
    }
}

/// 2. Single-source-of-truth gate (version.json, lang/strings.json, icons/icons.json, web/ artifacts).
fn gate_truth() -> GateOutcome {
    let required = [
        "version.json",
        "lang/strings.json",
        "icons/icons.json",
        "web/i18n.js",
        "web/icons.js",
    ];
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|p| !Path::new(p).is_file())
        .collect();
    if !missing.is_empty() {
        return GateOutcome {
            name: "truth",
            ok: false,
            detail: format!("missing truth files: {}", missing.join(", ")),
        };
    }
    let ver = std::fs::read_to_string("version.json").unwrap_or_default();
    if serde_json::from_str::<serde_json::Value>(&ver).is_err() {
        return GateOutcome {
            name: "truth",
            ok: false,
            detail: "version.json is invalid JSON".into(),
        };
    }
    GateOutcome {
        name: "truth",
        ok: true,
        detail: "version/i18n/icons truth files present and valid".into(),
    }
}

/// 3. UI copy & coupling gate (no raw dev/HTTP leak strings in web screens).
fn gate_ui_copy() -> GateOutcome {
    let forbidden = ["HTTP 502", "127.0.0.1:", "gzip 压缩"];
    let mut hits = Vec::new();
    let web_dir = Path::new("web/screens");
    if let Ok(rd) = std::fs::read_dir(web_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("html") {
                if let Ok(txt) = std::fs::read_to_string(&p) {
                    for pat in forbidden {
                        if txt.contains(pat) {
                            hits.push(format!("{}:'{pat}'", p.display()));
                        }
                    }
                }
            }
        }
    }
    if !hits.is_empty() {
        return GateOutcome {
            name: "ui_copy",
            ok: false,
            detail: format!("dev copy leaked in UI: {}", hits.join(", ")),
        };
    }
    GateOutcome {
        name: "ui_copy",
        ok: true,
        detail: "web/screens clean (no dev copy leaks)".into(),
    }
}

/// 4. Kernel module registration & service contract gate.
fn gate_modules() -> GateOutcome {
    let reg = ServiceRegistry::new();
    if let Err(e) = dick_modules::register_all(&reg) {
        return GateOutcome {
            name: "modules",
            ok: false,
            detail: format!("register_all failed: {e}"),
        };
    }
    let roll = reg.call("trpg.roll", json!({"expr": "2d6+1"}));
    let stripped = reg.call(
        "workshop.strip_local_state",
        json!({"name": "card", "api_key": "secret"}),
    );
    let ok = roll.is_ok()
        && stripped
            .as_ref()
            .is_ok_and(|v| v.get("api_key").is_none());
    GateOutcome {
        name: "modules",
        ok,
        detail: format!("{} modules loaded & verified", reg.loaded_modules().len()),
    }
}

/// 5. RP engine invariants gate (non-controlling style_guard, coupled budget, battle formula).
fn gate_rp() -> GateOutcome {
    let raw = "她缓缓地凝视着他，「别说话」。";
    if style_guard(raw, &StyleGuardConfig::default()) != raw {
        return GateOutcome {
            name: "rp",
            ok: false,
            detail: "style_guard unexpectedly rewrote output".into(),
        };
    }
    let pack = CoupledPack {
        id: "gate".into(),
        version: "1.0.0.0".into(),
        main: json!({}),
        world: json!({}),
        mechanics: json!({}),
        rules: PackRules { budget_chars: 20 },
        settings: vec![
            SettingEntry {
                id: "c".into(),
                text: "核心".into(),
                tier: SettingTier::Core,
                weight: 1.0,
                tags: vec![],
            },
            SettingEntry {
                id: "s".into(),
                text: "次要".into(),
                tier: SettingTier::Secondary,
                weight: 1.0,
                tags: vec![],
            },
        ],
    };
    let sel_ok = select_settings(&pack, 0, "", &Default::default(), None).is_ok();
    let mut vars = HashMap::new();
    vars.insert("player_atk".into(), 10.0);
    vars.insert("def".into(), 4.0);
    let dmg_ok = eval_battle_formula("攻击 - 敌方防御", &vars)
        .is_ok_and(|v| (v - 6.0).abs() < 1e-6);

    GateOutcome {
        name: "rp",
        ok: sel_ok && dmg_ok,
        detail: "non-controlling style_guard + coupled + battle formula ok".into(),
    }
}

fn walk_rs(dir: &Path, cb: &mut impl FnMut(&Path, usize)) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_rs(&p, cb);
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            if let Ok(content) = std::fs::read_to_string(&p) {
                cb(&p, content.lines().count());
            }
        }
    }
}

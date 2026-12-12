use std::collections::HashMap;
use std::path::Path;

use dick_kernel::ServiceRegistry;
use dick_rp::couple::{select_settings, CoupledPack, PackRules, SettingEntry, SettingTier};
use dick_rp::mech::eval_battle_formula;
use dick_rp::style_guard::{style_guard, StyleGuardConfig};
use dick_tree::{EdgeKind, MemoryDag, MessageNode};
use serde::Deserialize;
use serde_json::json;

use crate::gen;

#[derive(Debug, Deserialize)]
struct GatesContract {
    max_rs_lines: usize,
    kernel_toml: String,
    crates_dir: String,
    required_truth_files: Vec<String>,
    ui_screens_dir: String,
    forbidden_ui_leaks: Vec<String>,
}

fn load_gates_contract() -> Result<GatesContract, String> {
    let raw = std::fs::read_to_string("design/gates_contract.json")
        .map_err(|e| format!("read design/gates_contract.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse gates_contract.json: {e}"))
}

pub struct GateOutcome {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

pub fn run_all_gates() -> Vec<GateOutcome> {
    let contract = match load_gates_contract() {
        Ok(c) => c,
        Err(e) => {
            return vec![GateOutcome {
                name: "contract",
                ok: false,
                detail: e,
            }];
        }
    };
    vec![
        gate_architecture(&contract),
        gate_truth(&contract),
        gate_ui_copy(&contract),
        gate_modules(),
        gate_rp(),
        gate_memory_dag(),
    ]
}

fn gate_architecture(c: &GatesContract) -> GateOutcome {
    let kernel_toml = std::fs::read_to_string(&c.kernel_toml).unwrap_or_default();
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
    walk_rs(Path::new(&c.crates_dir), &mut |p, lines| {
        count += 1;
        if lines > c.max_rs_lines {
            oversized.push(format!("{} ({lines})", p.display()));
        }
    });
    if !oversized.is_empty() {
        return GateOutcome {
            name: "architecture",
            ok: false,
            detail: format!("oversized files (>{} lines): {}", c.max_rs_lines, oversized.join(", ")),
        };
    }
    GateOutcome {
        name: "architecture",
        ok: true,
        detail: format!("kernel pure, {count} .rs files <= {} lines", c.max_rs_lines),
    }
}

fn gate_truth(c: &GatesContract) -> GateOutcome {
    let missing: Vec<&str> = c
        .required_truth_files
        .iter()
        .map(String::as_str)
        .filter(|p| !Path::new(p).is_file())
        .collect();
    if !missing.is_empty() {
        return GateOutcome {
            name: "truth",
            ok: false,
            detail: format!("missing truth files: {}", missing.join(", ")),
        };
    }
    if let Err(e) = gen::run_all(true) {
        return GateOutcome {
            name: "truth",
            ok: false,
            detail: e,
        };
    }
    GateOutcome {
        name: "truth",
        ok: true,
        detail: "truth files valid & all generated web/kt artifacts in sync".into(),
    }
}

fn gate_ui_copy(c: &GatesContract) -> GateOutcome {
    let mut hits = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&c.ui_screens_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("html") {
                if let Ok(txt) = std::fs::read_to_string(&p) {
                    for pat in &c.forbidden_ui_leaks {
                        if txt.contains(pat.as_str()) {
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
            SettingEntry { id: "c".into(), text: "核心".into(), tier: SettingTier::Core, weight: 1.0, tags: vec![] },
            SettingEntry { id: "s".into(), text: "次要".into(), tier: SettingTier::Secondary, weight: 1.0, tags: vec![] },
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
        detail: "contract-driven RP invariants ok".into(),
    }
}

fn gate_memory_dag() -> GateOutcome {
    let mut dag = MemoryDag::new();
    let n1 = MessageNode::new("assistant", "旧设定", None, None);
    let n2 = MessageNode::new("assistant", "新设定", None, None);
    let id1 = n1.id.clone();
    let id2 = n2.id.clone();
    dag.upsert_node(n1);
    dag.upsert_node(n2);
    let edge_ok = dag.add_edge(&id2, &id1, EdgeKind::Supersedes).is_ok();
    let cycle_blocked = dag.add_edge(&id1, &id2, EdgeKind::Causal).is_err();
    let integrity_ok = dag.verify_integrity().is_ok();
    GateOutcome {
        name: "memory_dag",
        ok: edge_ok && cycle_blocked && integrity_ok && dag.index.is_superseded(&id1),
        detail: "cycle-free DAG + supersession index verified".into(),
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

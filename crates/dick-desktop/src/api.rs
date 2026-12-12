use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use dick_llm::{LlmClient, LlmConfig};
use dick_rp::mech::{eval_battle_formula, formula_presets, normalize_foolproof_formula};
use dick_tree::TreeManager;
use serde_json::{json, Value};

use crate::app_state::{AppState, RoleCard};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/:method", post(dispatch))
        .with_state(state)
}

async fn dispatch(
    State(state): State<Arc<AppState>>,
    Path(method): Path<String>,
    Json(args): Json<Vec<Value>>,
) -> (StatusCode, Json<Value>) {
    let res = handle_method(state, &method, &args).await;
    (StatusCode::OK, Json(res))
}

fn arg_str(args: &[Value], idx: usize) -> String {
    args.get(idx)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn arg_u64(args: &[Value], idx: usize) -> u64 {
    args.get(idx).and_then(|v| v.as_u64()).unwrap_or(0)
}

async fn handle_method(state: Arc<AppState>, method: &str, args: &[Value]) -> Value {
    match method {
        "state" => {
            let cfg = state.config.lock().unwrap().clone();
            let roles: Vec<String> = state
                .active_roles
                .lock()
                .unwrap()
                .iter()
                .map(|r| r.name.clone())
                .collect();
            let world = state.current_world.lock().unwrap().clone();
            json!({
                "ok": true,
                "messages": state.serialize_messages(),
                "active_roles": roles,
                "world": world,
                "provider": cfg.provider,
                "model": cfg.model,
                "base_url": cfg.base_url,
                "language": cfg.language,
                "theme_idx": cfg.theme_idx,
                "accent_idx": cfg.accent_idx,
                "is_processing": state.is_processing.load(Ordering::SeqCst),
                "mechanism": state.mech.lock().unwrap().to_ui_snapshot(),
            })
        }
        "poll" => {
            let since = arg_u64(args, 0);
            let items: Vec<Value> = {
                let buf = state.poll_buf.lock().unwrap();
                buf.iter()
                    .filter(|it| it.seq > since)
                    .map(|it| json!({ "seq": it.seq, "kind": it.kind, "data": it.data }))
                    .collect()
            };
            let last_seq = items
                .last()
                .and_then(|v| v.get("seq"))
                .and_then(|v| v.as_u64())
                .unwrap_or(since);
            json!({
                "ok": true,
                "seq": last_seq,
                "events": items,
                "is_processing": state.is_processing.load(Ordering::SeqCst),
                "mechanism": state.mech.lock().unwrap().to_ui_snapshot(),
            })
        }
        "send" => {
            let text = arg_str(args, 0);
            if text.trim().is_empty() {
                return json!({ "ok": false, "error": "empty message" });
            }
            if state.is_processing.swap(true, Ordering::SeqCst) {
                return json!({ "ok": false, "error": "busy" });
            }
            state.abort_flag.store(false, Ordering::SeqCst);

            let user_id = {
                let mut tree = state.tree.lock().unwrap();
                tree.append_to_leaf("user", &text, None)
            };
            state.push_poll("user_msg", json!({ "id": user_id, "content": text }));

            let st = Arc::clone(&state);
            tokio::spawn(async move {
                run_generation(st, text).await;
            });
            json!({ "ok": true })
        }
        "stop" => {
            state.abort_flag.store(true, Ordering::SeqCst);
            json!({ "ok": true })
        }
        "edit_msg" => {
            let id = arg_str(args, 0);
            let content = arg_str(args, 1);
            let mut tree = state.tree.lock().unwrap();
            match tree.edit_node(&id, content) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "delete_msg" => {
            let id = arg_str(args, 0);
            let mut tree = state.tree.lock().unwrap();
            match tree.delete_subtree(&id) {
                Ok(removed) => json!({ "ok": true, "removed": removed }),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "switch_branch" => {
            let id = arg_str(args, 0);
            let mut tree = state.tree.lock().unwrap();
            match tree.switch_branch(&id) {
                Ok(leaf) => json!({ "ok": true, "leaf_id": leaf }),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "list_cards" => json!({ "ok": true, "cards": state.list_json_names(&state.paths.roles_dir) }),
        "list_worlds" => json!({ "ok": true, "worlds": state.list_json_names(&state.paths.worlds_dir) }),
        "list_saves" => json!({ "ok": true, "saves": state.list_json_names(&state.paths.saves_dir) }),
        "select_role" => {
            let name = arg_str(args, 0);
            let path = state.paths.roles_dir.join(format!("{name}.json"));
            match std::fs::read_to_string(&path).and_then(|s| Ok(serde_json::from_str::<Value>(&s)?)) {
                Ok(raw) => {
                    let sys = raw
                        .get("system_prompt")
                        .or_else(|| raw.get("description"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let greeting = raw
                        .get("first_mes")
                        .or_else(|| raw.get("greeting"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let card = RoleCard {
                        name: name.clone(),
                        system_prompt: sys,
                        greeting: greeting.clone(),
                        keywords: vec![],
                        raw,
                    };
                    *state.active_roles.lock().unwrap() = vec![card];
                    if !greeting.is_empty() {
                        let mut tree = state.tree.lock().unwrap();
                        if tree.nodes.is_empty() {
                            tree.append_to_leaf("assistant", &greeting, None);
                        }
                    }
                    json!({ "ok": true, "role": name })
                }
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "save_chat" => {
            let name = arg_str(args, 0);
            let fname = if name.is_empty() { "autosave" } else { &name };
            let path = state.paths.saves_dir.join(format!("{fname}.json"));
            let tree = state.tree.lock().unwrap();
            match tree.save_atomic(&path) {
                Ok(()) => json!({ "ok": true, "path": path.to_string_lossy() }),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "load_save" => {
            let name = arg_str(args, 0);
            let path = state.paths.saves_dir.join(format!("{name}.json"));
            match TreeManager::load(&path) {
                Ok(loaded) => {
                    *state.tree.lock().unwrap() = loaded;
                    json!({ "ok": true, "messages": state.serialize_messages() })
                }
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "get_settings" => {
            let cfg = state.config.lock().unwrap().clone();
            json!({ "ok": true, "settings": cfg })
        }
        "set_api_key" => {
            let key = arg_str(args, 0);
            let mut cfg = state.config.lock().unwrap();
            cfg.api_key = key;
            let _ = cfg.save_atomic(&state.paths.config_path);
            json!({ "ok": true })
        }
        "set_model" => {
            let model = arg_str(args, 0);
            let mut cfg = state.config.lock().unwrap();
            cfg.model = model;
            let _ = cfg.save_atomic(&state.paths.config_path);
            json!({ "ok": true })
        }
        "set_provider" => {
            let provider = arg_str(args, 0);
            let base_url = arg_str(args, 1);
            let mut cfg = state.config.lock().unwrap();
            cfg.provider = provider;
            if !base_url.is_empty() {
                cfg.base_url = base_url;
            }
            let _ = cfg.save_atomic(&state.paths.config_path);
            json!({ "ok": true })
        }
        "set_budget" => {
            let budget = args.first().and_then(|v| v.as_u64()).map(|n| n as usize);
            let mut cfg = state.config.lock().unwrap();
            cfg.context_budget = budget;
            let _ = cfg.save_atomic(&state.paths.config_path);
            json!({ "ok": true })
        }
        "battle_eval" => {
            let expr = arg_str(args, 0);
            let vars: HashMap<String, f64> = args
                .get(1)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            match eval_battle_formula(&expr, &vars) {
                Ok(val) => json!({ "ok": true, "value": val }),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "validate_formula" => {
            let expr = arg_str(args, 0);
            let mut sample = HashMap::new();
            for k in ["player_atk", "player_def", "atk", "def", "spd", "mp", "hp", "affection", "stamina", "san", "charm", "crit", "level", "turn"] {
                sample.insert(k.to_string(), 50.0);
            }
            let normalized = normalize_foolproof_formula(&expr);
            match eval_battle_formula(&expr, &sample) {
                Ok(val) => json!({ "ok": true, "normalized": normalized, "preview": val }),
                Err(e) => json!({ "ok": false, "normalized": normalized, "error": e.to_string() }),
            }
        }
        "formula_presets" => json!({ "ok": true, "presets": formula_presets() }),
        "roll_dice" => {
            let expr = arg_str(args, 0);
            state
                .registry
                .call("trpg.roll", json!({ "expr": expr }))
                .unwrap_or_else(|e| json!({ "ok": false, "error": e.to_string() }))
        }
        "codex_analyze" => {
            let snap = state.tree.lock().unwrap().to_snapshot();
            let val = serde_json::to_value(snap).unwrap_or(Value::Null);
            state
                .registry
                .call("codex.analyze", val)
                .unwrap_or_else(|e| json!({ "ok": false, "error": e.to_string() }))
        }
        "backup_export" => {
            let out_zip = arg_str(args, 0);
            let target = if out_zip.is_empty() {
                state.paths.base_dir.join("backup.zip").to_string_lossy().into_owned()
            } else {
                out_zip
            };
            state
                .registry
                .call(
                    "backup.export",
                    json!({ "src_dir": state.paths.base_dir, "out_zip": target }),
                )
                .unwrap_or_else(|e| json!({ "ok": false, "error": e.to_string() }))
        }
        "set_status" => {
            let key = arg_str(args, 0);
            let val = arg_str(args, 1);
            let mut mech = state.mech.lock().unwrap();
            mech.set_status_auto(&key, &val);
            json!({ "ok": true, "mechanism": mech.to_ui_snapshot() })
        }
        "set_affection" => {
            let val = args.first().and_then(|v| v.as_f64()).unwrap_or(50.0);
            let mut mech = state.mech.lock().unwrap();
            mech.affection = val.clamp(0.0, 100.0);
            json!({ "ok": true, "mechanism": mech.to_ui_snapshot() })
        }
        "list_plugins" => json!({ "ok": true, "plugins": dick_modules::plugins::builtin_plugins() }),
        _ => json!({ "ok": true, "unimplemented": method }),
    }
}

async fn run_generation(state: Arc<AppState>, user_text: String) {
    let (messages, speaker) = state.build_rp_payload(&user_text);
    let cfg = state.config.lock().unwrap().clone();
    let llm_cfg = LlmConfig {
        base_url: cfg.base_url,
        api_key: cfg.api_key,
        model: cfg.model,
        proxy: cfg.proxy,
        relay_base: cfg.relay_base,
        temperature: cfg.temperature,
        top_p: cfg.top_p,
        stop: cfg.stop_sequences,
    };

    let client = match LlmClient::new(llm_cfg.proxy.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            state.push_poll("error", json!({ "message": e.to_string() }));
            state.is_processing.store(false, Ordering::SeqCst);
            return;
        }
    };

    let st_stream = Arc::clone(&state);
    let res = client
        .stream_chat(&llm_cfg, &messages, move |delta| {
            if st_stream.abort_flag.load(Ordering::SeqCst) {
                return false;
            }
            st_stream.push_poll("delta", json!({ "text": delta }));
            true
        })
        .await;

    match res {
        Ok(raw) => {
            let styled = state.finalize_assistant_text(&raw);
            let clean = state.mech.lock().unwrap().apply_foolproof_tags(&styled);
            let mut meta = HashMap::new();
            if let Some(spk) = &speaker {
                meta.insert("speaker".to_string(), Value::String(spk.clone()));
                *state.last_speaker.lock().unwrap() = Some(spk.clone());
                let mut counts = state.speak_counts.lock().unwrap();
                *counts.entry(spk.clone()).or_insert(0) += 1;
            }
            let msg_id = {
                let mut tree = state.tree.lock().unwrap();
                tree.append_to_leaf("assistant", &clean, Some(meta))
            };
            state.push_poll(
                "done",
                json!({ "id": msg_id, "content": clean, "speaker": speaker }),
            );
        }
        Err(e) => {
            state.push_poll("error", json!({ "message": e.to_string() }));
        }
    }
    state.is_processing.store(false, Ordering::SeqCst);
}

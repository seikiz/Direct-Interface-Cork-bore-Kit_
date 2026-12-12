use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use chrono::Local;
use dick_kernel::{AppConfig, AppPaths, EventBus, ServiceRegistry};
use dick_rp::couple::{select_settings, CoupledPack};
use dick_rp::groupchat::{pick_next_speaker, RoleCandidate};
use dick_rp::mech::MechanismState;
use dick_rp::memory::{isolate_for_role, retrieve_salient_dag, time_context_for};
use dick_rp::prompt::{assemble_prompt, ChatMessage, PromptContext};
use dick_rp::style_guard::{style_guard, NeuroState, StyleGuardConfig};
use dick_rp::sycophancy::guard_text;
use dick_tree::{MemoryDag, TreeManager};
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct RoleCard {
    pub name: String,
    pub system_prompt: String,
    #[allow(dead_code)]
    pub greeting: String,
    pub keywords: Vec<String>,
    #[allow(dead_code)]
    pub raw: Value,
}

#[derive(Debug, Clone)]
pub struct PollItem {
    pub seq: u64,
    pub kind: String,
    pub data: Value,
}

pub struct AppState {
    pub paths: AppPaths,
    pub config: Mutex<AppConfig>,
    pub tree: Mutex<TreeManager>,
    pub mech: Mutex<MechanismState>,
    pub registry: ServiceRegistry,
    #[allow(dead_code)]
    pub bus: EventBus,
    pub active_roles: Mutex<Vec<RoleCard>>,
    pub last_speaker: Mutex<Option<String>>,
    pub speak_counts: Mutex<HashMap<String, usize>>,
    pub current_world: Mutex<String>,
    pub world_desc: Mutex<String>,
    pub coupled_pack: Mutex<Option<CoupledPack>>,
    pub used_settings: Mutex<HashSet<String>>,
    pub turn_count: Mutex<usize>,
    pub rolling_summary: Mutex<String>,
    pub is_processing: AtomicBool,
    pub abort_flag: AtomicBool,
    pub poll_buf: Mutex<Vec<PollItem>>,
    pub next_seq: Mutex<u64>,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Arc<Self> {
        let _ = paths.ensure_dirs();
        let config = AppConfig::load(&paths.config_path).unwrap_or_default();
        let registry = ServiceRegistry::new();
        let _ = dick_modules::register_all(&registry);
        Arc::new(Self {
            paths,
            config: Mutex::new(config),
            tree: Mutex::new(TreeManager::new()),
            mech: Mutex::new(MechanismState::default()),
            registry,
            bus: EventBus::new(),
            active_roles: Mutex::new(Vec::new()),
            last_speaker: Mutex::new(None),
            speak_counts: Mutex::new(HashMap::new()),
            current_world: Mutex::new(String::new()),
            world_desc: Mutex::new(String::new()),
            coupled_pack: Mutex::new(None),
            used_settings: Mutex::new(HashSet::new()),
            turn_count: Mutex::new(0),
            rolling_summary: Mutex::new(String::new()),
            is_processing: AtomicBool::new(false),
            abort_flag: AtomicBool::new(false),
            poll_buf: Mutex::new(Vec::new()),
            next_seq: Mutex::new(1),
        })
    }

    pub fn push_poll(&self, kind: &str, data: Value) {
        let mut seq_g = self.next_seq.lock().unwrap();
        let seq = *seq_g;
        *seq_g += 1;
        let mut buf = self.poll_buf.lock().unwrap();
        buf.push(PollItem {
            seq,
            kind: kind.to_string(),
            data,
        });
        if buf.len() > 512 {
            let drain = buf.len() - 512;
            buf.drain(..drain);
        }
    }

    pub fn list_json_names(&self, dir: &PathBuf) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    p.file_stem().and_then(|s| s.to_str()).map(String::from)
                } else {
                    None
                }
            })
            .collect();
        names.sort();
        names
    }

    /// Builds the full RP prompt payload using the rewritten `dick-rp` pipeline.
    pub fn build_rp_payload(&self, user_text: &str) -> (Vec<ChatMessage>, Option<String>) {
        let cfg = self.config.lock().unwrap().clone();
        let roles = self.active_roles.lock().unwrap().clone();
        let last_spk = self.last_speaker.lock().unwrap().clone();
        let counts = self.speak_counts.lock().unwrap().clone();

        let speaker = if roles.len() > 1 {
            let candidates: Vec<RoleCandidate> = roles
                .iter()
                .map(|r| RoleCandidate {
                    name: r.name.clone(),
                    keywords: r.keywords.clone(),
                })
                .collect();
            pick_next_speaker(&candidates, user_text, last_spk.as_deref(), &counts)
        } else {
            roles.first().map(|r| r.name.clone())
        };

        let system_base = if let Some(spk) = &speaker {
            roles
                .iter()
                .find(|r| &r.name == spk)
                .map(|r| r.system_prompt.clone())
                .unwrap_or_default()
        } else {
            String::new()
        };

        let tree = self.tree.lock().unwrap();
        let dag = MemoryDag::from_tree(&tree);
        let chain = tree.get_chain(None);
        let isolated = if let Some(spk) = &speaker {
            isolate_for_role(&chain, spk)
        } else {
            chain
        };

        let tail_ids: HashSet<&str> = isolated
            .iter()
            .rev()
            .take(8)
            .map(|n| n.id.as_str())
            .collect();
        let recalled = retrieve_salient_dag(&dag, user_text, speaker.as_deref(), &tail_ids, 3);
        let recall_block = if recalled.is_empty() {
            String::new()
        } else {
            let lines: Vec<String> = recalled
                .iter()
                .map(|n| format!("- {}", n.content.chars().take(120).collect::<String>()))
                .collect();
            format!("【关联记忆召回】\n{}", lines.join("\n"))
        };

        let prev_epoch = isolated.last().and_then(|n| n.epoch_secs());
        let time_notice = time_context_for(prev_epoch, Local::now().timestamp(), cfg.time_scale);
        let world_desc = self.world_desc.lock().unwrap().clone();
        let world_context = [world_desc, time_notice, recall_block]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");

        let coupled_settings = {
            let pack_g = self.coupled_pack.lock().unwrap();
            if let Some(pack) = pack_g.as_ref() {
                let mut turn_g = self.turn_count.lock().unwrap();
                *turn_g += 1;
                let mut used_g = self.used_settings.lock().unwrap();
                if let Ok(sel) = select_settings(pack, *turn_g, user_text, &used_g, None) {
                    for id in &sel.picked {
                        used_g.insert(id.clone());
                    }
                    sel.text
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        };

        let sycophancy_nudge = if cfg.sycophancy_guard {
            guard_text(&isolated)
        } else {
            String::new()
        };
        let neuro_cue = if cfg.style_guard {
            NeuroState::from_chain(&isolated).inner_cue()
        } else {
            String::new()
        };

        let mech_block = self.mech.lock().unwrap().prompt_block();
        let rolling = self.rolling_summary.lock().unwrap().clone();

        let history: Vec<ChatMessage> = isolated
            .iter()
            .filter(|n| n.role != "system")
            .map(|n| ChatMessage {
                role: n.role.clone(),
                content: n.content.clone(),
            })
            .collect();

        let fit = assemble_prompt(
            &PromptContext {
                system_base,
                world_context,
                coupled_settings,
                player_persona: String::new(),
                mechanism_state: mech_block,
                rolling_summary: rolling,
                sycophancy_nudge,
                neuro_cue,
                humanize: cfg.humanize,
                context_budget: cfg.context_budget,
            },
            &history,
        );
        (fit.messages, speaker)
    }

    /// Applies deterministic Style Guard v3 before persisting assistant output to the tree.
    pub fn finalize_assistant_text(&self, raw: &str) -> String {
        let cfg = self.config.lock().unwrap();
        let sg_cfg = StyleGuardConfig {
            enabled: cfg.style_guard,
            long_sentence_mode: cfg.style_guard_long,
            ..Default::default()
        };
        style_guard(raw, &sg_cfg)
    }

    pub fn serialize_messages(&self) -> Vec<Value> {
        let tree = self.tree.lock().unwrap();
        tree.get_chain(None)
            .into_iter()
            .filter(|n| n.role != "system")
            .map(|n| {
                json!({
                    "id": n.id,
                    "role": n.role,
                    "content": n.content,
                    "timestamp": n.timestamp,
                    "speaker": n.speaker(),
                    "metadata": n.metadata,
                })
            })
            .collect()
    }
}

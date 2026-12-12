use std::collections::{HashMap, HashSet};

use dick_rp::couple::{select_settings, CoupledPack, PackRules, SettingEntry, SettingTier};
use dick_rp::groupchat::{pick_next_speaker, RoleCandidate};
use dick_rp::mech::{eval_battle_formula, MechanismState};
use dick_rp::memory::isolate_for_role;
use dick_rp::prompt::{assemble_prompt, ChatMessage, PromptContext};
use dick_rp::style_guard::{style_guard, NeuroState, StyleGuardConfig};
use dick_rp::sycophancy::guard_text;
use dick_tree::TreeManager;
use serde_json::json;

fn main() {
    println!("=== 1. TreeManager 树状对话历史 ===");
    let mut tree = TreeManager::new();
    let sys = tree.add_node("system", "角色设定：雨夜咖啡馆的旧书店店主林晚", None, None);
    let u1 = tree.add_node("user", "你今天怎么把门锁得这么早？", Some(sys), None);
    let a1 = tree.add_node("assistant", "她低头咬了咬嘴唇，把伞靠在门边，「外头风大，没几个人会来。」", Some(u1), None);
    let u2 = tree.add_node("user", "我刚路过巷口，听到后面有人追！快把灯关了！好怕！", Some(a1.clone()), None);
    let a2 = tree.add_node("assistant", "她又低头咬了咬嘴唇，拉下闸刀，「别出声，站到柜台后面去。」", Some(u2), None);
    let u3 = tree.add_node("user", "等等，林晚你手在抖吗？怎么回事！", Some(a2), None);
    let chain = tree.get_chain(None);
    println!("当前分支链条长度: {} 条消息", chain.len());

    println!("\n=== 2. 神经心理学状态感知 (非管控式) ===");
    let neuro = NeuroState::from_chain(&chain);
    println!("Arousal (边缘唤醒度): {:.2}", neuro.arousal);
    println!("WM Load (工作记忆负荷): {:.2}", neuro.wm_load);
    println!("Habituated (语义习惯化词组): {:?}", neuro.habituated_patterns);
    println!("注入提示词的内生线索:\n{}", neuro.inner_cue());

    println!("\n=== 3. 耦合包分层设定调度 ===");
    let pack = CoupledPack {
        id: "rainy_cafe".into(),
        version: "1.0.0.0".into(),
        main: json!({"name": "林晚"}),
        world: json!({"scene": "雨夜旧书店"}),
        mechanics: json!({}),
        rules: PackRules { budget_chars: 60 },
        settings: vec![
            SettingEntry {
                id: "core_persona".into(),
                text: "林晚：嘴硬心软，习惯用小动作掩饰紧张。".into(),
                tier: SettingTier::Core,
                weight: 1.0,
                tags: vec![],
            },
            SettingEntry {
                id: "sec_alley".into(),
                text: "后巷暗门通往老地铁维修通道，平时用旧书架挡着。".into(),
                tier: SettingTier::Secondary,
                weight: 2.0,
                tags: vec!["巷口".into(), "追".into(), "门".into()],
            },
            SettingEntry {
                id: "sec_coffee".into(),
                text: "店里常备手冲耶加雪菲，但今天磨豆机坏了，只能泡速溶黑咖啡。".into(),
                tier: SettingTier::Secondary,
                weight: 1.0,
                tags: vec!["咖啡".into()],
            },
        ],
    };
    let sel = select_settings(&pack, 3, "我刚路过巷口，听到后面有人追！", &HashSet::new(), None).unwrap();
    println!("选中设定 ID: {:?} (跳过: {:?})", sel.picked, sel.skipped);
    println!("注入内容:\n{}", sel.text);

    println!("\n=== 4. 群聊选角 + 物理隔离 ===");
    let roles = vec![
        RoleCandidate { name: "林晚".into(), keywords: vec!["书店".into(), "灯".into()] },
        RoleCandidate { name: "沈墨".into(), keywords: vec!["巷口".into(), "追".into()] },
    ];
    let mut counts = HashMap::new();
    counts.insert("林晚".into(), 2);
    counts.insert("沈墨".into(), 0);
    let next_spk = pick_next_speaker(&roles, "等等，林晚你手在抖吗？", Some("林晚"), &counts);
    println!("本轮选中发言角色: {:?}", next_spk);
    let isolated = isolate_for_role(&chain, "林晚");
    println!("林晚可见历史条数: {}", isolated.len());

    println!("\n=== 5. 机制卡 & 安全战斗公式 ===");
    let mut mech = MechanismState { affection: 62.0, ..Default::default() };
    mech.status.insert("紧张度".into(), 75.0);
    let mut vars = HashMap::new();
    vars.insert("player_atk".into(), 28.0);
    vars.insert("def".into(), 10.0);
    let dmg = eval_battle_formula("max(1, 攻击 × 1.5 - 敌方防御)", &vars).unwrap();
    println!("{} | 战斗公式结果: {:.1}", mech.prompt_block(), dmg);

    println!("\n=== 6. 结构化 Prompt 组装与预算裁剪 ===");
    let history: Vec<ChatMessage> = isolated
        .iter()
        .filter(|n| n.role != "system")
        .map(|n| ChatMessage { role: n.role.clone(), content: n.content.clone() })
        .collect();
    let fit = assemble_prompt(
        &PromptContext {
            system_base: "你是林晚，旧书店店主。".into(),
            world_context: "雨夜，停电后的旧书店。".into(),
            coupled_settings: sel.text,
            player_persona: String::new(),
            mechanism_state: mech.prompt_block(),
            rolling_summary: String::new(),
            sycophancy_nudge: guard_text(&isolated),
            neuro_cue: neuro.inner_cue(),
            humanize: true,
            context_budget: Some(4096),
        },
        &history,
    );
    println!("组装消息数: {} (估算 tokens: {}, 裁剪掉: {})",
        fit.messages.len(), fit.estimated_tokens, fit.dropped.len());

    println!("\n=== 7. 非管控式 StyleGuard 输出透传 ===");
    let raw_reply = "她把手指收进袖口里，没接话，只往门缝外瞥了一眼。";
    let final_reply = style_guard(raw_reply, &StyleGuardConfig::default());
    println!("原始输出 == 最终输出: {}", raw_reply == final_reply);
}

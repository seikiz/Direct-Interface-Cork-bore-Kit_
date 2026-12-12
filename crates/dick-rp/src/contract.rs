//! JSON contract loader for RP rules (`design/rp_contract.json`),
//! replacing overly hardcoded keyword/label/preset tables with editable data.

use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Deserialize)]
pub struct SycophancyLists {
    pub agree: Vec<String>,
    pub apology: Vec<String>,
    pub praise: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RpContract {
    pub arousal_keywords: Vec<String>,
    pub sycophancy: SycophancyLists,
    pub formula_labels: Vec<(String, String)>,
    pub formula_presets: Value,
}

impl Default for RpContract {
    fn default() -> Self {
        Self {
            arousal_keywords: ["快", "别", "救", "痛", "怕", "哭", "怒", "讨厌", "喜欢", "心跳", "紧张", "急"]
                .into_iter().map(String::from).collect(),
            sycophancy: SycophancyLists {
                agree: ["好的", "当然", "没问题", "你说得对", "确实", "是啊", "都听你的", "可以呀", "嗯嗯"]
                    .into_iter().map(String::from).collect(),
                apology: ["对不起", "抱歉", "是我不好", "我错了", "别生气", "原谅我"]
                    .into_iter().map(String::from).collect(),
                praise: ["你真", "你好厉害", "太棒了", "好厉害", "真厉害", "你最好了", "真聪明"]
                    .into_iter().map(String::from).collect(),
            },
            formula_labels: [
                ("我方攻击", "player_atk"), ("玩家攻击", "player_atk"),
                ("我方防御", "player_def"), ("玩家防御", "player_def"),
                ("敌方攻击", "atk"), ("对方攻击", "atk"),
                ("敌方防御", "def"), ("对方防御", "def"),
                ("好感度", "affection"), ("攻击力", "player_atk"), ("防御力", "player_def"),
                ("暴击率", "crit"), ("最大值", "max"), ("最小值", "min"),
                ("四舍五入", "round"), ("绝对值", "abs"),
                ("攻击", "player_atk"), ("防御", "player_def"),
                ("速度", "spd"), ("灵力", "mp"), ("法力", "mp"), ("生命", "hp"), ("血量", "hp"),
                ("好感", "affection"), ("体力", "stamina"), ("精力", "stamina"),
                ("理智", "san"), ("魅力", "charm"), ("暴击", "crit"),
                ("等级", "level"), ("回合", "turn"),
                ("取大", "max"), ("取小", "min"), ("取整", "floor"),
                ("保底", "clamp"), ("限制", "clamp"),
                ("速", "spd"), ("灵", "mp"), ("血", "hp"),
            ].into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            formula_presets: json!([
                { "name": "物理普攻", "expr": "取大(1, 攻击 × 1.2 - 敌方防御)" },
                { "name": "技能爆发", "expr": "取大(5, 攻击 × 180% - 敌方防御 × 0.5)" },
                { "name": "好感羁绊技", "expr": "取大(1, 攻击 × (1 + 好感 × 0.5%) - 敌方防御)" },
                { "name": "固定保底伤害", "expr": "保底(攻击 - 敌方防御, 10, 999)" }
            ]),
        }
    }
}

pub fn rp_contract() -> &'static RpContract {
    static CONTRACT: OnceLock<RpContract> = OnceLock::new();
    CONTRACT.get_or_init(|| {
        for path in ["design/rp_contract.json", "../../design/rp_contract.json"] {
            if let Ok(raw) = std::fs::read_to_string(path) {
                if let Ok(parsed) = serde_json::from_str::<RpContract>(&raw) {
                    return parsed;
                }
            }
        }
        RpContract::default()
    })
}

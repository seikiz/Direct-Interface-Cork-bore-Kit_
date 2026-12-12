use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub description: String,
}

pub fn builtin_plugins() -> Vec<PluginInfo> {
    vec![
        PluginInfo {
            id: "dice".into(),
            name: "TRPG 骰子".into(),
            enabled: true,
            description: "支持 XdY+Z 检定与 /roll 指令".into(),
        },
        PluginInfo {
            id: "galgame_choices".into(),
            name: "Galgame 分支选项".into(),
            enabled: true,
            description: "根据当前剧情生成可选行动分支".into(),
        },
        PluginInfo {
            id: "worldpack".into(),
            name: "世界观卡包".into(),
            enabled: true,
            description: "加载 world_packs/ 下的预设世界观".into(),
        },
        PluginInfo {
            id: "memory_chain".into(),
            name: "树状记忆链".into(),
            enabled: true,
            description: "显著性检索与角色物理隔离".into(),
        },
    ]
}

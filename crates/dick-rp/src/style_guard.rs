//! Neuropsychological Expression Modulator (replaces controlling post-hoc text policing).
//!
//! Instead of forcibly rewriting or censoring generated text, this module models
//! human-like neuropsychological dynamics that shape *how* expression naturally shifts:
//! 1. **Limbic Arousal & Prefrontal Monitoring (Yerkes-Dodson / Affective Gating)**:
//!    High emotional arousal relaxes polished essay-style monitoring into immediate,
//!    sensory-anchored, or fragmented expression; low arousal allows associative drift.
//! 2. **Working Memory Bottleneck (Cowan ~4 chunks / Baddeley Phonological Loop)**:
//!    Tracks conversational load so the character naturally focuses on 1-2 salient cues
//!    rather than reciting everything symmetrically.
//! 3. **Neural Habituation & Refractory Period (Stimulus-Specific Adaptation)**:
//!    When a phrasing pattern repeats across recent turns, its excitability decays,
//!    nudging a natural shift in sensory modality or phrasing without banning words.
//! 4. **Zero Post-Hoc Control by Default**:
//!    `style_guard()` preserves the character's raw voice untouched unless `legacy_rewrite`
//!    is explicitly enabled.

use std::collections::{HashMap, HashSet};

use dick_tree::MessageNode;

#[derive(Debug, Clone)]
pub struct StyleGuardConfig {
    /// Master switch for neuropsychological modulation.
    pub enabled: bool,
    /// Legacy post-hoc text rewriting is OFF by default ("不要管控").
    pub legacy_rewrite: bool,
    /// Preserved for config compatibility; unused when `legacy_rewrite == false`.
    pub long_sentence_mode: bool,
}

impl Default for StyleGuardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            legacy_rewrite: false,
            long_sentence_mode: false,
        }
    }
}

/// Snapshot of the character's simulated neuropsychological state for the current turn.
#[derive(Debug, Clone)]
pub struct NeuroState {
    /// Emotional / limbic arousal in `[0.0, 1.0]` (0 = calm/DMN, 1 = high urgency/affect).
    pub arousal: f32,
    /// Working-memory cognitive load in `[0.0, 1.0]`.
    pub wm_load: f32,
    /// Habituated (fatigued) phrases from recent assistant turns due to neural adaptation.
    pub habituated_patterns: Vec<String>,
}

impl NeuroState {
    /// Estimates neuropsychological state from the recent conversation chain.
    pub fn from_chain(chain: &[&MessageNode]) -> Self {
        let recent: Vec<&MessageNode> = chain
            .iter()
            .rev()
            .filter(|n| n.role != "system")
            .take(6)
            .copied()
            .collect();

        let last_user = recent
            .iter()
            .find(|n| n.role == "user")
            .map(|n| n.content.as_str())
            .unwrap_or("");

        let arousal = estimate_arousal(last_user);
        let wm_load = estimate_wm_load(&recent);

        let recent_ai: Vec<&str> = recent
            .iter()
            .filter(|n| n.role == "assistant")
            .map(|n| n.content.as_str())
            .collect();
        let habituated_patterns = detect_repeated_cliches(&recent_ai, 2);

        Self {
            arousal,
            wm_load,
            habituated_patterns,
        }
    }

    /// Produces a gentle, non-controlling inner-state cue (never rules or bans)
    /// to reflect human cognitive/affective dynamics in the prompt.
    pub fn inner_cue(&self) -> String {
        let mut cues = Vec::new();

        if self.arousal >= 0.65 {
            cues.push(
                "当前情绪唤醒度偏高：前额叶对修辞的刻意修饰会自然放松，反应更直接、带一点停顿或感官细节，不必把每句话都说得工整。",
            );
        } else if self.arousal <= 0.25 {
            cues.push(
                "当前处于低唤醒/默认模式状态：思绪可以自然游走，允许出现随口一提的联想、半句留白或生活化的走神。",
            );
        }

        if self.wm_load >= 0.70 {
            cues.push(
                "工作记忆负荷较重：人类一次通常只抓得住眼下最在意的一两个点，不必面面俱到地逐条回应。",
            );
        }

        if !self.habituated_patterns.is_empty() {
            return format!(
                "【神经状态与习惯化感知】\n{}\n近期重复出现过的表达（「{}」）已产生语义习惯化，表达重心可自然转向别的感官或动作。",
                cues.join("\n"),
                self.habituated_patterns.join(" / ")
            );
        }

        if cues.is_empty() {
            return String::new();
        }

        format!("【神经状态感知】\n{}", cues.join("\n"))
    }
}

fn estimate_arousal(text: &str) -> f32 {
    if text.trim().is_empty() {
        return 0.35;
    }
    let mut score: f32 = 0.30;
    let exclamations = text.matches('！').count() + text.matches('!').count();
    let questions = text.matches('？').count() + text.matches('?').count();
    score += (exclamations as f32) * 0.15;
    score += (questions as f32) * 0.08;

    const HIGH_AROUSAL_CUES: &[&str] = &[
        "快", "别", "救", "痛", "怕", "哭", "怒", "讨厌", "喜欢", "心跳", "紧张", "急",
    ];
    for kw in HIGH_AROUSAL_CUES {
        if text.contains(kw) {
            score += 0.12;
        }
    }
    score.clamp(0.0, 1.0)
}

fn estimate_wm_load(recent: &[&MessageNode]) -> f32 {
    if recent.is_empty() {
        return 0.2;
    }
    let total_chars: usize = recent.iter().map(|n| n.content.chars().count()).sum();
    (total_chars as f32 / 900.0).clamp(0.1, 1.0)
}

/// Non-controlling pass-through by default: preserves the character's raw expression untouched.
pub fn style_guard(text: &str, cfg: &StyleGuardConfig) -> String {
    if !cfg.enabled || !cfg.legacy_rewrite {
        return text.to_string();
    }
    // Only if someone explicitly opts into legacy_rewrite, trim trailing whitespace cleanly.
    text.trim().to_string()
}

/// Detects repeated 5+ char phrases across recent assistant turns (neural habituation signal).
pub fn detect_repeated_cliches(recent_assistant_turns: &[&str], min_turns: usize) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for turn in recent_assistant_turns {
        let chars: Vec<char> = turn
            .chars()
            .filter(|c| !c.is_whitespace() && !"，。！？、；：“”「」".contains(*c))
            .collect();
        let mut seen_in_turn = HashSet::new();
        for w in chars.windows(5) {
            let gram: String = w.iter().collect();
            if seen_in_turn.insert(gram.clone()) {
                *counts.entry(gram).or_insert(0) += 1;
            }
        }
    }
    let mut fatigued: Vec<(String, usize)> = counts
        .into_iter()
        .filter(|(_, c)| *c >= min_turns.max(2))
        .collect();
    fatigued.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    fatigued.into_iter().take(4).map(|(g, _)| g).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_guard_does_not_control_or_rewrite_output_by_default() {
        let cfg = StyleGuardConfig::default();
        let raw = "她缓缓地凝视着他，「我的眼眸只看着你」。";
        assert_eq!(style_guard(raw, &cfg), raw);
    }

    #[test]
    fn neuro_state_models_arousal_and_habituation() {
        let mut n1 = MessageNode::new("user", "快走！别回头！我好怕！", None, None);
        n1.role = "user".into();
        let a1 = MessageNode::new("assistant", "她低头咬了咬嘴唇，没说话。", None, None);
        let a2 = MessageNode::new("assistant", "她又低头咬了咬嘴唇，转过身。", None, None);
        let chain = vec![&a1, &a2, &n1];
        let neuro = NeuroState::from_chain(&chain);
        assert!(neuro.arousal >= 0.65);
        assert!(!neuro.habituated_patterns.is_empty());
        assert!(neuro.inner_cue().contains("情绪唤醒度偏高"));
    }
}

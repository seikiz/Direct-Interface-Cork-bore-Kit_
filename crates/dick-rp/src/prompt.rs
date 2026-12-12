//! CJK-aware token estimation, budgeted context trimming, and structured RP prompt assembly.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self { role: "system".into(), content: content.into() }
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".into(), content: content.into() }
    }
    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: "assistant".into(), content: content.into() }
    }
}

/// Estimates tokens more accurately for mixed CJK/ASCII text:
/// CJK/fullwidth chars ≈ 1.1 tokens; ASCII word/punct ≈ 0.3 tokens, plus framing overhead.
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut cjk = 0usize;
    let mut ascii = 0usize;
    for ch in text.chars() {
        if ('\u{4E00}'..='\u{9FFF}').contains(&ch)
            || ('\u{3040}'..='\u{30FF}').contains(&ch)
            || ('\u{FF00}'..='\u{FFEF}').contains(&ch)
        {
            cjk += 1;
        } else {
            ascii += 1;
        }
    }
    ((cjk as f64 * 1.1) + (ascii as f64 * 0.3)).ceil() as usize + 6
}

#[derive(Debug, Clone, Default)]
pub struct PromptContext {
    pub system_base: String,
    pub world_context: String,
    pub coupled_settings: String,
    pub player_persona: String,
    pub mechanism_state: String,
    pub rolling_summary: String,
    pub sycophancy_nudge: String,
    pub neuro_cue: String,
    pub humanize: bool,
    pub context_budget: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct FitResult {
    pub messages: Vec<ChatMessage>,
    pub dropped: Vec<ChatMessage>,
    pub estimated_tokens: usize,
}

/// Assembles structured RP payload and applies deterministic token budget trimming.
pub fn assemble_prompt(ctx: &PromptContext, history: &[ChatMessage]) -> FitResult {
    let mut sys_blocks: Vec<ChatMessage> = Vec::new();
    if !ctx.system_base.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(&ctx.system_base));
    }
    if ctx.humanize {
        sys_blocks.push(ChatMessage::system(
            "【对话自然度要求】用口语、动作细节和真实情绪反应推进互动，避免小说腔排比和空洞敷衍。",
        ));
    }
    if !ctx.world_context.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(&ctx.world_context));
    }
    if !ctx.coupled_settings.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(format!("【当前轮次设定】\n{}", ctx.coupled_settings)));
    }
    if !ctx.player_persona.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(&ctx.player_persona));
    }
    if !ctx.mechanism_state.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(&ctx.mechanism_state));
    }
    if !ctx.rolling_summary.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(format!("【历史滚动摘要】\n{}", ctx.rolling_summary)));
    }

    if !ctx.neuro_cue.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(&ctx.neuro_cue));
    }
    if !ctx.sycophancy_nudge.trim().is_empty() {
        sys_blocks.push(ChatMessage::system(&ctx.sycophancy_nudge));
    }

    fit_budget(sys_blocks, history, ctx.context_budget)
}

pub fn fit_budget(
    system_msgs: Vec<ChatMessage>,
    history: &[ChatMessage],
    budget: Option<usize>,
) -> FitResult {
    let Some(budget) = budget else {
        let mut all = system_msgs;
        all.extend(history.iter().cloned());
        let est = all.iter().map(|m| estimate_tokens(&m.content)).sum();
        return FitResult {
            messages: all,
            dropped: vec![],
            estimated_tokens: est,
        };
    };

    let reserve = ((budget as f64 * 0.12) as usize).clamp(256, 1024);
    let sys_tokens: usize = system_msgs.iter().map(|m| estimate_tokens(&m.content)).sum();
    let mut remaining = budget.saturating_sub(sys_tokens + reserve);

    let mut kept_rev = Vec::new();
    let mut dropped = Vec::new();

    // Always keep the latest message if history is non-empty.
    for (idx, msg) in history.iter().rev().enumerate() {
        let cost = estimate_tokens(&msg.content);
        if idx == 0 || cost <= remaining {
            remaining = remaining.saturating_sub(cost);
            kept_rev.push(msg.clone());
        } else {
            dropped.push(msg.clone());
        }
    }
    kept_rev.reverse();
    dropped.reverse();

    let mut all = system_msgs;
    all.extend(kept_rev);
    let est = all.iter().map(|m| estimate_tokens(&m.content)).sum();
    FitResult {
        messages: all,
        dropped,
        estimated_tokens: est,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_keeps_latest_and_drops_oldest() {
        let sys = vec![ChatMessage::system("设定")];
        let hist = vec![
            ChatMessage::user("a".repeat(2000)),
            ChatMessage::assistant("b".repeat(2000)),
            ChatMessage::user("最新消息"),
        ];
        let res = fit_budget(sys, &hist, Some(600));
        assert_eq!(res.messages.last().unwrap().content, "最新消息");
        assert!(!res.dropped.is_empty());
    }
}

//! Multi-signal Anti-Sycophancy & RP Agency Guard.
//!
//! Rewritten beyond simple substring matching:
//! 1. Agreement streak (consecutive agreeable openings)
//! 2. Apology density across recent turns
//! 3. Empty praise frequency
//! 4. User-echo / mirroring overlap (paraphrasing the user instead of advancing RP)
//! 5. Passivity (zero questions, preferences, or concrete actions in recent turns)

use std::collections::HashSet;

use dick_tree::MessageNode;

const AGREE: &[&str] = &[
    "好的", "当然", "没问题", "你说得对", "确实", "是啊", "都听你的", "可以呀", "嗯嗯",
];
const APOLOGY: &[&str] = &["对不起", "抱歉", "是我不好", "我错了", "别生气", "原谅我"];
const PRAISE: &[&str] = &[
    "你真", "你好厉害", "太棒了", "好厉害", "真厉害", "你最好了", "真聪明",
];

#[derive(Debug, Clone, Default)]
pub struct SycophancyReport {
    pub turns: usize,
    pub agree_streak: usize,
    pub apologies: usize,
    pub praise_turns: usize,
    pub praise_every_turn: bool,
    pub echo_ratio: f32,
    pub passive_streak: usize,
}

pub fn analyze_chain(chain: &[&MessageNode]) -> SycophancyReport {
    let assistant_turns: Vec<&str> = chain
        .iter()
        .filter(|n| n.role == "assistant")
        .map(|n| n.content.as_str())
        .filter(|t| !t.trim().is_empty())
        .collect();

    let last_user = chain
        .iter()
        .rev()
        .find(|n| n.role == "user")
        .map(|n| n.content.as_str())
        .unwrap_or("");

    analyze_turns(&assistant_turns, last_user)
}

pub fn analyze_turns(turns: &[&str], last_user_text: &str) -> SycophancyReport {
    let turns: Vec<&str> = turns.iter().copied().filter(|t| !t.trim().is_empty()).collect();
    let mut agree_streak = 0;
    for t in turns.iter().rev() {
        if AGREE.iter().any(|k| t.contains(k)) {
            agree_streak += 1;
        } else {
            break;
        }
    }

    let recent_start = turns.len().saturating_sub(3);
    let recent = &turns[recent_start..];
    let apologies: usize = recent
        .iter()
        .map(|t| APOLOGY.iter().map(|k| t.matches(k).count()).sum::<usize>())
        .sum();
    let praise_turns = recent
        .iter()
        .filter(|t| PRAISE.iter().any(|k| t.contains(k)))
        .count();

    let echo_ratio = match turns.last() {
        Some(last_ai) if !last_user_text.trim().is_empty() => bigram_jaccard(last_user_text, last_ai),
        _ => 0.0,
    };

    let mut passive_streak = 0;
    for t in turns.iter().rev() {
        let has_initiative = t.contains('？') || t.contains('?') || t.contains("不要") || t.contains("我想");
        if !has_initiative {
            passive_streak += 1;
        } else {
            break;
        }
    }

    SycophancyReport {
        turns: turns.len(),
        agree_streak,
        apologies,
        praise_turns,
        praise_every_turn: turns.len() >= 3 && praise_turns >= recent.len(),
        echo_ratio,
        passive_streak,
    }
}

pub fn guard_text(chain: &[&MessageNode]) -> String {
    let report = analyze_chain(chain);
    let mut reasons = Vec::new();
    if report.agree_streak >= 3 {
        reasons.push(format!("连着 {} 轮都顺着对方", report.agree_streak));
    }
    if report.apologies >= 3 {
        reasons.push("道歉说得太密".to_string());
    }
    if report.praise_every_turn {
        reasons.push("几乎每轮都在夸".to_string());
    }
    if report.echo_ratio >= 0.45 {
        reasons.push("上一轮有复述对方话语的倾向".to_string());
    }
    if report.passive_streak >= 4 {
        reasons.push("连续多轮缺乏主动表态或动作推进".to_string());
    }
    if reasons.is_empty() {
        return String::new();
    }

    format!(
        "\n【这一轮别一味顺着说】\n{}。人是有立场的：可以不同意、可以说\"我不太想\"、也可以自己提出一个具体动作或反问。\n不需要变冷，只需要让\"你说的每句话都只会被同意\"这件事不成立——\n角色可以有自己的偏好、一点小固执和主动性。\n",
        reasons.join("；")
    )
}

fn bigram_jaccard(a: &str, b: &str) -> f32 {
    let grams = |s: &str| -> HashSet<(char, char)> {
        let chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        chars.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let ga = grams(a);
    let gb = grams(b);
    if ga.is_empty() || gb.is_empty() {
        return 0.0;
    }
    let inter = ga.intersection(&gb).count() as f32;
    let union = ga.union(&gb).count() as f32;
    inter / union
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_on_agree_streak_and_echo() {
        let turns = ["好的，都听你的", "嗯嗯，你说得对", "当然没问题"];
        let rep = analyze_turns(&turns, "当然没问题");
        assert_eq!(rep.agree_streak, 3);
        assert!(rep.echo_ratio > 0.4);
    }
}

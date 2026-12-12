//! Fair group chat speaker scheduler (anti-starvation + @mention + cooldown)
//! and Lookahead branch speculator trait.

use std::collections::HashMap;

use crate::prompt::ChatMessage;

#[derive(Debug, Clone)]
pub struct RoleCandidate {
    pub name: String,
    pub keywords: Vec<String>,
}

/// Picks the next speaker in group chat fairly:
/// 1. Explicit mention in `user_text` gets highest priority
/// 2. Avoids repeating `last_speaker` when other roles exist
/// 3. Balances by `speak_counts` so no character is starved
pub fn pick_next_speaker(
    roles: &[RoleCandidate],
    user_text: &str,
    last_speaker: Option<&str>,
    speak_counts: &HashMap<String, usize>,
) -> Option<String> {
    if roles.is_empty() {
        return None;
    }
    if roles.len() == 1 {
        return Some(roles[0].name.clone());
    }

    let mut best: Option<(&str, f64)> = None;
    for r in roles {
        let mut score = 0.0;
        if user_text.contains(&r.name) {
            score += 100.0;
        }
        for kw in &r.keywords {
            if !kw.is_empty() && user_text.contains(kw.as_str()) {
                score += 20.0;
            }
        }
        if last_speaker == Some(r.name.as_str()) {
            score -= 15.0;
        }
        let cnt = speak_counts.get(&r.name).copied().unwrap_or(0) as f64;
        score -= cnt * 2.5;

        if best.is_none_or(|(_, b)| score > b) {
            best = Some((r.name.as_str(), score));
        }
    }
    best.map(|(n, _)| n.to_string())
}

/// Optional lookahead branch speculator hook:
/// given the assembled prompt payload, can return a pre-selected response or `None` to proceed normally.
pub trait Speculator: Send + Sync {
    fn speculate(&self, messages: &[ChatMessage]) -> Option<String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prioritizes_mentioned_and_avoids_starvation() {
        let roles = vec![
            RoleCandidate { name: "艾琳".into(), keywords: vec!["魔法".into()] },
            RoleCandidate { name: "莉莉".into(), keywords: vec!["剑术".into()] },
        ];
        let mut counts = HashMap::new();
        counts.insert("艾琳".into(), 5);
        counts.insert("莉莉".into(), 0);

        let next = pick_next_speaker(&roles, "今天天气不错", Some("艾琳"), &counts).unwrap();
        assert_eq!(next, "莉莉");

        let mentioned = pick_next_speaker(&roles, "艾琳你怎么看？", Some("艾琳"), &counts).unwrap();
        assert_eq!(mentioned, "艾琳");
    }
}

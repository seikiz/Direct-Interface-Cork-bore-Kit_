//! Physical memory isolation (group chat), time-gap awareness, and salience memory retrieval.

use dick_tree::MessageNode;

/// Filters conversation chain for a specific role in group chat:
/// keeps system/user messages, messages spoken by `role_name`, or messages explicitly
/// visible to `role_name` (when `metadata.visible_to` is present).
pub fn isolate_for_role<'a>(chain: &'a [&'a MessageNode], role_name: &str) -> Vec<&'a MessageNode> {
    chain
        .iter()
        .copied()
        .filter(|node| {
            if let Some(vis) = node.metadata.get("visible_to").and_then(|v| v.as_array()) {
                return vis.iter().any(|item| item.as_str() == Some(role_name));
            }
            if let Some(private_to) = node.metadata.get("private_to").and_then(|v| v.as_str()) {
                return private_to == role_name;
            }
            true
        })
        .collect()
}

/// Generates a natural time-gap notice when significant real-world time has passed.
pub fn time_context_for(prev_epoch: Option<i64>, now_epoch: i64, time_scale: f64) -> String {
    let Some(prev) = prev_epoch else {
        return String::new();
    };
    let delta = ((now_epoch - prev).max(0) as f64) * time_scale.max(0.1);
    if delta < 1800.0 {
        String::new()
    } else if delta < 86400.0 {
        let hours = (delta / 3600.0).round() as i64;
        format!("【时间流逝】距离上一轮对话大约过去了 {hours} 小时。")
    } else {
        let days = (delta / 86400.0).round() as i64;
        format!("【时间流逝】距离上一轮对话大约过去了 {days} 天。")
    }
}

/// Scores and retrieves top-k salient historical nodes matching `query` (excluding the most recent `skip_tail`).
pub fn retrieve_salient<'a>(
    chain: &'a [&'a MessageNode],
    query: &str,
    skip_tail: usize,
    top_k: usize,
) -> Vec<&'a MessageNode> {
    if chain.len() <= skip_tail || query.trim().is_empty() || top_k == 0 {
        return Vec::new();
    }
    let pool = &chain[..chain.len() - skip_tail];
    let q_chars: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
    if q_chars.len() < 2 {
        return Vec::new();
    }

    let mut scored: Vec<(&MessageNode, f64)> = pool
        .iter()
        .filter(|n| n.role != "system" && !n.content.trim().is_empty())
        .filter_map(|node| {
            let mut hits = 0usize;
            for w in q_chars.windows(2) {
                let bg: String = w.iter().collect();
                if node.content.contains(&bg) {
                    hits += 1;
                }
            }
            if hits == 0 {
                return None;
            }
            let pinned_bonus = if node.metadata.get("pinned").and_then(|v| v.as_bool()) == Some(true) {
                3.0
            } else {
                0.0
            };
            Some((*node, hits as f64 + pinned_bonus))
        })
        .collect();

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(top_k).map(|(n, _)| n).collect()
}

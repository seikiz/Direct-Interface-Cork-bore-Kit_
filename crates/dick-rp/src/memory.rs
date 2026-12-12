//! Physical memory isolation (group chat), time-gap awareness, and DAG-indexed salience retrieval.

use std::collections::HashSet;

use dick_tree::{MemoryDag, MessageNode};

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

/// Logic-safe, DAG-indexed salience retrieval:
/// - Queries `MemoryIndex` inverted bigrams (automatically skipping `Supersedes`-invalidated facts)
/// - Enforces per-role physical isolation (`visible_to` / `private_to`)
/// - Excludes `exclude_ids` (e.g., turns already in the immediate context window)
pub fn retrieve_salient_dag<'a>(
    dag: &'a MemoryDag,
    query: &str,
    role_name: Option<&str>,
    exclude_ids: &HashSet<&str>,
    top_k: usize,
) -> Vec<&'a MessageNode> {
    if query.trim().is_empty() || top_k == 0 {
        return Vec::new();
    }
    let candidates = dag.index.query_candidates(query);
    let mut scored: Vec<(&MessageNode, f64)> = candidates
        .into_iter()
        .filter_map(|(id, hits)| {
            if exclude_ids.contains(id.as_str()) {
                return None;
            }
            let node = dag.nodes.get(&id)?;
            if node.role == "system" || node.content.trim().is_empty() {
                return None;
            }
            if let Some(role) = role_name {
                if let Some(vis) = node.metadata.get("visible_to").and_then(|v| v.as_array()) {
                    if !vis.iter().any(|item| item.as_str() == Some(role)) {
                        return None;
                    }
                }
                if let Some(priv_to) = node.metadata.get("private_to").and_then(|v| v.as_str()) {
                    if priv_to != role {
                        return None;
                    }
                }
            }
            let pinned_bonus = if dag.index.is_pinned(&id) { 3.0 } else { 0.0 };
            let score = hits as f64 + pinned_bonus;
            (score > 0.0).then_some((node, score))
        })
        .collect();

    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    scored.into_iter().take(top_k).map(|(n, _)| n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dick_tree::EdgeKind;

    #[test]
    fn dag_retrieval_skips_superseded_and_respects_isolation() {
        let mut dag = MemoryDag::new();
        let old_fact = MessageNode::new("assistant", "咖啡馆后门锁死了。", None, None);
        let new_fact = MessageNode::new("assistant", "咖啡馆后门其实开着。", None, None);
        let mut secret = MessageNode::new("assistant", "咖啡馆地下室藏着钥匙。", None, None);
        secret
            .metadata
            .insert("private_to".into(), serde_json::json!("沈墨"));

        let old_id = old_fact.id.clone();
        let new_id = new_fact.id.clone();
        dag.upsert_node(old_fact);
        dag.upsert_node(new_fact);
        dag.upsert_node(secret);
        dag.add_edge(&new_id, &old_id, EdgeKind::Supersedes).unwrap();

        let res = retrieve_salient_dag(&dag, "咖啡馆后门钥匙", Some("林晚"), &HashSet::new(), 5);
        let texts: Vec<&str> = res.iter().map(|n| n.content.as_str()).collect();
        assert_eq!(texts, vec!["咖啡馆后门其实开着。"]);
    }
}

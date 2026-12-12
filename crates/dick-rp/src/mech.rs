//! Safe recursive-descent battle formula evaluator, mechanism state machine, and card mode blocks.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

use crate::contract::rp_contract;

#[derive(Debug, Error)]
pub enum MechError {
    #[error("formula error: {0}")]
    Formula(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StatusValue {
    Num(f64),
    Text(String),
}

impl StatusValue {
    pub fn display(&self) -> String {
        match self {
            StatusValue::Num(n) => format!("{n:.0}"),
            StatusValue::Text(s) => s.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusField {
    pub key: String,
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub min: i64,
    pub max: i64,
    pub initial: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MechanismState {
    #[serde(default = "default_affection")]
    pub affection: f64,
    #[serde(default)]
    pub status: HashMap<String, StatusValue>,
    #[serde(default)]
    pub fields: Vec<StatusField>,
    #[serde(default)]
    pub flags: HashMap<String, bool>,
}

fn default_affection() -> f64 {
    50.0
}

impl Default for MechanismState {
    fn default() -> Self {
        Self {
            affection: default_affection(),
            status: HashMap::new(),
            fields: Vec::new(),
            flags: HashMap::new(),
        }
    }
}

impl MechanismState {
    pub fn apply_affection_delta(&mut self, delta: f64) {
        self.affection = (self.affection + delta).clamp(0.0, 100.0);
    }

    /// Foolproof status setter: accepts numbers or text, auto-registers UI field metadata.
    pub fn set_status_auto(&mut self, raw_key: &str, raw_val: &str) {
        let key = raw_key.trim();
        let val_str = raw_val.trim();
        if key.is_empty() || val_str.is_empty() {
            return;
        }
        if matches!(key, "好感" | "好感度" | "affection") {
            if let Ok(n) = val_str.parse::<f64>() {
                self.affection = n.clamp(0.0, 100.0);
            }
            return;
        }
        if let Ok(n) = val_str.parse::<f64>() {
            self.status.insert(key.to_string(), StatusValue::Num(n));
            self.ensure_field(key, "int", json!(n.round() as i64));
        } else {
            self.status
                .insert(key.to_string(), StatusValue::Text(val_str.to_string()));
            self.ensure_field(key, "text", json!(val_str));
        }
    }

    /// Foolproof delta setter for numeric status (e.g., `紧张度+10`, `体力-5`).
    pub fn add_status_delta(&mut self, raw_key: &str, delta: f64) {
        let key = raw_key.trim();
        if key.is_empty() {
            return;
        }
        if matches!(key, "好感" | "好感度" | "affection") {
            self.apply_affection_delta(delta);
            return;
        }
        let cur = match self.status.get(key) {
            Some(StatusValue::Num(n)) => *n,
            _ => 0.0,
        };
        let next = (cur + delta).clamp(0.0, 100.0);
        self.status.insert(key.to_string(), StatusValue::Num(next));
        self.ensure_field(key, "int", json!(next.round() as i64));
    }

    fn ensure_field(&mut self, key: &str, field_type: &str, initial: Value) {
        if !self.fields.iter().any(|f| f.key == key) {
            self.fields.push(StatusField {
                key: key.to_string(),
                name: key.to_string(),
                field_type: field_type.to_string(),
                min: 0,
                max: 100,
                initial,
            });
        }
    }

    /// Parses foolproof inline tags like `[好感+5]`, `【紧张度+10】`, `[状态:心情=开心]`,
    /// updates state automatically, and strips the tags from visible output.
    pub fn apply_foolproof_tags(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            let next_bracket = rest.find(['[', '【']);
            let Some(start) = next_bracket else {
                out.push_str(rest);
                break;
            };
            out.push_str(&rest[..start]);
            let after_open = &rest[start..];
            let (open_len, close_ch) = if after_open.starts_with('【') {
                ('【'.len_utf8(), '】')
            } else {
                (1, ']')
            };
            let inner_and_tail = &after_open[open_len..];
            if let Some(end_rel) = inner_and_tail.find(close_ch) {
                let tag = &inner_and_tail[..end_rel];
                if !self.try_apply_tag(tag) {
                    // Not a status tag -> preserve original bracketed text
                    out.push_str(&after_open[..open_len + end_rel + close_ch.len_utf8()]);
                }
                rest = &inner_and_tail[end_rel + close_ch.len_utf8()..];
            } else {
                out.push_str(after_open);
                break;
            }
        }
        out.trim().to_string()
    }

    fn try_apply_tag(&mut self, raw: &str) -> bool {
        let mut tag = raw.trim();
        for prefix in ["状态:", "状态：", "status:", "status："] {
            if let Some(stripped) = tag.strip_prefix(prefix) {
                tag = stripped.trim();
                break;
            }
        }
        if let Some((k, v)) = tag.split_once('=').or_else(|| tag.split_once(':')).or_else(|| tag.split_once('：')) {
            self.set_status_auto(k, v);
            return true;
        }
        if let Some((k, delta_s)) = tag.split_once('+') {
            if let Ok(d) = delta_s.trim().parse::<f64>() {
                self.add_status_delta(k, d);
                return true;
            }
        }
        if let Some((k, delta_s)) = tag.rsplit_once('-') {
            if !k.trim().is_empty() {
                if let Ok(d) = delta_s.trim().parse::<f64>() {
                    self.add_status_delta(k, -d);
                    return true;
                }
            }
        }
        false
    }

    pub fn prompt_block(&self) -> String {
        let mut parts = vec![format!("好感度：{:.0}/100", self.affection)];
        if !self.status.is_empty() {
            let mut kvs: Vec<_> = self.status.iter().collect();
            kvs.sort_by_key(|(k, _)| *k);
            let s = kvs
                .into_iter()
                .map(|(k, v)| format!("{k}={}", v.display()))
                .collect::<Vec<_>>()
                .join("，");
            parts.push(format!("状态：{s}"));
        }
        format!("【当前机制状态】{}", parts.join(" | "))
    }

    /// Returns `{ config, state }` directly consumable by `web/` `renderMechanism()`.
    pub fn to_ui_snapshot(&self) -> Value {
        let status_map: serde_json::Map<String, Value> = self
            .status
            .iter()
            .map(|(k, v)| match v {
                StatusValue::Num(n) => (k.clone(), json!(n.round() as i64)),
                StatusValue::Text(s) => (k.clone(), json!(s)),
            })
            .collect();
        json!({
            "config": {
                "affection": { "min": 0, "max": 100, "initial": 50 },
                "status": { "fields": self.fields }
            },
            "state": {
                "affection": self.affection.round() as i64,
                "status": status_map
            }
        })
    }
}

pub fn card_mode_block(mode: &str) -> &'static str {
    match mode {
        "group" => "【群聊模式】只以你当前扮演的角色身份发言，保持各自视角独立，不替其他角色做决定。",
        "coupled" => "【耦合模式】严格遵守本轮注入的核心与次要设定，人物、世界观与机制保持一致。",
        "trpg" => "【跑团模式】尊重骰点与数值检定结果，行动与后果符合规则约束。",
        _ => "",
    }
}

pub fn normalize_foolproof_formula(expr: &str) -> String {
    let mut norm = expr
        .replace('＋', "+")
        .replace('－', "-")
        .replace('×', "*")
        .replace('÷', "/")
        .replace('（', "(")
        .replace('）', ")")
        .replace('，', ",");
    for (zh, ident) in &rp_contract().formula_labels {
        norm = norm.replace(zh.as_str(), ident.as_str());
    }
    // Convert `120%` -> `(120*0.01)` so card authors can write percentages naturally
    let mut out = String::with_capacity(norm.len() + 16);
    let chars: Vec<char> = norm.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() || chars[i] == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && chars[i] == '%' {
                let num_str: String = chars[start..i].iter().collect();
                out.push_str(&format!("({num_str}*0.01)"));
                i += 1;
                continue;
            }
            for &c in &chars[start..i] {
                out.push(c);
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

pub fn formula_presets() -> Value {
    rp_contract().formula_presets.clone()
}

pub fn eval_battle_formula(expr: &str, vars: &HashMap<String, f64>) -> Result<f64, MechError> {
    if expr.trim().is_empty() {
        return Err(MechError::Formula("公式不能为空，例如：攻击 × 1.5 - 敌方防御".into()));
    }
    let norm = normalize_foolproof_formula(expr);
    let tokens = tokenize(&norm)?;
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        vars,
    };
    let val = parser.parse_expr()?;
    if parser.pos != tokens.len() {
        return Err(MechError::Formula("公式存在多余符号".into()));
    }
    if !val.is_finite() {
        return Err(MechError::Formula("计算结果无效".into()));
    }
    Ok(val)
}

#[derive(Debug, Clone)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
    Comma,
}

fn tokenize(s: &str) -> Result<Vec<Tok>, MechError> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num: f64 = chars[start..i]
                .iter()
                .collect::<String>()
                .parse()
                .map_err(|_| MechError::Formula("非法数字".into()))?;
            out.push(Tok::Num(num));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Tok::Ident(chars[start..i].iter().collect()));
        } else if matches!(c, '+' | '-' | '*' | '/' | '%' | '^') {
            out.push(Tok::Op(c));
            i += 1;
        } else if c == '(' {
            out.push(Tok::LParen);
            i += 1;
        } else if c == ')' {
            out.push(Tok::RParen);
            i += 1;
        } else if c == ',' {
            out.push(Tok::Comma);
            i += 1;
        } else {
            return Err(MechError::Formula(format!("不支持的字符: {c}")));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
    vars: &'a HashMap<String, f64>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn parse_expr(&mut self) -> Result<f64, MechError> {
        let mut left = self.parse_term()?;
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek() {
            let op = *op;
            self.pos += 1;
            let right = self.parse_term()?;
            left = if op == '+' { left + right } else { left - right };
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<f64, MechError> {
        let mut left = self.parse_pow()?;
        while let Some(Tok::Op(op @ ('*' | '/' | '%'))) = self.peek() {
            let op = *op;
            self.pos += 1;
            let right = self.parse_pow()?;
            left = match op {
                '*' => left * right,
                '/' => {
                    if right.abs() < f64::EPSILON {
                        return Err(MechError::Formula("除数不能为 0".into()));
                    }
                    left / right
                }
                '%' => left % right,
                _ => unreachable!(),
            };
        }
        Ok(left)
    }

    fn parse_pow(&mut self) -> Result<f64, MechError> {
        let base = self.parse_unary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.pos += 1;
            let exp = self.parse_pow()?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> Result<f64, MechError> {
        if let Some(Tok::Op(op @ ('+' | '-'))) = self.peek() {
            let op = *op;
            self.pos += 1;
            let val = self.parse_unary()?;
            return Ok(if op == '-' { -val } else { val });
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<f64, MechError> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(Tok::LParen) => {
                self.pos += 1;
                let v = self.parse_expr()?;
                match self.peek() {
                    Some(Tok::RParen) => {
                        self.pos += 1;
                        Ok(v)
                    }
                    _ => Err(MechError::Formula("缺少右括号".into())),
                }
            }
            Some(Tok::Ident(name)) => {
                self.pos += 1;
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Some(Tok::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        return Err(MechError::Formula("函数调用缺少右括号".into()));
                    }
                    self.pos += 1;
                    eval_func(&name, &args)
                } else {
                    self.vars
                        .get(&name)
                        .copied()
                        .ok_or_else(|| MechError::Formula(format!("未知变量: {name}")))
                }
            }
            _ => Err(MechError::Formula("语法错误".into())),
        }
    }
}

fn eval_func(name: &str, args: &[f64]) -> Result<f64, MechError> {
    match (name, args) {
        ("max", _) if !args.is_empty() => Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        ("min", _) if !args.is_empty() => Ok(args.iter().copied().fold(f64::INFINITY, f64::min)),
        ("abs", [x]) => Ok(x.abs()),
        ("floor", [x]) => Ok(x.floor()),
        ("ceil", [x]) => Ok(x.ceil()),
        ("round", [x]) => Ok(x.round()),
        ("clamp", [x, lo, hi]) => Ok(x.clamp(*lo, *hi)),
        _ => Err(MechError::Formula(format!("不支持的函数或参数数量: {name}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_chinese_battle_formula() {
        let mut vars = HashMap::new();
        vars.insert("player_atk".into(), 30.0);
        vars.insert("def".into(), 12.0);
        let dmg = eval_battle_formula("max(1, 攻击 × 1.5 - 敌方防御)", &vars).unwrap();
        assert!((dmg - 33.0).abs() < 1e-6);
    }

    #[test]
    fn foolproof_tags_update_status_bar_and_strip_text() {
        let mut m = MechanismState::default();
        let cleaned = m.apply_foolproof_tags("她轻轻叹了口气。[好感+8]【紧张度+15】[状态:心情=安心]");
        assert_eq!(cleaned, "她轻轻叹了口气。");
        assert!((m.affection - 58.0).abs() < 1e-6);
        let snap = m.to_ui_snapshot();
        assert_eq!(snap["state"]["affection"], 58);
        assert_eq!(snap["state"]["status"]["紧张度"], 15);
        assert_eq!(snap["state"]["status"]["心情"], "安心");
    }

    #[test]
    fn foolproof_formula_supports_chinese_funcs_and_percent() {
        let mut vars = HashMap::new();
        vars.insert("player_atk".into(), 50.0);
        vars.insert("def".into(), 20.0);
        vars.insert("affection".into(), 60.0);
        let dmg = eval_battle_formula("取大（1， 攻击 × 120% ＋ 好感 × 50% － 敌方防御）", &vars).unwrap();
        assert!((dmg - 70.0).abs() < 1e-6);
    }
}

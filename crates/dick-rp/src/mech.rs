//! Safe recursive-descent battle formula evaluator, mechanism state machine, and card mode blocks.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MechError {
    #[error("formula error: {0}")]
    Formula(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MechanismState {
    #[serde(default)]
    pub affection: f64,
    #[serde(default)]
    pub status: HashMap<String, f64>,
    #[serde(default)]
    pub flags: HashMap<String, bool>,
}

impl MechanismState {
    pub fn apply_affection_delta(&mut self, delta: f64) {
        self.affection = (self.affection + delta).clamp(0.0, 100.0);
    }

    pub fn prompt_block(&self) -> String {
        let mut parts = vec![format!("好感度：{:.0}/100", self.affection)];
        if !self.status.is_empty() {
            let mut kvs: Vec<_> = self.status.iter().collect();
            kvs.sort_by_key(|(k, _)| *k);
            let s = kvs
                .into_iter()
                .map(|(k, v)| format!("{k}={v:.0}"))
                .collect::<Vec<_>>()
                .join("，");
            parts.push(format!("状态：{s}"));
        }
        format!("【当前机制状态】{}", parts.join(" | "))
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

const FORMULA_LABELS: &[(&str, &str)] = &[
    ("我方攻击", "player_atk"),
    ("玩家攻击", "player_atk"),
    ("我方防御", "player_def"),
    ("玩家防御", "player_def"),
    ("敌方攻击", "atk"),
    ("对方攻击", "atk"),
    ("敌方防御", "def"),
    ("对方防御", "def"),
    ("攻击力", "player_atk"),
    ("防御力", "player_def"),
    ("攻击", "player_atk"),
    ("防御", "player_def"),
    ("速度", "spd"),
    ("灵力", "mp"),
    ("法力", "mp"),
    ("生命", "hp"),
    ("血量", "hp"),
    ("速", "spd"),
    ("灵", "mp"),
    ("血", "hp"),
];

pub fn eval_battle_formula(expr: &str, vars: &HashMap<String, f64>) -> Result<f64, MechError> {
    if expr.trim().is_empty() {
        return Err(MechError::Formula("空公式".into()));
    }
    let mut norm = expr
        .replace('×', "*")
        .replace('÷', "/")
        .replace('（', "(")
        .replace('）', ")");
    for (zh, ident) in FORMULA_LABELS {
        norm = norm.replace(zh, ident);
    }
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
}

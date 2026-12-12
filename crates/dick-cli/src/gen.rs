//! Rust truth-to-artifact generators driven by `design/gen_contract.json`:
//!   1. `i18n`:        lang/strings.json        -> web/i18n.js, I18nStrings.kt, I18nStringsExtra.kt
//!   2. `icons`:       icons/icons.json         -> web/icons.js, IconNames.kt
//!   3. `tokens`:      design/tokens.json       -> web/theme.css, Tokens.kt
//!   4. `card_fields`: design/card_fields.json  -> web/card_fields.js, CardFields.kt

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Debug, Deserialize)]
pub struct GenContract {
    pub langs: Vec<String>,
    pub i18n: I18nSpec,
    pub icons: IconsSpec,
    pub tokens: TokensSpec,
    pub card_fields: CardFieldsSpec,
}

#[derive(Debug, Deserialize)]
pub struct I18nSpec {
    pub src: String,
    pub web_out: String,
    pub kt_main: String,
    pub kt_extra: String,
}

#[derive(Debug, Deserialize)]
pub struct IconsSpec {
    pub src: String,
    pub web_out: String,
    pub kt_out: String,
}

#[derive(Debug, Deserialize)]
pub struct TokensSpec {
    pub src: String,
    pub web_out: String,
    pub kt_out: String,
    pub roles: Vec<String>,
    pub sizes: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct CardFieldsSpec {
    pub src: String,
    pub strings_src: String,
    pub web_out: String,
    pub kt_out: String,
}

pub fn load_contract() -> Result<GenContract, String> {
    let raw = std::fs::read_to_string("design/gen_contract.json")
        .map_err(|e| format!("read design/gen_contract.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse gen_contract.json: {e}"))
}

pub fn run_all(check_only: bool) -> Result<Vec<String>, String> {
    let c = load_contract()?;
    let mut logs = Vec::new();
    run_i18n(&c, check_only, &mut logs)?;
    run_icons(&c, check_only, &mut logs)?;
    run_tokens(&c, check_only, &mut logs)?;
    run_card_fields(&c, check_only, &mut logs)?;
    Ok(logs)
}

fn read_json(path: &str) -> Result<Value, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse {path}: {e}"))
}

fn strip_marks(s: &str) -> String {
    s.replace("<seiki>", "")
        .chars()
        .filter(|c| !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{00ad}'))
        .collect::<String>()
        .replace("\r\n", "\n")
}

fn write_or_check(path: &str, content: &str, check_only: bool, logs: &mut Vec<String>) -> Result<(), String> {
    if let Ok(old) = std::fs::read_to_string(path) {
        if strip_marks(&old) == strip_marks(content) {
            logs.push(format!("[ok]   {path}"));
            return Ok(());
        }
    }
    if check_only {
        return Err(format!("[stale] {path} out of sync with source truth (run `dick-cli gen`)"));
    }
    if let Some(parent) = Path::new(path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, content).map_err(|e| format!("write {path}: {e}"))?;
    logs.push(format!("[gen]  {path} ({} bytes)", content.len()));
    Ok(())
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn kt_str(s: &str) -> String {
    js_str(s).replace('$', "\\$")
}

fn run_i18n(c: &GenContract, check_only: bool, logs: &mut Vec<String>) -> Result<(), String> {
    let doc = read_json(&c.i18n.src)?;
    let keys = doc
        .get("keys")
        .and_then(|v| v.as_object())
        .ok_or("strings.json missing 'keys'")?;

    let mut sorted_keys: Vec<&String> = keys.keys().collect();
    sorted_keys.sort();

    // 1. web/i18n.js
    let mut js = String::from("// 生成物：由 dick-cli gen 从 lang/strings.json 生成，别手改。\nwindow.DICK_I18N = {\n");
    for (li, lg) in c.langs.iter().enumerate() {
        let mut map = Map::new();
        for k in &sorted_keys {
            let val = keys[*k].get(lg).and_then(|v| v.as_str()).unwrap_or("");
            map.insert((*k).clone(), Value::String(val.to_string()));
        }
        let pretty = serde_json::to_string_pretty(&Value::Object(map)).unwrap();
        let indented = pretty.replace('\n', "\n  ");
        let comma = if li + 1 < c.langs.len() { "," } else { "" };
        js.push_str(&format!("  {}: {}{}\n", js_str(lg), indented, comma));
    }
    js.push_str("};\n");
    write_or_check(&c.i18n.web_out, &js, check_only, logs)?;

    // 2. I18nStrings.kt (ZH) + I18nStringsExtra.kt (EN/JA)
    let hdr = "// 生成物：由 dick-cli gen 从 lang/strings.json 生成，别手改。\npackage com.dick.app\n\n";
    let mut kt_main = format!("{hdr}internal object I18nStrings {{\n    val ZH: Map<String, String> = mapOf(\n");
    for k in &sorted_keys {
        let val = keys[*k].get("zh").and_then(|v| v.as_str()).unwrap_or("");
        kt_main.push_str(&format!("        {} to {},\n", kt_str(k), kt_str(val)));
    }
    kt_main.push_str("    )\n");
    for lg in c.langs.iter().skip(1) {
        let u = lg.to_uppercase();
        kt_main.push_str(&format!("    val {u}: Map<String, String> get() = I18nStringsExtra.{u}\n"));
    }
    kt_main.push_str("}\n");
    write_or_check(&c.i18n.kt_main, &kt_main, check_only, logs)?;

    let mut kt_extra = format!("{hdr}internal object I18nStringsExtra {{\n");
    for lg in c.langs.iter().skip(1) {
        let u = lg.to_uppercase();
        kt_extra.push_str(&format!("    val {u}: Map<String, String> = mapOf(\n"));
        for k in &sorted_keys {
            let val = keys[*k].get(lg).and_then(|v| v.as_str()).unwrap_or("");
            kt_extra.push_str(&format!("        {} to {},\n", kt_str(k), kt_str(val)));
        }
        kt_extra.push_str("    )\n");
    }
    kt_extra.push_str("}\n");
    write_or_check(&c.i18n.kt_extra, &kt_extra, check_only, logs)?;
    Ok(())
}

fn run_icons(c: &GenContract, check_only: bool, logs: &mut Vec<String>) -> Result<(), String> {
    let doc = read_json(&c.icons.src)?;
    let icons = doc.get("icons").and_then(|v| v.as_object()).ok_or("icons.json missing 'icons'")?;
    let named = doc.get("named").and_then(|v| v.as_object()).ok_or("icons.json missing 'named'")?;
    let scoped = doc.get("scoped").and_then(|v| v.as_object());

    let mut js = String::from("// 生成物：由 dick-cli gen 从 icons/icons.json 生成，别手改。\nwindow.DICK_ICONS = {\n");
    for (k, v) in icons {
        let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("");
        let png = v.get("png").and_then(|s| s.as_str()).unwrap_or("");
        js.push_str(&format!("  {}: {{ n: {}, p: {} }},\n", js_str(k), js_str(name), js_str(png)));
    }
    js.push_str("};\nwindow.DICK_ICON_NAMES = {\n");
    for (k, v) in named {
        let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("");
        let png = v.get("png").and_then(|s| s.as_str()).unwrap_or("");
        js.push_str(&format!("  {}: {{ n: {}, p: {} }},\n", js_str(k), js_str(name), js_str(png)));
    }
    js.push_str("};\nwindow.DICK_ICONS_SCOPED = {\n");
    if let Some(sc) = scoped {
        for (scope, pairs) in sc {
            if scope.starts_with('_') {
                continue;
            }
            if let Some(obj) = pairs.as_object() {
                js.push_str(&format!("  {}: {{\n", js_str(scope)));
                for (e, n) in obj {
                    js.push_str(&format!("    {}: {{ n: {}, p: \"\" }},\n", js_str(e), js_str(n.as_str().unwrap_or(""))));
                }
                js.push_str("  },\n");
            }
        }
    }
    js.push_str("};\n");
    write_or_check(&c.icons.web_out, &js, check_only, logs)?;

    let mut kt = String::from("// 生成物：由 dick-cli gen 从 icons/icons.json 生成，别手改。\npackage com.dick.app\n\nval ICON_NAME_BY_EMOJI: Map<String, String> = mapOf(\n");
    for (k, v) in icons {
        let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("");
        kt.push_str(&format!("    {} to {},\n", kt_str(k), kt_str(name)));
    }
    kt.push_str(")\n\nval ICON_NAME_BY_KEY: Map<String, String> = mapOf(\n");
    for (k, v) in named {
        let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("");
        kt.push_str(&format!("    {} to {},\n", kt_str(k), kt_str(name)));
    }
    kt.push_str(")\n");
    write_or_check(&c.icons.kt_out, &kt, check_only, logs)?;
    Ok(())
}

fn fmt_num(v: &Value) -> String {
    if let Some(i) = v.as_i64() {
        return i.to_string();
    }
    if let Some(f) = v.as_f64() {
        if (f - f.round()).abs() < 1e-9 {
            return (f.round() as i64).to_string();
        }
        return format!("{f}");
    }
    "0".into()
}

fn hex_to_kt_color(hex: &str) -> String {
    let h = hex.trim_start_matches('#').to_uppercase();
    if h.len() == 8 {
        format!("Color(0x{}{})", &h[6..8], &h[0..6])
    } else {
        format!("Color(0xFF{h})")
    }
}

fn camel_case(role: &str) -> String {
    role.split('_')
        .enumerate()
        .map(|(i, w)| {
            if i == 0 {
                w.to_string()
            } else {
                let mut chs = w.chars();
                match chs.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + chs.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect()
}

fn run_tokens(c: &GenContract, check_only: bool, logs: &mut Vec<String>) -> Result<(), String> {
    let doc = read_json(&c.tokens.src)?;
    let colors = doc.get("colors").and_then(|v| v.as_object()).ok_or("tokens.json missing 'colors'")?;
    let dark = colors.get("dark").and_then(|v| v.as_object()).ok_or("missing colors.dark")?;
    let light = colors.get("light").and_then(|v| v.as_object()).ok_or("missing colors.light")?;
    let mut oled = dark.clone();
    if let Some(ov) = doc.get("oled").and_then(|v| v.as_object()) {
        for (k, v) in ov {
            if !k.starts_with('_') {
                oled.insert(k.clone(), v.clone());
            }
        }
    }

    let emit_pal = |pal: &Map<String, Value>, indent: &str| -> String {
        let mut s = String::new();
        for role in &c.tokens.roles {
            let val = pal.get(role).and_then(|v| v.as_str()).unwrap_or("#000000");
            s.push_str(&format!("{indent}--{}:{val};\n", role.replace('_', "-")));
        }
        s
    };

    let mut css = String::from("/* 生成物：由 dick-cli gen 从 design/tokens.json 生成，别手改。 */\n:root{\n  color-scheme:dark;\n");
    css.push_str(&emit_pal(dark, "  "));
    for (grp, prefix, unit) in [("radius", "radius", "px"), ("space", "space", "px"), ("font_size", "font", "px"), ("line_height", "lh", ""), ("icon_size", "icon", "px")] {
        if let (Some(keys), Some(obj)) = (c.tokens.sizes.get(grp), doc.get(grp).and_then(|v| v.as_object())) {
            for k in keys {
                if let Some(v) = obj.get(k) {
                    css.push_str(&format!("  --{prefix}-{k}:{}{unit};\n", fmt_num(v)));
                }
            }
        }
    }
    css.push_str("}\n@media (prefers-color-scheme: light){\n  :root{\n    color-scheme:light;\n");
    css.push_str(&emit_pal(light, "    "));
    css.push_str("  }\n}\n");
    for (name, pal) in [("dark", dark), ("light", light), ("oled", &oled)] {
        let scheme = if name == "light" { "light" } else { "dark" };
        css.push_str(&format!("body.{name}{{\n  color-scheme:{scheme};\n{}}}\n", emit_pal(pal, "  ")));
    }
    if let Some(aliases) = doc.get("web_aliases").and_then(|v| v.as_object()) {
        css.push_str(":root, body, body.dark, body.light, body.oled{\n");
        let mut keys: Vec<&String> = aliases.keys().filter(|k| !k.starts_with('_')).collect();
        keys.sort();
        for k in keys {
            if let Some(target) = aliases[k].as_str() {
                css.push_str(&format!("  --{k}:var(--{});\n", target.replace('_', "-")));
            }
        }
        css.push_str("  --radius:var(--radius-md);\n}\n");
    }
    css.push_str(":focus-visible{ outline:2px solid var(--focus-ring); outline-offset:2px; }\n");
    write_or_check(&c.tokens.web_out, &css, check_only, logs)?;

    // Tokens.kt
    let mut kt = String::from("// 生成物：由 dick-cli gen 从 design/tokens.json 生成，别手改。\npackage com.dick.app\n\nimport androidx.compose.foundation.isSystemInDarkTheme\nimport androidx.compose.material3.MaterialTheme\nimport androidx.compose.material3.darkColorScheme\nimport androidx.compose.material3.lightColorScheme\nimport androidx.compose.material3.LocalContentColor\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.CompositionLocalProvider\nimport androidx.compose.runtime.staticCompositionLocalOf\nimport androidx.compose.ui.graphics.Color\nimport androidx.compose.ui.unit.Dp\nimport androidx.compose.ui.unit.TextUnit\nimport androidx.compose.ui.unit.dp\nimport androidx.compose.ui.unit.sp\n\ndata class DickPalette(\n");
    for (i, role) in c.tokens.roles.iter().enumerate() {
        let comma = if i + 1 < c.tokens.roles.len() { "," } else { "" };
        kt.push_str(&format!("    val {}: Color{comma}\n", camel_case(role)));
    }
    kt.push_str(")\n\ndata class DickAccent(val key: String, val name: String, val dark: Color, val light: Color)\nenum class DickThemeMode { System, Dark, Light, Oled }\nval LocalDickPalette = staticCompositionLocalOf { DickTokens.dark }\n\nobject DickTokens {\n");
    for (name, pal) in [("dark", dark), ("light", light), ("oled", &oled)] {
        kt.push_str(&format!("    val {name} = DickPalette(\n"));
        for role in &c.tokens.roles {
            let val = pal.get(role).and_then(|v| v.as_str()).unwrap_or("#000000");
            kt.push_str(&format!("        {} = {},\n", camel_case(role), hex_to_kt_color(val)));
        }
        kt.push_str("    )\n");
    }
    kt.push_str("    val accents: List<DickAccent> = listOf(\n");
    if let Some(accs) = doc.get("accents").and_then(|v| v.as_array()) {
        for acc in accs {
            let key = acc.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let name = acc.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let dk = acc.get("dark").and_then(|v| v.as_str()).unwrap_or("#000000");
            let lt = acc.get("light").and_then(|v| v.as_str()).unwrap_or("#000000");
            kt.push_str(&format!("        DickAccent({}, {}, {}, {}),\n", kt_str(key), kt_str(name), hex_to_kt_color(dk), hex_to_kt_color(lt)));
        }
    }
    kt.push_str("    )\n");
    for (grp, kt_pfx, kt_ty, unit) in [("radius", "radius", "Dp", "dp"), ("icon_size", "icon", "Dp", "dp"), ("space", "space", "Dp", "dp"), ("font_size", "font", "TextUnit", "sp"), ("line_height", "lh", "Float", "f")] {
        if let (Some(keys), Some(obj)) = (c.tokens.sizes.get(grp), doc.get(grp).and_then(|v| v.as_object())) {
            for k in keys {
                if let Some(v) = obj.get(k) {
                    let cap = if grp == "space" { k.clone() } else { camel_case(&format!("_{k}")) };
                    let dot = if kt_ty == "Float" { "" } else { "." };
                    kt.push_str(&format!("    val {kt_pfx}{cap}: {kt_ty} = {}{dot}{unit}\n", fmt_num(v)));
                }
            }
        }
    }
    kt.push_str("}\n\nfun dickPalette(mode: DickThemeMode, systemDark: Boolean): DickPalette = when (mode) {\n    DickThemeMode.Dark -> DickTokens.dark\n    DickThemeMode.Light -> DickTokens.light\n    DickThemeMode.Oled -> DickTokens.oled\n    DickThemeMode.System -> if (systemDark) DickTokens.dark else DickTokens.light\n}\n\nfun dickIsLight(mode: DickThemeMode, systemDark: Boolean): Boolean = when (mode) {\n    DickThemeMode.Light -> true\n    DickThemeMode.Dark, DickThemeMode.Oled -> false\n    DickThemeMode.System -> !systemDark\n}\n\nfun accentFor(idx: Int, light: Boolean): Color {\n    val a = DickTokens.accents[idx.coerceIn(0, DickTokens.accents.size - 1)]\n    return if (light) a.light else a.dark\n}\n\n@Composable\nfun DickTheme(mode: DickThemeMode = DickThemeMode.System, accentIdx: Int = 0, content: @Composable () -> Unit) {\n    val systemDark = isSystemInDarkTheme()\n    val pal = dickPalette(mode, systemDark)\n    val light = dickIsLight(mode, systemDark)\n    val acc = accentFor(accentIdx, light)\n    val scheme = if (light) lightColorScheme(primary = acc, onPrimary = Color.White, background = pal.bg, onBackground = pal.text, surface = pal.surface, onSurface = pal.text, surfaceVariant = pal.surface2, onSurfaceVariant = pal.textMuted, error = pal.danger, outline = pal.border) else darkColorScheme(primary = acc, onPrimary = Color.White, background = pal.bg, onBackground = pal.text, surface = pal.surface, onSurface = pal.text, surfaceVariant = pal.surface2, onSurfaceVariant = pal.textMuted, error = pal.danger, outline = pal.border)\n    CompositionLocalProvider(LocalDickPalette provides pal, LocalContentColor provides pal.text) {\n        MaterialTheme(colorScheme = scheme, content = content)\n    }\n}\n");
    write_or_check(&c.tokens.kt_out, &kt, check_only, logs)?;
    Ok(())
}

fn run_card_fields(c: &GenContract, check_only: bool, logs: &mut Vec<String>) -> Result<(), String> {
    let data = read_json(&c.card_fields.src)?;
    let strings_doc = read_json(&c.card_fields.strings_src)?;
    let strings = strings_doc.get("keys").and_then(|v| v.as_object()).ok_or("strings.json missing 'keys'")?;
    let zh_of = |lk: &str| -> String {
        strings.get(lk).and_then(|r| r.get("zh")).and_then(|v| v.as_str()).unwrap_or("").to_string()
    };

    let ver = data["version"].as_i64().unwrap_or(1);
    let collapse = data["collapse_lines"].as_i64().unwrap_or(6);
    let kv_chars = data["kv_value_chars"].as_i64().unwrap_or(80);
    let max_chars = data["max_text_chars"].as_i64().unwrap_or(4000);
    let title_keys: Vec<&str> = data["title_keys"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    let sections = data["sections"].as_array().ok_or("card_fields.json missing sections")?;
    let other = &data["other"];
    let field_labels = data["field_labels"].as_object().ok_or("missing field_labels")?;
    let hidden_keys: Vec<&str> = data["hidden_keys"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    let hidden_pfx: Vec<&str> = data["hidden_prefixes"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();

    let mut js = format!("// 生成物：由 dick-cli gen 从 design/card_fields.json 生成，别手改。\nwindow.DICK_CARD_FIELDS = {{\n  version: {ver},\n  collapseLines: {collapse},\n  kvValueChars: {kv_chars},\n  maxTextChars: {max_chars},\n  titleKeys: [{}],\n  sections: [\n",
        title_keys.iter().map(|k| js_str(k)).collect::<Vec<_>>().join(", "));
    for sec in sections {
        let id = sec["id"].as_str().unwrap_or("");
        let mode = sec["mode"].as_str().unwrap_or("");
        let lk = sec["label_key"].as_str().unwrap_or("");
        let ks: Vec<String> = sec["keys"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(js_str).collect()).unwrap_or_default();
        js.push_str(&format!("    {{ id: {}, mode: {}, labelKey: {}, keys: [{}] }},\n", js_str(id), js_str(mode), js_str(lk), ks.join(", ")));
    }
    js.push_str(&format!("  ],\n  other: {{ id: {}, mode: {}, labelKey: {} }},\n  fieldLabels: {{\n",
        js_str(other["id"].as_str().unwrap_or("")), js_str(other["mode"].as_str().unwrap_or("")), js_str(other["label_key"].as_str().unwrap_or(""))));
    for (k, v) in field_labels {
        js.push_str(&format!("    {}: {},\n", js_str(k), js_str(v.as_str().unwrap_or(""))));
    }
    js.push_str(&format!("  }},\n  hiddenKeys: [{}],\n  hiddenPrefixes: [{}]\n}};\n\nwindow.DICK_CARD_LABEL = function (id) {{\n  switch (id) {{\n",
        hidden_keys.iter().map(|k| js_str(k)).collect::<Vec<_>>().join(", "),
        hidden_pfx.iter().map(|k| js_str(k)).collect::<Vec<_>>().join(", ")));
    for sec in sections.iter().chain(std::iter::once(other)) {
        let id = sec["id"].as_str().unwrap_or("");
        let lk = sec["label_key"].as_str().unwrap_or("");
        js.push_str(&format!("    case {}: return T.{lk} || '';\n", js_str(id)));
    }
    js.push_str("    default: return '';\n  }\n};\n\nwindow.DICK_CARD_FIELD_LABEL = function (key) {\n");
    let mut by_label: HashMap<&str, Vec<&str>> = HashMap::new();
    for (k, v) in field_labels {
        if let Some(lk) = v.as_str() {
            by_label.entry(lk).or_default().push(k.as_str());
        }
    }
    let mut lks: Vec<&&str> = by_label.keys().collect();
    lks.sort();
    for lk in lks {
        let ks: Vec<String> = by_label[lk].iter().map(|k| js_str(k)).collect();
        js.push_str(&format!("  if ([{}].indexOf(key) >= 0) return T.{lk} || '';\n", ks.join(", ")));
    }
    js.push_str("  return '';\n};\n");
    write_or_check(&c.card_fields.web_out, &js, check_only, logs)?;

    let mut kt = format!("// 生成物：由 dick-cli gen 从 design/card_fields.json 生成，别手改。\npackage com.dick.app\n\ndata class CardSection(val id: String, val mode: String, val keys: List<String>)\n\nobject CardFields {{\n    const val VERSION = {ver}\n    const val COLLAPSE_LINES = {collapse}\n    const val KV_VALUE_CHARS = {kv_chars}\n    const val MAX_TEXT_CHARS = {max_chars}\n    val TITLE_KEYS: List<String> = listOf({})\n    val SECTIONS: List<CardSection> = listOf(\n",
        title_keys.iter().map(|k| kt_str(k)).collect::<Vec<_>>().join(", "));
    for sec in sections {
        let id = sec["id"].as_str().unwrap_or("");
        let mode = sec["mode"].as_str().unwrap_or("");
        let ks: Vec<String> = sec["keys"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(kt_str).collect()).unwrap_or_default();
        kt.push_str(&format!("        CardSection({}, {}, listOf({})),\n", kt_str(id), kt_str(mode), ks.join(", ")));
    }
    kt.push_str(&format!("    )\n    val OTHER: CardSection = CardSection({}, {}, emptyList())\n    val FIELD_LABEL_KEYS: Map<String, String> = mapOf(\n",
        kt_str(other["id"].as_str().unwrap_or("")), kt_str(other["mode"].as_str().unwrap_or(""))));
    for (k, v) in field_labels {
        kt.push_str(&format!("        {} to {},\n", kt_str(k), kt_str(v.as_str().unwrap_or(""))));
    }
    kt.push_str(&format!("    )\n    val HIDDEN_KEYS: Set<String> = setOf({})\n    val HIDDEN_PREFIXES: List<String> = listOf({})\n    fun sectionLabel(id: String): String = when (id) {{\n",
        hidden_keys.iter().map(|k| kt_str(k)).collect::<Vec<_>>().join(", "),
        hidden_pfx.iter().map(|k| kt_str(k)).collect::<Vec<_>>().join(", ")));
    for sec in sections.iter().chain(std::iter::once(other)) {
        let id = sec["id"].as_str().unwrap_or("");
        let lk = sec["label_key"].as_str().unwrap_or("");
        kt.push_str(&format!("        {} -> I18n.t({}, {})\n", kt_str(id), kt_str(lk), kt_str(&zh_of(lk))));
    }
    kt.push_str("        else -> \"\"\n    }\n    fun fieldLabel(key: String): String = when (key) {\n");
    for (k, v) in field_labels {
        let lk = v.as_str().unwrap_or("");
        kt.push_str(&format!("        {} -> I18n.t({}, {})\n", kt_str(k), kt_str(lk), kt_str(&zh_of(lk))));
    }
    kt.push_str("        else -> \"\"\n    }\n}\n");
    write_or_check(&c.card_fields.kt_out, &kt, check_only, logs)?;
    Ok(())
}

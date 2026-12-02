//! Reads TypeScript game scripts (the engine side stays TypeScript) and turns their declared
//! classes into editor schemas, the way the original's `@ccclass` / `@property` decorators work:
//!
//! ```ts
//! @ccclass('Player') @requireComponent(UITransform)
//! export class Player extends Component {
//!     @property({ type: CCInteger, min: 0, max: 10, tooltip: 'Lives left' }) lives = 3;
//!     @property(Node) target: Node | null = null;
//!     @property speed = 1.5;
//! }
//! @ccclass('EnemyConfig') export class EnemyConfig extends ScriptableObject { ... }
//! ```
//! Classes extending `ScriptableObject` become data-asset types; others become components.
//! A light hand-written reader: it understands declarations, not the program's behaviour.

use std::collections::BTreeMap;

use serde_json::Value as Json;

use crate::application::ports::{ScriptEditorDecl, ScriptEditorKind, ScriptSchemaParser};
use crate::domain::schema::EnumItem;
use crate::domain::{ComponentSchema, PropertySchema, ValueKind};

pub struct TsSchemaParser;

impl ScriptSchemaParser for TsSchemaParser {
    fn parse(&self, source: &str, url: &str) -> Vec<ComponentSchema> {
        parse_ts(source, url)
    }

    fn interfaces(&self, source: &str) -> Vec<String> {
        parse_interfaces(source)
    }

    fn editors(&self, source: &str, url: &str) -> Vec<ScriptEditorDecl> {
        parse_editors(source, url)
    }
}

/// Names of `interface X` declarations.
pub fn parse_interfaces(source: &str) -> Vec<String> {
    let src = strip_comments(source);
    let mut out = Vec::new();
    for (i, _) in src.match_indices("interface ") {
        if i > 0 && (src.as_bytes()[i - 1].is_ascii_alphanumeric() || src.as_bytes()[i - 1] == b'_') {
            continue;
        }
        let name: String = src[i + 10..].trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !name.is_empty() {
            out.push(name);
        }
    }
    out
}

pub fn parse_ts(source: &str, url: &str) -> Vec<ComponentSchema> {
    let src = strip_comments(source);
    let enums = parse_enums(&src);
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = src[pos..].find("@ccclass") {
        let at = pos + i;
        pos = at + 8;
        let Some((name, after)) = string_arg(&src, pos) else { continue };
        // Decorators between @ccclass and `class`.
        let Some(class_at) = src[after..].find("class ").map(|c| after + c) else { break };
        let decorators = &src[after..class_at];
        let header_end = match src[class_at..].find('{') {
            Some(b) => class_at + b,
            None => break,
        };
        let header = &src[class_at..header_end];
        let base = header.split("extends").nth(1).map(|b| b.trim().split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_owned()).unwrap_or_default();
        let Some(body_end) = matching(&src, header_end, '{', '}') else { break };
        let body = &src[header_end + 1..body_end];
        pos = body_end;

        let implements: Vec<String> = header
            .split("implements")
            .nth(1)
            .map(|l| l.split(',').map(|x| x.trim().split('<').next().unwrap_or("").trim().to_owned()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        let scriptable = base == "ScriptableObject";
        // Unity-style [Serializable]: classes implementing ISerializable are nested data types.
        let serializable = !scriptable && implements.iter().any(|i| i == "ISerializable");
        let requires = decorator_args(decorators, "@requireComponent").into_iter().map(|t| cc_name(&t)).collect();
        let props = parse_properties(body, &enums);
        let class_ident: String = header.trim_start_matches("class").trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        out.push(ComponentSchema {
            id: name.clone(),
            display_name: None,
            category: if scriptable { "ScriptableObject".into() } else if serializable { "hidden".into() } else { "Scripts".into() },
            help: None,
            requires,
            disallow_multiple: decorators.contains("@disallowMultiple"),
            properties: props,
            source: format!("script:{url}"),
            scriptable,
            serializable,
            implements,
            script_class: Some(class_ident).filter(|c| !c.is_empty() && *c != name),
        });
    }
    out
}

fn cc_name(t: &str) -> String {
    let t = t.trim();
    if t.contains('.') { t.to_owned() } else { format!("cc.{t}") }
}

/// Remove `//` and `/* */` comments, keeping strings intact.
fn strip_comments(s: &str) -> String {
    String::from_utf8_lossy(&strip_bytes(s.as_bytes())).into_owned()
}

fn strip_bytes(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < b.len() {
        let c = b[i];
        if let Some(q) = quote {
            out.push(c);
            if c == b'\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == b'\'' || c == b'"' || c == b'`' {
            quote = Some(c);
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Index of the bracket closing the one at `open_at`.
fn matching(s: &str, open_at: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut prev = '\0';
    for (i, c) in s[open_at..].char_indices() {
        if let Some(q) = quote {
            if c == q && prev != '\\' {
                quote = None;
            }
            prev = c;
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            c if c == open => depth += 1,
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(open_at + i);
                }
            }
            _ => {}
        }
        prev = c;
    }
    None
}

/// `('Name')` starting at or after `from` -> (Name, index after the closing paren).
fn string_arg(s: &str, from: usize) -> Option<(String, usize)> {
    let open = from + s[from..].find('(')?;
    if !s[from..open].trim().is_empty() {
        return None;
    }
    let close = matching(s, open, '(', ')')?;
    let inner = s[open + 1..close].trim();
    let q = inner.chars().next()?;
    if !matches!(q, '\'' | '"' | '`') {
        return None;
    }
    Some((inner.trim_matches(q).to_owned(), close + 1))
}

/// Arguments of every `@name(...)` in `text`.
fn decorator_args(text: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = text[pos..].find(name) {
        let at = pos + i + name.len();
        pos = at;
        if let Some(open) = text[at..].find('(').map(|o| at + o)
            && text[at..open].trim().is_empty()
            && let Some(close) = matching(text, open, '(', ')')
        {
            out.extend(split_top(&text[open + 1..close], ',').into_iter().map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()));
            pos = close;
        }
    }
    out
}

/// Split on `sep` outside brackets and strings.
fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut cur = String::new();
    for c in s.chars() {
        if let Some(q) = quote {
            cur.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => {
                quote = Some(c);
                cur.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(c);
            }
            c if c == sep && depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn parse_enums(src: &str) -> BTreeMap<String, Vec<EnumItem>> {
    let mut out = BTreeMap::new();
    let mut pos = 0;
    while let Some(i) = src[pos..].find("enum ") {
        let at = pos + i;
        pos = at + 5;
        if at > 0 && src.as_bytes()[at - 1].is_ascii_alphanumeric() {
            continue;
        }
        let Some(open) = src[at..].find('{').map(|o| at + o) else { break };
        let name = src[at + 5..open].trim().to_owned();
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let Some(close) = matching(src, open, '{', '}') else { break };
        let mut next = 0i64;
        let mut items = Vec::new();
        for part in split_top(&src[open + 1..close], ',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (n, v) = match part.split_once('=') {
                Some((n, v)) => (n.trim(), v.trim().parse::<i64>().unwrap_or(next)),
                None => (part, next),
            };
            items.push(EnumItem { name: n.trim_matches(['\'', '"']).to_owned(), value: v });
            next = v + 1;
        }
        out.insert(name, items);
        pos = close;
    }
    out
}

#[derive(Default)]
struct Opts {
    ty: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    slide: bool,
    tooltip: Option<String>,
    display_name: Option<String>,
    multiline: bool,
    readonly: bool,
    group: Option<String>,
    unit: Option<String>,
    integer: bool,
    header: Option<String>,
    space: Option<f32>,
    hidden: bool,
}

/// One field decorator (Cocos and Unity-style inspector attributes).
fn apply_decorator(deco: &str, arg: &str, o: &mut Opts) {
    match deco {
        "type" => o.ty = Some(arg.trim().to_owned()),
        "range" => read_range(arg, o),
        "tooltip" => o.tooltip = Some(unquote(arg)),
        "displayName" => o.display_name = Some(unquote(arg)),
        "slide" => o.slide = true,
        "integer" => o.integer = true,
        "float" => o.integer = false,
        "multiline" | "textArea" => o.multiline = true,
        "readonly" | "readOnly" => o.readonly = true,
        "header" => o.header = Some(unquote(arg)),
        "space" => o.space = Some(arg.trim().parse().unwrap_or(8.0)),
        "hideInInspector" => o.hidden = true,
        _ => {}
    }
}

/// Decorators written before `@property` (`@header('Stats') @property hp = 1;`).
fn scan_leading_decorators(text: &str, o: &mut Opts) {
    let mut i = 0;
    while let Some(rel) = text[i..].find('@') {
        let at = i + rel + 1;
        let name: String = text[at..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let mut end = at + name.len();
        let mut arg = String::new();
        if text[end..].trim_start().starts_with('(') {
            let open = end + text[end..].find('(').expect("checked");
            if let Some(close) = matching(text, open, '(', ')') {
                arg = text[open + 1..close].to_owned();
                end = close + 1;
            }
        }
        apply_decorator(&name, &arg, o);
        i = end.max(at);
    }
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches(['\'', '"', '`']).to_owned()
}

fn read_options(arg: &str, o: &mut Opts) {
    let arg = arg.trim();
    if let Some(inner) = arg.strip_prefix('{').and_then(|a| a.strip_suffix('}')) {
        for kv in split_top(inner, ',') {
            let Some((k, v)) = kv.split_once(':') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "type" => o.ty = Some(v.to_owned()),
                "min" => o.min = v.parse().ok(),
                "max" => o.max = v.parse().ok(),
                "step" => o.step = v.parse().ok(),
                "slide" => o.slide = v == "true",
                "range" => read_range(v, o),
                "tooltip" => o.tooltip = Some(unquote(v)),
                "displayName" => o.display_name = Some(unquote(v)),
                "multiline" => o.multiline = v == "true",
                "readonly" => o.readonly = v == "true",
                "unit" => o.unit = Some(unquote(v)),
                "group" => o.group = Some(unquote(v.trim_start_matches('{').split(':').next_back().unwrap_or(v).trim_end_matches('}'))),
                _ => {}
            }
        }
    } else if !arg.is_empty() {
        o.ty = Some(arg.to_owned());
    }
}

fn read_range(v: &str, o: &mut Opts) {
    let nums: Vec<f64> = v.trim_matches(['[', ']']).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    o.min = nums.first().copied();
    o.max = nums.get(1).copied();
    o.step = nums.get(2).copied().or(o.step);
}

fn parse_properties(body: &str, enums: &BTreeMap<String, Vec<EnumItem>>) -> Vec<PropertySchema> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = body[pos..].find("@property") {
        let start = pos + i;
        let mut at = start + "@property".len();
        let mut o = Opts::default();
        // Attributes before @property, back to the end of the previous member.
        let prev = body[pos..start].rfind([';', '{', '}']).map(|p| pos + p + 1).unwrap_or(pos);
        scan_leading_decorators(&body[prev..start], &mut o);
        // `@property(...)` arguments.
        let rest = &body[at..];
        if rest.trim_start().starts_with('(') {
            let open = at + rest.find('(').expect("checked");
            let Some(close) = matching(body, open, '(', ')') else { break };
            read_options(&body[open + 1..close], &mut o);
            at = close + 1;
        }
        // More decorators before the field (@type, @range, @tooltip, @slide, @integer...).
        loop {
            let t = body[at..].trim_start();
            let skipped = body[at..].len() - t.len();
            if !t.starts_with('@') || t.starts_with("@property") {
                at += skipped;
                break;
            }
            let name_len = t[1..].find(|c: char| !c.is_alphanumeric() && c != '_').map(|n| n + 1).unwrap_or(t.len());
            let deco = &t[1..name_len];
            let mut end = at + skipped + name_len;
            let mut arg = String::new();
            if body[end..].trim_start().starts_with('(') {
                let open = end + body[end..].find('(').expect("checked");
                if let Some(close) = matching(body, open, '(', ')') {
                    arg = body[open + 1..close].to_owned();
                    end = close + 1;
                }
            }
            apply_decorator(deco, &arg, &mut o);
            at = end;
        }
        // The field: `[modifiers] name[?!]: Type = init;`
        let end = body[at..].find([';', '\n']).map(|e| at + e).unwrap_or(body.len());
        let mut decl = body[at..end].trim().to_owned();
        // A field may continue on the next line when the initializer is bracketed.
        if decl.ends_with('=') || decl.matches('(').count() > decl.matches(')').count() || decl.matches('[').count() > decl.matches(']').count() {
            let end2 = body[end..].find(';').map(|e| end + e).unwrap_or(body.len());
            decl = body[at..end2].replace('\n', " ").trim().to_owned();
        }
        pos = end.max(at);
        let words: Vec<&str> = decl.split_whitespace().collect();
        let mut d = decl.as_str();
        for w in &words {
            if ["public", "private", "protected", "readonly", "static", "declare", "override"].contains(w) {
                d = d.trim_start().strip_prefix(w).unwrap_or(d);
            } else {
                break;
            }
        }
        let d = d.trim();
        if d.starts_with("get ") || d.starts_with("set ") {
            continue;
        }
        let (lhs, init) = match split_top(d, '=').as_slice() {
            [l] => (l.clone(), None),
            [l, r, ..] => (l.clone(), Some(r.trim().to_owned())),
            [] => continue,
        };
        let (name, annot) = match lhs.split_once(':') {
            Some((n, t)) => (n.trim().trim_end_matches(['?', '!']).to_owned(), Some(t.trim().to_owned())),
            None => (lhs.trim().trim_end_matches(['?', '!']).to_owned(), None),
        };
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
            continue;
        }
        out.push(make_prop(name, o, annot, init, enums));
    }
    out
}

fn make_prop(name: String, o: Opts, annot: Option<String>, init: Option<String>, enums: &BTreeMap<String, Vec<EnumItem>>) -> PropertySchema {
    let ty = o.ty.clone().or(annot.clone()).unwrap_or_default();
    let (mut kind, mut element, mut asset, enum_name) = classify(&ty, enums);
    // No declared type: infer from the initial value.
    if ty.is_empty()
        && let Some(i) = &init
    {
        let i = i.trim();
        kind = if i == "true" || i == "false" {
            ValueKind::Bool
        } else if i.parse::<f64>().is_ok() {
            ValueKind::Float
        } else if i.starts_with(['\'', '"', '`']) {
            ValueKind::String
        } else if i.starts_with("new Vec2") || i.starts_with("v2(") {
            ValueKind::Vec2
        } else if i.starts_with("new Vec3") || i.starts_with("v3(") {
            ValueKind::Vec3
        } else if i.starts_with("new Color") || i.starts_with("Color.") || i.starts_with("color(") {
            ValueKind::Color
        } else {
            ValueKind::Float
        };
    }
    if o.integer && kind == ValueKind::Float {
        kind = ValueKind::Int;
    }
    if kind == ValueKind::Array && element.is_none() {
        element = Some(ValueKind::Float);
    }
    let enum_list = enum_name.and_then(|e| enums.get(&e).cloned()).unwrap_or_default();
    let default = init.as_deref().and_then(|i| default_json(i, kind, &enum_list));
    if kind != ValueKind::Asset {
        asset = None;
    }
    PropertySchema {
        name,
        kind,
        default,
        display_name: o.display_name,
        tooltip: o.tooltip,
        min: o.min,
        max: o.max,
        step: o.step.or(if kind == ValueKind::Int { Some(1.0) } else { None }),
        slide: o.slide,
        unit: o.unit,
        multiline: o.multiline,
        enum_list,
        asset_type: asset,
        element_kind: element,
        readonly: o.readonly,
        visible_if: None,
        group: o.group,
        display_order: 0,
        ui: None,
        object_type: None,
        header: o.header,
        space: o.space,
        hidden: o.hidden,
        component_type: None,
    }
}

// ---- editor scripts ---------------------------------------------------------------------------

/// `@customEditor(X)`, `@customPropertyDrawer(X)`, `@editorWindow('T')` classes with a static
/// `layout`, and `@menuItem('Menu/Label')` static fields holding editor actions.
pub fn parse_editors(source: &str, url: &str) -> Vec<ScriptEditorDecl> {
    let src = strip_comments(source);
    let mut out = Vec::new();
    for (deco, kind) in [("@customEditor", ScriptEditorKind::ComponentEditor), ("@customPropertyDrawer", ScriptEditorKind::PropertyDrawer), ("@editorWindow", ScriptEditorKind::Window)] {
        let mut pos = 0;
        while let Some(i) = src[pos..].find(deco) {
            let at = pos + i + deco.len();
            pos = at;
            let Some(open) = src[at..].find('(').map(|o| at + o).filter(|o| src[at..*o].trim().is_empty()) else { continue };
            let Some(close) = matching(&src, open, '(', ')') else { continue };
            let target = unquote(&src[open + 1..close]);
            let Some(class_at) = src[close..].find("class ").map(|c| close + c) else { continue };
            let Some(body_open) = src[class_at..].find('{').map(|b| class_at + b) else { continue };
            let Some(body_close) = matching(&src, body_open, '{', '}') else { continue };
            let class_name: String = src[class_at + 6..].trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let body = &src[body_open + 1..body_close];
            let data = static_literal(body, "layout").unwrap_or(Json::Null);
            out.push(ScriptEditorDecl { kind, target, class_name, data, source: url.to_owned() });
        }
    }
    // Menu items anywhere: `@menuItem('Tools/Do It') static doIt: EditorAction[] = [...]`.
    let mut pos = 0;
    while let Some(i) = src[pos..].find("@menuItem") {
        let at = pos + i + "@menuItem".len();
        pos = at;
        let Some((path, after)) = string_arg(&src, at) else { continue };
        let rest = &src[after..];
        let Some(eq) = rest.find('=') else { continue };
        let decl = &rest[..eq];
        let field: String = decl.split_whitespace().filter(|w| *w != "static" && *w != "readonly" && *w != "public").next().unwrap_or("").split(':').next().unwrap_or("").to_owned();
        let lit_start = after + eq + 1;
        let data = literal_at(&src, lit_start).unwrap_or(Json::Null);
        out.push(ScriptEditorDecl { kind: ScriptEditorKind::Menu, target: path, class_name: field, data, source: url.to_owned() });
    }
    out
}

/// The JSON of `static <name> ... = <literal>` inside a class body.
fn static_literal(body: &str, name: &str) -> Option<Json> {
    let mut pos = 0;
    while let Some(i) = body[pos..].find("static") {
        let at = pos + i + 6;
        pos = at;
        let rest = body[at..].trim_start();
        if !rest.starts_with(name) || rest[name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let eq = at + body[at..].find('=')?;
        return literal_at(body, eq + 1);
    }
    None
}

/// Parse the object/array literal starting after `from` (skipping spaces) as JSON.
fn literal_at(src: &str, from: usize) -> Option<Json> {
    let start = from + src[from..].find(|c: char| !c.is_whitespace())?;
    let (open, close) = match src[start..].chars().next()? {
        '{' => ('{', '}'),
        '[' => ('[', ']'),
        _ => return None,
    };
    let end = matching(src, start, open, close)?;
    js_literal_to_json(&src[start..=end])
}

/// A JavaScript object/array literal (unquoted keys, single quotes, trailing commas) -> JSON.
pub fn js_literal_to_json(lit: &str) -> Option<Json> {
    let chars: Vec<char> = lit.chars().collect();
    let mut out = String::with_capacity(lit.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\'' | '"' | '`' => {
                let q = c;
                let mut s = String::new();
                i += 1;
                while i < chars.len() && chars[i] != q {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        s.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    s.push(chars[i]);
                    i += 1;
                }
                out.push_str(&serde_json::to_string(&s).ok()?);
            }
            c if c.is_alphabetic() || c == '_' || c == '$' => {
                let mut w = String::new();
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$' || chars[i] == '.') {
                    w.push(chars[i]);
                    i += 1;
                }
                let next = chars[i..].iter().find(|c| !c.is_whitespace());
                if next == Some(&':') {
                    out.push_str(&serde_json::to_string(&w).ok()?);
                } else if matches!(w.as_str(), "true" | "false" | "null") {
                    out.push_str(&w);
                } else {
                    // Other identifiers (enum members, constants) become strings.
                    out.push_str(&serde_json::to_string(&w).ok()?);
                }
                continue;
            }
            ',' => {
                let next = chars[i + 1..].iter().find(|c| !c.is_whitespace());
                if !matches!(next, Some('}') | Some(']')) {
                    out.push(',');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    serde_json::from_str(&out).ok()
}

#[cfg(test)]
mod editor_tests {
    use super::*;

    #[test]
    fn reads_editor_scripts_and_attributes() {
        let src = r#"
import { _decorator, Component, Editor, customEditor, menuItem, EditorAction } from 'cc';
const { ccclass, property } = _decorator;
@ccclass('PlayerComp')
export class Player extends Component {
    @header('Stats') @property lives = 3;
    @property @space(12) @hideInInspector cache = 0;
    @property @textArea notes = '';
}
@customEditor(Player)
export class PlayerEditor extends Editor {
    static layout: InspectorLayout = {
        header: [{ type: 'label', text: 'Hi {prop.lives}', strong: true, }],
        sections: [{ title: 'Main', properties: ['lives'] }],
    };
    @menuItem('Tools/Player/Reset')
    static reset: EditorAction[] = [{ action: 'log', text: "done" }];
}
"#;
        let s = parse_ts(src, "db://assets/p.ts");
        assert_eq!(s[0].script_class.as_deref(), Some("Player"));
        let lives = s[0].property("lives").unwrap();
        assert_eq!(lives.header.as_deref(), Some("Stats"));
        let cache = s[0].property("cache").unwrap();
        assert!(cache.hidden && cache.space == Some(12.0));
        assert!(s[0].property("notes").unwrap().multiline);
        let e = parse_editors(src, "db://assets/editor/p.ts");
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].kind, e[0].target.as_str()), (ScriptEditorKind::ComponentEditor, "Player"));
        assert_eq!(e[0].data["header"][0]["text"], Json::from("Hi {prop.lives}"));
        assert_eq!((e[1].kind, e[1].target.as_str()), (ScriptEditorKind::Menu, "Tools/Player/Reset"));
        assert_eq!(e[1].data[0]["action"], Json::from("log"));
    }
}

/// TS / Cocos type -> (kind, element kind for arrays, asset type, enum name).
fn classify(ty: &str, enums: &BTreeMap<String, Vec<EnumItem>>) -> (ValueKind, Option<ValueKind>, Option<String>, Option<String>) {
    let t = ty.trim().trim_end_matches("| null").trim_end_matches("| undefined").trim();
    let t = t.trim_end_matches("| null").trim();
    if let Some(inner) = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')).or_else(|| t.strip_suffix("[]")) {
        let (k, _, a, e) = classify(inner, enums);
        return (ValueKind::Array, Some(k), a, e);
    }
    if let Some(e) = t.strip_prefix("Enum(").and_then(|x| x.strip_suffix(')')) {
        return (ValueKind::Enum, None, None, Some(e.trim().to_owned()));
    }
    if enums.contains_key(t) {
        return (ValueKind::Enum, None, None, Some(t.to_owned()));
    }
    let asset = |a: &str| (ValueKind::Asset, None, Some(a.to_owned()), None);
    match t {
        "" => (ValueKind::Float, None, None, None),
        "number" | "CCFloat" | "Float" => (ValueKind::Float, None, None, None),
        "CCInteger" | "Integer" => (ValueKind::Int, None, None, None),
        "boolean" | "CCBoolean" | "Boolean" => (ValueKind::Bool, None, None, None),
        "string" | "CCString" | "String" => (ValueKind::String, None, None, None),
        "Vec2" => (ValueKind::Vec2, None, None, None),
        "Vec3" => (ValueKind::Vec3, None, None, None),
        "Color" => (ValueKind::Color, None, None, None),
        "Node" => (ValueKind::Node, None, None, None),
        "SpriteFrame" | "Texture2D" | "ImageAsset" => asset("texture"),
        "AudioClip" => asset("audio"),
        "Prefab" => asset("prefab"),
        "Material" => asset("material"),
        "Mesh" => asset("model"),
        "JsonAsset" => asset("json"),
        "TextAsset" => asset("text"),
        "Font" | "TTFFont" | "BitmapFont" => asset("font"),
        // Any other class name: a ScriptableObject type when one with that name exists.
        other => (ValueKind::Asset, None, Some(format!("so:{other}")), None),
    }
}

fn default_json(init: &str, kind: ValueKind, enum_list: &[EnumItem]) -> Option<Json> {
    let i = init.trim();
    let nums = (|| -> Option<Vec<f64>> {
        let open = i.find('(')?;
        let close = i.rfind(')')?;
        Some(i[open + 1..close].split(',').filter_map(|x| x.trim().parse().ok()).collect())
    })()
    .unwrap_or_default();
    match kind {
        ValueKind::Bool => Some(Json::Bool(i == "true")),
        ValueKind::Int | ValueKind::Float => i.parse::<f64>().ok().map(Json::from),
        ValueKind::String => Some(Json::from(unquote(i))),
        ValueKind::Vec2 | ValueKind::Vec3 => Some(Json::from(nums)),
        ValueKind::Color => {
            if let Some(name) = i.strip_prefix("Color.") {
                let c: [u8; 4] = match name {
                    "BLACK" => [0, 0, 0, 255],
                    "RED" => [255, 0, 0, 255],
                    "GREEN" => [0, 255, 0, 255],
                    "BLUE" => [0, 0, 255, 255],
                    "YELLOW" => [255, 255, 0, 255],
                    "GRAY" => [127, 127, 127, 255],
                    "TRANSPARENT" => [0, 0, 0, 0],
                    _ => [255, 255, 255, 255],
                };
                Some(Json::from(c.to_vec()))
            } else if i.starts_with(['\'', '"']) {
                Some(Json::from(unquote(i)))
            } else {
                let mut n = nums;
                n.resize(4, 255.0);
                Some(Json::from(n))
            }
        }
        ValueKind::Enum => {
            let member = i.rsplit('.').next().unwrap_or(i);
            enum_list.iter().find(|e| e.name == member).map(|e| Json::from(e.value)).or_else(|| i.parse::<i64>().ok().map(Json::from))
        }
        ValueKind::Array => {
            let inner = i.strip_prefix('[').and_then(|x| x.strip_suffix(']'))?;
            let items: Vec<Json> = split_top(inner, ',').iter().filter_map(|x| x.trim().parse::<f64>().ok()).map(Json::from).collect();
            Some(Json::from(items))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
import { _decorator, Component, Node, CCInteger, Color, Vec3, SpriteFrame, Enum, UITransform } from 'cc';
const { ccclass, property, requireComponent, range, tooltip } = _decorator;
enum Team { Red, Blue = 5, Green }
Enum(Team);

/** A player. */
@ccclass('Player')
@requireComponent(UITransform)
export class Player extends Component {
    // Lives left
    @property({ type: CCInteger, min: 0, max: 10, tooltip: 'Lives left' })
    lives = 3;
    @property(Node) target: Node | null = null;
    @property speed = 1.5;
    @property({ type: Enum(Team) }) team = Team.Blue;
    @property tint: Color = new Color(255, 0, 0, 255);
    @property spawn = new Vec3(1, 2, 3);
    @property(SpriteFrame) icon: SpriteFrame | null = null;
    @property([Node]) waypoints: Node[] = [];
    @property @range([0, 1, 0.1]) @tooltip('How bold') bold = 0.5;
    @property title = "Hero";
    @property({ type: EnemyConfig }) config: EnemyConfig | null = null;
    private notShown = 1;
}

@ccclass('EnemyConfig')
export class EnemyConfig extends ScriptableObject {
    @property maxHp = 100;
}
"#;

    #[test]
    fn reads_classes_and_properties() {
        let s = parse_ts(SRC, "db://assets/p.ts");
        assert_eq!(s.len(), 2);
        let p = &s[0];
        assert_eq!(p.id, "Player");
        assert!(!p.scriptable);
        assert_eq!(p.requires, vec!["cc.UITransform".to_string()]);
        let names: Vec<&str> = p.properties.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["lives", "target", "speed", "team", "tint", "spawn", "icon", "waypoints", "bold", "title", "config"]);
        let lives = p.property("lives").unwrap();
        assert_eq!((lives.kind, lives.min, lives.max), (ValueKind::Int, Some(0.0), Some(10.0)));
        assert_eq!(lives.tooltip.as_deref(), Some("Lives left"));
        assert_eq!(p.property("target").unwrap().kind, ValueKind::Node);
        let team = p.property("team").unwrap();
        assert_eq!(team.kind, ValueKind::Enum);
        assert_eq!(team.enum_list.iter().map(|e| e.value).collect::<Vec<_>>(), [0, 5, 6]);
        assert_eq!(team.default, Some(Json::from(5)));
        assert_eq!(p.property("tint").unwrap().kind, ValueKind::Color);
        assert_eq!(p.property("spawn").unwrap().default, Some(serde_json::json!([1.0, 2.0, 3.0])));
        assert_eq!(p.property("icon").unwrap().asset_type.as_deref(), Some("texture"));
        assert_eq!(p.property("waypoints").unwrap().element_kind, Some(ValueKind::Node));
        assert_eq!(p.property("bold").unwrap().max, Some(1.0));
        assert_eq!(p.property("title").unwrap().default, Some(Json::from("Hero")));
        assert_eq!(p.property("config").unwrap().asset_type.as_deref(), Some("so:EnemyConfig"));
        assert!(s[1].scriptable);
    }
}

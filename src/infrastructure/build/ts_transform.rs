//! Source transforms run on game scripts at build / preview time:
//!
//! 1. **Conditional compilation**: `// #if EDITOR` … `// #elif X` … `// #else` … `// #endif`
//!    (also `#if !EDITOR`, `&&`, `||`), evaluated against the build's defines. Removed regions
//!    become blank lines so line numbers stay the same.
//! 2. **`if (EDITOR) { … }` removal**: the original engine only guards editor code at run time
//!    with `if (EDITOR)`; the build deletes those blocks (keeping an `else` branch) and unwraps
//!    `if (!EDITOR) { … }`, so editor-only code never ships.
//! 3. **`getComponent<T>()`**: TypeScript erases generics, so the call can't find `T` at run
//!    time. Classes become `getComponent(T)`; interfaces become
//!    `getComponentByInterface(target, "T")`, answered by a generated registry of which
//!    component classes implement which interface. Same for `getComponents`,
//!    `getComponentInChildren`, `getComponentsInChildren`.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct TransformReport {
    pub directive_lines_removed: usize,
    pub editor_blocks_removed: usize,
    pub generic_calls_rewritten: usize,
    pub interface_calls_rewritten: usize,
    pub feature_imports_rerouted: usize,
    pub warnings: Vec<String>,
}

impl TransformReport {
    pub fn add(&mut self, o: &TransformReport) {
        self.directive_lines_removed += o.directive_lines_removed;
        self.editor_blocks_removed += o.editor_blocks_removed;
        self.generic_calls_rewritten += o.generic_calls_rewritten;
        self.interface_calls_rewritten += o.interface_calls_rewritten;
        self.feature_imports_rerouted += o.feature_imports_rerouted;
        self.warnings.extend(o.warnings.iter().cloned());
    }
}

/// What the transforms need to know about the project.
pub struct TransformContext<'a> {
    /// Defines that are true for this build (`PREVIEW`, `DEBUG`, `WEB`...). `EDITOR` is always false.
    pub defines: &'a BTreeSet<String>,
    /// Interfaces declared in the project's scripts.
    pub interfaces: &'a BTreeSet<String>,
    /// Import path (from the transformed file) of the runtime helper module.
    pub helper_import: String,
}

pub fn transform(source: &str, file: &str, cx: &TransformContext) -> (String, TransformReport) {
    let mut report = TransformReport::default();
    let s = preprocess(source, file, cx.defines, &mut report);
    let s = strip_editor_ifs(&s, &mut report);
    let s = rewrite_get_component(&s, cx, &mut report);
    let s = reroute_feature_imports(&s, cx, &mut report);
    (s, report)
}

// ---- 4. engine features imported from 'cc' ---------------------------------------------------------

/// Names the engine features module exports (see shared/engine-features).
pub const FEATURE_NAMES: [&str; 48] = [
    "header",
    "space",
    "hideInInspector",
    "readOnly",
    "textArea",
    "Editor",
    "PropertyDrawer",
    "EditorWindow",
    "customEditor",
    "customPropertyDrawer",
    "editorWindow",
    "menuItem",
    "InspectorLayout",
    "InspectorSection",
    "EditorWidget",
    "EditorAction",
    "EditorComponent",
    "ScriptableObject",
    "ISerializable",
    "ISerializationCallbackReceiver",
    "deserializeValue",
    "serializeValue",
    "SerializeReference",
    "SerializeRecord",
    "SerializeMap",
    "getSerializationFields",
    "SerializationFieldKind",
    "SerializableMap",
    "ManagedGraphCodec",
    "ManagedSchema",
    "RecordKeySchema",
    "MapKeySchema",
    "ExternalReferenceKind",
    "ExternalReferenceSchema",
    "ExternalReferenceId",
    "ExternalReferenceResolver",
    "ExternalReferenceOptions",
    "ManagedFields",
    "ManagedClassBinding",
    "ManagedGraphDocument",
    "registerInterfaces",
    "implementsInterface",
    "getComponentByInterface",
    "getComponentsByInterface",
    "getComponentInChildrenByInterface",
    "getComponentsInChildrenByInterface",
    "EditorScene",
    "EditorNode",
];

/// `import { Component, ScriptableObject } from 'cc'` -> keep `Component` from 'cc' and take
/// `ScriptableObject` from the generated engine-features module (works with any engine).
fn reroute_feature_imports(src: &str, cx: &TransformContext, report: &mut TransformReport) -> String {
    let mut out = src.to_owned();
    let mut moved_all: Vec<String> = Vec::new();
    let mut from = 0;
    loop {
        let Some(rel) = out[from..].find("import") else { break };
        let at = from + rel;
        from = at + 6;
        if at > 0 && (out.as_bytes()[at - 1].is_ascii_alphanumeric() || out.as_bytes()[at - 1] == b'_') {
            continue;
        }
        let Some(semi_rel) = out[at..].find(';') else { break };
        let end = at + semi_rel + 1;
        let stmt = out[at..end].to_owned();
        let is_cc = stmt.trim_end_matches(';').trim_end().ends_with("'cc'") || stmt.trim_end_matches(';').trim_end().ends_with("\"cc\"");
        if !is_cc || stmt.starts_with("import type") {
            continue;
        }
        let (Some(ob), Some(cb)) = (stmt.find('{'), stmt.rfind('}')) else { continue };
        let names: Vec<String> = stmt[ob + 1..cb].split(',').map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).collect();
        let base = |n: &str| n.trim_start_matches("type ").split(" as ").next().unwrap_or("").trim().to_owned();
        let (moved, kept): (Vec<String>, Vec<String>) = names.into_iter().partition(|n| FEATURE_NAMES.contains(&base(n).as_str()));
        if moved.is_empty() {
            continue;
        }
        moved_all.extend(moved);
        let lines = stmt.matches('\n').count();
        let replacement = if kept.is_empty() {
            "\n".repeat(lines)
        } else {
            format!("import {{ {} }} from 'cc';{}", kept.join(", "), "\n".repeat(lines))
        };
        out.replace_range(at..end, &replacement);
        from = at + replacement.len();
    }
    if moved_all.is_empty() {
        return out;
    }
    report.feature_imports_rerouted += moved_all.len();
    // Keep line numbers: the new import goes on the first line.
    format!("import {{ {} }} from '{}'; {out}", moved_all.join(", "), cx.helper_import)
}

// ---- 1. #if EDITOR -------------------------------------------------------------------------------

fn eval(expr: &str, defines: &BTreeSet<String>) -> bool {
    expr.split("||").any(|or| {
        or.split("&&").all(|t| {
            let t = t.trim().trim_matches(['(', ')']).trim();
            match t.strip_prefix('!') {
                Some(n) => !is_true(n.trim(), defines),
                None => is_true(t, defines),
            }
        })
    })
}

fn is_true(name: &str, defines: &BTreeSet<String>) -> bool {
    name == "true" || (name != "EDITOR" && defines.contains(name))
}

fn directive(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start();
    let t = t.strip_prefix("//").map(str::trim_start).unwrap_or(t);
    let t = t.strip_prefix('#')?;
    for d in ["if", "elif", "else", "endif"] {
        if let Some(rest) = t.strip_prefix(d)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            return Some((d, rest.trim()));
        }
    }
    None
}

fn preprocess(src: &str, file: &str, defines: &BTreeSet<String>, report: &mut TransformReport) -> String {
    // Stack of (parent active, a branch already taken, this branch active).
    let mut stack: Vec<(bool, bool, bool)> = Vec::new();
    let mut out = Vec::new();
    for (n, line) in src.lines().enumerate() {
        let active = stack.last().map(|s| s.2).unwrap_or(true);
        match directive(line) {
            Some(("if", e)) => {
                let v = active && eval(e, defines);
                stack.push((active, v, v));
                out.push(String::new());
                report.directive_lines_removed += 1;
            }
            Some(("elif", e)) => {
                if let Some(top) = stack.last_mut() {
                    let v = top.0 && !top.1 && eval(e, defines);
                    top.1 |= v;
                    top.2 = v;
                } else {
                    report.warnings.push(format!("{file}:{}: #elif without #if", n + 1));
                }
                out.push(String::new());
                report.directive_lines_removed += 1;
            }
            Some(("else", _)) => {
                if let Some(top) = stack.last_mut() {
                    top.2 = top.0 && !top.1;
                    top.1 = true;
                } else {
                    report.warnings.push(format!("{file}:{}: #else without #if", n + 1));
                }
                out.push(String::new());
                report.directive_lines_removed += 1;
            }
            Some(("endif", _)) => {
                if stack.pop().is_none() {
                    report.warnings.push(format!("{file}:{}: #endif without #if", n + 1));
                }
                out.push(String::new());
                report.directive_lines_removed += 1;
            }
            _ => {
                if active {
                    out.push(line.to_owned());
                } else {
                    out.push(String::new());
                    report.directive_lines_removed += 1;
                }
            }
        }
    }
    if !stack.is_empty() {
        report.warnings.push(format!("{file}: {} #if without #endif", stack.len()));
    }
    let mut s = out.join("\n");
    if src.ends_with('\n') {
        s.push('\n');
    }
    s
}

// ---- 2. if (EDITOR) { ... } ------------------------------------------------------------------------

/// Index of the matching close bracket, skipping strings and comments.
fn match_brace(s: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut i = open;
    while i < s.len() {
        match s[i] {
            b'\'' | b'"' | b'`' => {
                let q = s[i];
                i += 1;
                while i < s.len() && s[i] != q {
                    if s[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'/' if s.get(i + 1) == Some(&b'/') => {
                while i < s.len() && s[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if s.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < s.len() && !(s[i] == b'*' && s[i + 1] == b'/') {
                    i += 1;
                }
                i += 1;
            }
            b'{' | b'(' => depth += 1,
            b'}' | b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn skip_ws(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && s[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// Keep the line count when deleting text.
fn blank(text: &str) -> String {
    text.chars().filter(|c| *c == '\n').collect()
}

fn strip_editor_ifs(src: &str, report: &mut TransformReport) -> String {
    let mut s = src.to_owned();
    let mut search_from = 0;
    loop {
        let bytes = s.as_bytes();
        let Some(rel) = s[search_from..].find("if") else { break };
        let at = search_from + rel;
        search_from = at + 2;
        // Must be the keyword `if`, not part of a name.
        if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_' || bytes[at - 1] == b'.') {
            continue;
        }
        let p = skip_ws(bytes, at + 2);
        if bytes.get(p) != Some(&b'(') {
            continue;
        }
        let Some(pc) = match_brace(bytes, p) else { continue };
        let cond: String = s[p + 1..pc].chars().filter(|c| !c.is_whitespace()).collect();
        let negated = match cond.as_str() {
            "EDITOR" | "EDITOR===true" => false,
            "!EDITOR" | "EDITOR===false" => true,
            _ => continue,
        };
        let b = skip_ws(bytes, pc + 1);
        if bytes.get(b) != Some(&b'{') {
            report.warnings.push("if (EDITOR) without braces was left as is".into());
            continue;
        }
        let Some(be) = match_brace(bytes, b) else { continue };
        let then_body = s[b + 1..be].to_owned();
        // Optional else branch.
        let e = skip_ws(bytes, be + 1);
        let (else_body, end) = if s[e..].starts_with("else") && !s[e + 4..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
            let eb = skip_ws(bytes, e + 4);
            if bytes.get(eb) == Some(&b'{') {
                match match_brace(bytes, eb) {
                    Some(ee) => (Some(s[eb + 1..ee].to_owned()), ee + 1),
                    None => continue,
                }
            } else if s[eb..].starts_with("if") {
                // `else if (...) {...}`: keep the chain as a plain `if`.
                (Some(String::new()), eb)
            } else {
                (None, be + 1)
            }
        } else {
            (None, be + 1)
        };
        if negated && else_body.as_deref() == Some("") {
            report.warnings.push("if (!EDITOR) {...} else if ... was left as is".into());
            continue;
        }
        let whole = s[at..end].to_owned();
        let kept = if negated { then_body.clone() } else { else_body.clone().unwrap_or_default() };
        let replacement = if !negated && else_body.as_deref() == Some("") {
            // else-if chain: drop `if (EDITOR) {...} else ` and leave the following `if`.
            blank(&whole)
        } else {
            format!("{{{kept}}}{}", blank(&whole).chars().skip(kept.matches('\n').count()).collect::<String>())
        };
        s.replace_range(at..end, &replacement);
        report.editor_blocks_removed += 1;
        search_from = at + 1;
    }
    s
}

// ---- 3. getComponent<T>() --------------------------------------------------------------------------

const QUERIES: [&str; 4] = ["getComponentsInChildren", "getComponentInChildren", "getComponents", "getComponent"];

fn rewrite_get_component(src: &str, cx: &TransformContext, report: &mut TransformReport) -> String {
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut uses_helper = false;
    let bytes = src.as_bytes();
    while i < src.len() {
        let mut matched = None;
        for q in QUERIES {
            if src[i..].starts_with(q) && src[i + q.len()..].starts_with('<') && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_')) {
                matched = Some(q);
                break;
            }
        }
        let Some(q) = matched else {
            let ch = src[i..].chars().next().expect("in bounds");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };
        let lt = i + q.len();
        let Some(gt_rel) = src[lt..].find('>') else {
            out.push_str(q);
            i += q.len();
            continue;
        };
        let ty = src[lt + 1..lt + gt_rel].trim().to_owned();
        let after = lt + gt_rel + 1;
        let p = skip_ws(bytes, after);
        let valid_type = !ty.is_empty() && ty.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
        if !valid_type || bytes.get(p) != Some(&b'(') {
            out.push_str(&src[i..after]);
            i = after;
            continue;
        }
        let Some(pc) = match_brace(bytes, p) else {
            out.push_str(&src[i..after]);
            i = after;
            continue;
        };
        let args = src[p + 1..pc].trim();
        if cx.interfaces.contains(&ty) {
            // `<target>.getComponent<IFoo>()` -> `getComponentByInterface(<target>, "IFoo")`.
            let (target, cut) = receiver(&out);
            out.truncate(cut);
            let helper = match q {
                "getComponent" => "getComponentByInterface",
                "getComponents" => "getComponentsByInterface",
                "getComponentInChildren" => "getComponentInChildrenByInterface",
                _ => "getComponentsInChildrenByInterface",
            };
            let target = if target.is_empty() { "this".to_owned() } else { target };
            out.push_str(&format!("{helper}({target}, \"{ty}\"{})", if args.is_empty() { String::new() } else { format!(", {args}") }));
            report.interface_calls_rewritten += 1;
            uses_helper = true;
        } else {
            out.push_str(&format!("{q}({ty}{})", if args.is_empty() { String::new() } else { format!(", {args}") }));
            report.generic_calls_rewritten += 1;
        }
        i = pc + 1;
    }
    if uses_helper {
        out = format!(
            "import {{ getComponentByInterface, getComponentsByInterface, getComponentInChildrenByInterface, getComponentsInChildrenByInterface }} from '{}';\n{out}",
            cx.helper_import
        );
    }
    out
}

/// The expression before a trailing `.` in `out` (`this.node`, `other`), and where it starts.
fn receiver(out: &str) -> (String, usize) {
    let Some(stripped) = out.strip_suffix('.') else { return (String::new(), out.len()) };
    let b = stripped.as_bytes();
    let mut i = b.len();
    let mut depth = 0i32;
    while i > 0 {
        let c = b[i - 1];
        match c {
            b')' | b']' => depth += 1,
            b'(' | b'[' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            c if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'$' || c == b'?' || c == b'!' => {}
            _ => break,
        }
        i -= 1;
    }
    (stripped[i..].trim_end_matches(['?', '!']).to_owned(), i)
}

/// Generated runtime registry: interface name -> component class names implementing it.
pub fn interface_registry_ts(map: &BTreeMap<String, Vec<String>>) -> String {
    let mut s = String::from("// Generated by the editor at build time. Do not edit.\n// interface name -> component classes (ccclass names) that implement it\nimport { registerInterfaces } from './engine-features/ComponentQuery';\nexport const INTERFACE_IMPLEMENTATIONS: Record<string, string[]> = {\n");
    for (i, classes) in map {
        let list: Vec<String> = classes.iter().map(|c| format!("\"{c}\"")).collect();
        s.push_str(&format!("    \"{i}\": [{}],\n", list.join(", ")));
    }
    s.push_str("};\nregisterInterfaces(INTERFACE_IMPLEMENTATIONS);\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx<'a>(d: &'a BTreeSet<String>, i: &'a BTreeSet<String>) -> TransformContext<'a> {
        TransformContext { defines: d, interfaces: i, helper_import: "../engine/ComponentQuery".into() }
    }

    #[test]
    fn hash_if_editor_regions() {
        let d: BTreeSet<String> = ["PREVIEW".to_string()].into();
        let i = BTreeSet::new();
        let src = "a();\n// #if EDITOR\neditorOnly();\n// #elif PREVIEW\npreviewOnly();\n// #else\nrelease();\n// #endif\nb();\n";
        let (out, r) = transform(src, "f.ts", &cx(&d, &i));
        assert!(!out.contains("editorOnly") && out.contains("previewOnly") && !out.contains("release()"));
        assert_eq!(out.lines().count(), src.lines().count(), "line numbers kept");
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn if_editor_blocks() {
        let d = BTreeSet::new();
        let i = BTreeSet::new();
        let src = "start() {\n  if (EDITOR) {\n    gizmo();\n  } else {\n    play();\n  }\n  if (!EDITOR) { run(); }\n  if (EDITORIAL) { keep(); }\n}\n";
        let (out, r) = transform(src, "f.ts", &cx(&d, &i));
        assert!(!out.contains("gizmo"));
        assert!(out.contains("play();") && out.contains("run();") && out.contains("keep();"));
        assert_eq!(r.editor_blocks_removed, 2);
    }

    #[test]
    fn feature_imports_leave_cc() {
        let d = BTreeSet::new();
        let i = BTreeSet::new();
        let src = "import { _decorator, Component, ScriptableObject, ISerializable } from 'cc';\nimport { ScriptableObject as SO } from \"cc\";\nclass A {}\n";
        let (out, r) = transform(src, "f.ts", &cx(&d, &i));
        assert!(out.contains("import { _decorator, Component } from 'cc';"));
        assert!(out.starts_with("import { ScriptableObject, ISerializable, ScriptableObject as SO } from '../engine/ComponentQuery';"));
        assert_eq!(out.lines().count(), src.lines().count());
        assert_eq!(r.feature_imports_rerouted, 3);
    }

    #[test]
    fn get_component_generics() {
        let d = BTreeSet::new();
        let i: BTreeSet<String> = ["IDamageable".to_string()].into();
        let src = "const s = this.getComponent<Sprite>();\nconst d = other.node.getComponent<IDamageable>();\nconst all = this.getComponentsInChildren<IDamageable>(true);\n";
        let (out, r) = transform(src, "f.ts", &cx(&d, &i));
        assert!(out.contains("this.getComponent(Sprite)"));
        assert!(out.contains("getComponentByInterface(other.node, \"IDamageable\")"));
        assert!(out.contains("getComponentsInChildrenByInterface(this, \"IDamageable\", true)"));
        assert!(out.starts_with("import { getComponentByInterface"));
        assert_eq!((r.generic_calls_rewritten, r.interface_calls_rewritten), (1, 2));
    }
}

//! EV1 detached persistence DTO. No engine I/O or method enumeration. Opaque IDs
//! refer to a future generated registry, not JavaScript method names.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_BINDINGS: usize = 64;
pub const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScalarType { Boolean, Number, String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scalar { Boolean(bool), Number(f64), String(String) }

impl ScalarType {
    fn accepts(self, value: &Scalar) -> bool {
        match (self, value) {
            (Self::Boolean, Scalar::Boolean(_)) => true,
            (Self::Number, Scalar::Number(n)) => n.is_finite(),
            (Self::String, Scalar::String(s)) => s.len() <= 4096,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    #[serde(rename = "type")]
    pub scalar_type: ScalarType,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Declaration {
    pub version: u32,
    pub event_id: String,
    pub parameters: Vec<Parameter>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Method {
    pub id: String,
    pub declaring_type_id: String,
    pub signature_id: String,
    pub parameters: Vec<Parameter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind { Component, Scriptable, Static }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub kind: TargetKind,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "lowercase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Argument {
    Event { parameter_id: String, event_parameter_id: String },
    Constant { parameter_id: String, value: Scalar },
    Converted { parameter_id: String, event_parameter_id: String, converter_id: String },
}

impl Argument {
    fn parameter_id(&self) -> &str {
        match self {
            Self::Event { parameter_id, .. } | Self::Constant { parameter_id, .. } | Self::Converted { parameter_id, .. } => parameter_id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub listener_id: String,
    pub enabled: bool,
    pub target: Target,
    pub method: Method,
    pub arguments: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub declaration: Declaration,
    pub bindings: Vec<Binding>,
}

pub(crate) fn id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.:@/-".contains(&b))
}
fn check_id(value: &str) -> Result<(), String> {
    if id(value) { Ok(()) } else { Err("Invalid stable identity".into()) }
}
pub(crate) fn parameters(values: &[Parameter]) -> Result<(), String> {
    if values.len() > 4 { return Err("Maximum four parameters".into()); }
    let mut seen = BTreeSet::new();
    for p in values {
        check_id(&p.id)?;
        if !seen.insert(p.id.as_str()) { return Err("Duplicate parameter identity".into()); }
    }
    Ok(())
}

impl Document {
    /// Bound JSON input before allocation; malformed, unknown and duplicate
    /// fields are rejected, not silently migrated or saved.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_DOCUMENT_BYTES { return Err("Event document exceeds byte budget".into()); }
        let doc: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        doc.checked()
    }

    /// Validate and return detached, canonical method-argument ordering.
    /// Disabled rows are still structurally validated.
    pub fn checked(&self) -> Result<Self, String> {
        if self.declaration.version != 1 { return Err("Unsupported event version".into()); }
        check_id(&self.declaration.event_id)?;
        parameters(&self.declaration.parameters)?;
        if self.bindings.len() > MAX_BINDINGS { return Err("Event binding budget exceeded".into()); }
        let mut ids = BTreeSet::new();
        for b in &self.bindings {
            check_id(&b.listener_id)?;
            if !ids.insert(b.listener_id.as_str()) { return Err("Duplicate listener identity".into()); }
            check_id(&b.target.id)?;
            check_id(&b.method.declaring_type_id)?;
            check_id(&b.method.id)?;
            check_id(&b.method.signature_id)?;
            if b.target.kind == TargetKind::Static && b.target.id != b.method.declaring_type_id {
                return Err("Static target type mismatch".into());
            }
            parameters(&b.method.parameters)?;
            if b.arguments.len() != b.method.parameters.len() { return Err("Argument count mismatch".into()); }
            let mut args = BTreeSet::new();
            for a in &b.arguments {
                if !args.insert(a.parameter_id()) { return Err("Duplicate argument identity".into()); }
                let to = b.method.parameters.iter().find(|p| p.id == a.parameter_id()).ok_or("Unknown method parameter")?;
                match a {
                    Argument::Event { event_parameter_id, .. } => {
                        let from = self.declaration.parameters.iter().find(|p| p.id == *event_parameter_id).ok_or("Unknown event parameter")?;
                        if from.scalar_type != to.scalar_type { return Err("Dynamic argument type mismatch".into()); }
                    }
                    Argument::Converted { event_parameter_id, converter_id, .. } => {
                        check_id(converter_id)?;
                        if !self.declaration.parameters.iter().any(|p| p.id == *event_parameter_id) {
                            return Err("Unknown converted event parameter".into());
                        }
                    }
                    Argument::Constant { value, .. } if !to.scalar_type.accepts(value) => {
                        return Err("Constant argument type mismatch".into());
                    }
                    Argument::Constant { .. } => {}
                }
            }
        }
        let mut ordered = self.clone();
        for b in &mut ordered.bindings {
            b.arguments.sort_by_key(|a| b.method.parameters.iter().position(|p| p.id == a.parameter_id()).expect("checked above"));
        }
        Ok(ordered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOLDEN: &[u8] = include_bytes!("../../../tools/serialized-events/golden.json");

    #[test]
    fn ev1_golden_order_and_roundtrip() {
        let doc = Document::parse(GOLDEN).unwrap();
        let ids: Vec<_> = doc.bindings[0].arguments.iter().map(Argument::parameter_id).collect();
        assert_eq!(ids, ["message", "first", "second", "flag"]);
        assert_eq!(Document::parse(&serde_json::to_vec(&doc).unwrap()).unwrap(), doc);
        assert_eq!(doc.bindings[1].target.kind, TargetKind::Static);
        assert!(!doc.bindings[1].enabled);
    }

    #[test]
    fn ev1_bad_documents_rejected_without_repairing_input() {
        let raw: serde_json::Value = serde_json::from_slice(GOLDEN).unwrap();
        for (path, value) in [
            ("/declaration/version", serde_json::json!(2)),
            ("/declaration/eventId", serde_json::json!("bad id")),
            ("/bindings/0/arguments/0/eventParameterId", serde_json::json!("isCritical")),
            ("/bindings/0/arguments/1/value", serde_json::json!(1)),
            ("/bindings/1/target/id", serde_json::json!("wrong")),
            ("/bindings/1/listenerId", serde_json::json!("a1")),
            ("/bindings/0/arguments/2/parameterId", serde_json::json!("second")),
            ("/bindings/0/target/kind", serde_json::json!("node")),
        ] {
            let mut doc = raw.clone();
            *doc.pointer_mut(path).unwrap() = value;
            assert!(Document::parse(&serde_json::to_vec(&doc).unwrap()).is_err(), "{path}");
        }
        let mut doc = raw.clone();
        doc["bindings"][0]["unexpected"] = serde_json::json!("unknown");
        assert!(Document::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
        let duplicate = std::str::from_utf8(GOLDEN).unwrap().replace("\"version\": 1,", "\"version\": 1, \"version\": 1,");
        assert!(Document::parse(duplicate.as_bytes()).is_err());
        let mut doc = Document::parse(GOLDEN).unwrap();
        doc.bindings[0].arguments[1] = Argument::Constant { parameter_id: "first".into(), value: Scalar::Number(f64::INFINITY) };
        assert!(doc.checked().is_err());
        doc.bindings[0].arguments[1] = Argument::Constant { parameter_id: "first".into(), value: Scalar::Number(0.) };
        doc.bindings[0].arguments[0] = Argument::Constant { parameter_id: "message".into(), value: Scalar::String("😀".repeat(1025)) };
        assert!(doc.checked().is_err());
        assert!(Document::parse(&vec![0; MAX_DOCUMENT_BYTES+1]).is_err());
    }
}

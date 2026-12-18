//! Camera feature identity and limits shared by authoring and Play.
use super::{Component, Node, Value};

pub(crate) const TYPE: &str = "v2.RenderObjects";
pub(crate) const LIMIT: usize = 16;

pub(crate) fn features(node: &Node) -> impl Iterator<Item = &Component> {
    node.components.iter().filter(|c| c.type_id == TYPE)
}

pub(crate) fn name(feature: &Component) -> Result<&str, String> {
    match feature.get("featureName") {
        None => Ok("Render Objects"),
        Some(Value::String(s)) if !s.trim().is_empty() && s.encode_utf16().count() <= 64 => Ok(s),
        _ => Err("Render Objects needs a nonblank name of at most 64 UTF-16 units".into()),
    }
}

pub(crate) fn event(feature: &Component) -> Result<&'static str, String> {
    match feature.get("injectionPoint") {
        None | Some(Value::Enum(0)) => Ok("afterTransparent"),
        Some(Value::Enum(1)) => Ok("beforeTransparent"),
        _ => Err("Unsupported Render Objects injection point".into()),
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttachmentUse {
    Skipped,
    Color,
    ColorStencilBit0,
}

pub(crate) fn layer_mask(value: Option<&Value>, key: &str) -> Result<u32, String> {
    match value {
        Some(Value::Int(n)) => u32::try_from(*n).map_err(|_| format!("Invalid Render Objects layer mask: {key}")),
        _ => Err(format!("Invalid Render Objects layer mask: {key}")),
    }
}

pub(crate) fn stencil_mode(value: Option<&Value>) -> Result<i64, String> {
    match value {
        Some(Value::Enum(mode @ 0..=2)) => Ok(*mode),
        _ => Err("Invalid Render Objects option: stencil".into()),
    }
}

pub(crate) fn attachments(enabled: bool, filter: Option<&Value>, stencil: Option<&Value>) -> Result<AttachmentUse, String> {
    let filter = layer_mask(filter, "filterLayers")?;
    let mode = stencil_mode(stencil)?;
    Ok(match (enabled && filter != 0, mode) {
        (false, _) => AttachmentUse::Skipped,
        (true, 0) => AttachmentUse::Color,
        (true, _) => AttachmentUse::ColorStencilBit0,
    })
}

#[cfg(test)]
mod attachment_tests {
    use super::*;

    #[test]
    fn preview_describes_only_enabled_potential_sprite_draws() {
        let color = Some(&Value::Int(42));
        assert_eq!(attachments(true, color, Some(&Value::Enum(0))), Ok(AttachmentUse::Color));
        for mask in [1, 2] {
            assert_eq!(attachments(true, color, Some(&Value::Enum(mask))), Ok(AttachmentUse::ColorStencilBit0));
        }
        assert_eq!(attachments(true, Some(&Value::Int(0)), Some(&Value::Enum(1))), Ok(AttachmentUse::Skipped));
        assert_eq!(attachments(false, color, Some(&Value::Enum(1))), Ok(AttachmentUse::Skipped));
        assert!(attachments(true, color, Some(&Value::Enum(4))).is_err());
        assert!(attachments(true, Some(&Value::Int(-1)), Some(&Value::Enum(1))).is_err());
    }
}

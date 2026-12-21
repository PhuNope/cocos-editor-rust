//! Camera feature identity and limits shared by authoring and Play.
use std::collections::BTreeMap;
use super::{Component, Node, Value};

pub(crate) const TYPE: &str = "v2.RenderObjects";
pub(crate) const LIMIT: usize = 16;

pub(crate) fn features(node: &Node) -> impl Iterator<Item = &Component> {
    node.components.iter().filter(|c| c.type_id == TYPE)
}

fn feature_name(value: Option<&Value>) -> Result<&str, String> {
    match value {
        None => Ok("Render Objects"),
        Some(Value::String(s)) if !s.trim().is_empty() && s.encode_utf16().count() <= 64 => Ok(s),
        _ => Err("Render Objects needs a nonblank name of at most 64 UTF-16 units".into()),
    }
}

pub(crate) fn name(feature: &Component) -> Result<&str, String> {
    feature_name(feature.get("featureName"))
}

#[derive(Clone, Copy)]
enum RenderBoundary { BeforeOpaque, AfterOpaque, Before, After }

struct InjectionPoint {
    key: &'static str,
    boundary: Option<RenderBoundary>,
}

const POINTS: [InjectionPoint; 8] = [
    InjectionPoint { key: "afterTransparent", boundary: Some(RenderBoundary::After) },
    InjectionPoint { key: "beforeTransparent", boundary: Some(RenderBoundary::Before) },
    InjectionPoint { key: "beforeOpaque", boundary: Some(RenderBoundary::BeforeOpaque) },
    InjectionPoint { key: "afterOpaque", boundary: Some(RenderBoundary::AfterOpaque) },
    InjectionPoint { key: "beforeSkybox", boundary: None },
    InjectionPoint { key: "afterSkybox", boundary: None },
    InjectionPoint { key: "beforePostProcess", boundary: None },
    InjectionPoint { key: "afterPostProcess", boundary: None },
];

fn injection_point(value: Option<&Value>) -> Result<(&'static str, RenderBoundary), String> {
    let point = match value {
        None => POINTS.first(),
        Some(Value::Enum(index)) => usize::try_from(*index).ok().and_then(|index| POINTS.get(index)),
        _ => None,
    }.ok_or("Unknown Render Objects injection point")?;
    point.boundary.map(|boundary| (point.key, boundary))
        .ok_or_else(|| format!("Render Objects injection point {} is unavailable in the managed Cocos Render Pipeline", point.key))
}

pub(crate) fn event(feature: &Component) -> Result<&'static str, String> {
    Ok(injection_point(feature.get("injectionPoint"))?.0)
}

#[cfg(test)]
pub(crate) fn fixture_event_catalog() -> serde_json::Value {
    serde_json::Value::Array(POINTS.iter().enumerate().map(|(id, point)| serde_json::json!({
        "id": id, "event": point.key, "supported": point.boundary.is_some()
    })).collect())
}

#[derive(Default)]
pub(crate) struct SpriteOrder<'a> {
    pub before_opaque: Vec<PreviewPass<'a>>,
    pub after_opaque: Vec<PreviewPass<'a>>,
    pub before: Vec<PreviewPass<'a>>,
    pub after: Vec<PreviewPass<'a>>,
}

pub(crate) struct PreviewPass<'a> {
    pub index: usize,
    pub name: &'a str,
}

/// Preview configured ordering, without claiming actual Sprite matches.
pub(crate) fn schedule<'a>(
    source: impl IntoIterator<Item = (bool, &'a BTreeMap<String, Value>)>,
) -> Result<SpriteOrder<'a>, String> {
    let mut order = SpriteOrder::default();
    for (index, (enabled, props)) in source.into_iter().enumerate() {
        let name = feature_name(props.get("featureName"))?;
        let (_, point) = injection_point(props.get("injectionPoint"))?;
        if attachments(enabled, props.get("filterLayers"), props.get("stencil"))? == AttachmentUse::Skipped {
            continue;
        }
        let rows = match point {
            RenderBoundary::BeforeOpaque => &mut order.before_opaque,
            RenderBoundary::AfterOpaque => &mut order.after_opaque,
            RenderBoundary::Before => &mut order.before,
            RenderBoundary::After => &mut order.after,
        };
        rows.push(PreviewPass { index, name });
    }
    Ok(order)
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

#[cfg(test)]
mod event_tests {
    use super::*;

    #[test]
    fn configured_order_is_stable_and_omits_disabled_and_empty_entries() {
        let row = |label: &str, phase, layers| BTreeMap::from([
            ("featureName".into(), Value::String(label.into())),
            ("injectionPoint".into(), Value::Enum(phase)),
            ("filterLayers".into(), Value::Int(layers)),
            ("stencil".into(), Value::Enum(0)),
        ]);
        let authored = [
            (true, row("after first", 0, 1)),
            (true, row("before first", 1, 1)),
            (false, row("disabled", 1, 1)),
            (true, row("empty", 1, 0)),
            (true, row("before last", 1, 1)),
            (true, row("after last", 0, 1)),
            (true, row("after opaque", 3, 1)),
            (true, row("before opaque", 2, 1)),
            (true, row("second", 3, 1)),
        ];
        let order = schedule(authored.iter().map(|(on, props)| (*on, props))).unwrap();
        assert_eq!(order.before_opaque[0].index, 7);
        assert_eq!(order.after_opaque.iter().map(|p| p.index).collect::<Vec<_>>(), [6, 8]);
        assert_eq!(order.before.iter().map(|p| p.index).collect::<Vec<_>>(), [1, 4]);
        assert_eq!(order.after.iter().map(|p| p.name).collect::<Vec<_>>(), ["after first", "after last"]);
        let unsupported = row("not a Sprite boundary", 6, 0);
        assert!(schedule([(false, &unsupported)]).err().unwrap().contains("beforePostProcess"));
    }

    #[test]
    fn dormant_crp_boundaries_explain_why_they_cannot_execute() {
        let mut feature = Component {
            id: crate::domain::ComponentId(1),
            type_id: TYPE.into(),
            enabled: true,
            props: Default::default(),
        };
        assert_eq!(event(&feature), Ok("afterTransparent"));
        feature.props.insert("injectionPoint".into(), Value::Enum(1));
        assert_eq!(event(&feature), Ok("beforeTransparent"));
        for (index, key) in [(4, "beforeSkybox"), (7, "afterPostProcess")] {
            feature.props.insert("injectionPoint".into(), Value::Enum(index));
            let message = event(&feature).unwrap_err();
            assert!(message.contains(key) && message.contains("Cocos Render Pipeline"), "{message}");
        }
    }
}

//! Extract a Camera V2 feature from the play snapshot. Native Cocos has
//! no such component, so it must never reach the native deserializer.
use super::scene_export::{SceneExport, export_scene, registry::ProjectRegistry};
use crate::domain::{Component, Scene, Value, renderer_asset};
use serde_json::{Value as Json, json};

pub(super) use crate::domain::render_objects::TYPE;
use crate::domain::render_objects::{LIMIT, event, features, name};

fn project_pass(feature: &Component) -> Result<Option<(&str, i64)>, String> {
    let pass = match feature.get("passIndex") {
        None => 0,
        Some(Value::Int(index @ 0..=15)) => *index,
        _ => return Err("Material Pass Index must be in 0..15".into()),
    };
    let asset = match feature.get("materialAsset") {
        Some(Value::Asset(id)) => id.as_deref(),
        None => None,
        _ => return Err("Invalid Material asset".into()),
    };
    if !feature.enabled || !matches!(feature.get("overrideMaterial"), Some(Value::Enum(3))) {
        return Ok(None);
    }
    let id = asset
        .filter(|id| !id.is_empty())
        .ok_or("Assign a Material asset for Render Objects")?;
    Ok(Some((id, pass)))
}

/// Packet order follows first use in authored order, before event scheduling.
pub(super) fn selection(scene: &Scene) -> Result<Vec<(&str, i64)>, String> {
    let mut selected = Vec::new();
    for feature in scene.nodes().flat_map(features) {
        if let Some(pair) = project_pass(feature)?
            && !selected.contains(&pair)
        {
            if selected.len() == LIMIT {
                return Err(format!("Expected at most {LIMIT} Material passes"));
            }
            selected.push(pair);
        }
    }
    Ok(selected)
}

fn settings(feature: &Component) -> Result<Json, String> {
    let mask = |key: &str| match feature.get(key) {
        Some(Value::Int(n)) if u32::try_from(*n).is_ok() => Ok(*n),
        _ => Err(format!("Invalid Render Objects layer mask: {key}")),
    };
    let mode = |key: &str| match feature.get(key) {
        Some(Value::Enum(n @ 0..=2)) => Ok(*n),
        _ => Err(format!("Invalid Render Objects option: {key}")),
    };
    let Some(Value::Color(color)) = feature.get("overrideColor") else {
        return Err("Render Objects needs an override color".into());
    };
    if feature.props.keys().any(|key| {
        !matches!(
            key.as_str(),
            "filterLayers"
                | "stencilLayers"
                | "overrideColor"
                | "overrideMaterial"
                | "stencil"
                | "materialAsset"
                | "passIndex"
                | "featureName"
                | "injectionPoint"
        )
    }) {
        return Err("Unexpected Render Objects fields".into());
    }
    let filter = mask("filterLayers")?;
    let writer = mask("stencilLayers")?;
    let material = match feature.get("overrideMaterial") {
        Some(Value::Enum(3)) => 3,
        _ => mode("overrideMaterial")?,
    };
    let stencil = mode("stencil")?;
    let mut settings = json!({
        "filter": filter, "writer": writer, "material": material, "stencil": stencil,
        "color": [color.r, color.g, color.b, color.a]
    });
    if let Some((id, index)) = project_pass(feature)? {
        settings["materialUuid"] = json!(id);
        settings["passIndex"] = json!(index);
    }
    Ok(settings)
}

pub(super) fn validate(scene: &Scene) -> Result<(), String> {
    let mut owner = None;
    let mut ids = std::collections::HashSet::new();
    for node in scene.nodes() {
        for feature in features(node) {
            if owner.is_some_and(|id| id != node.id) || node.component("cc.Camera").is_none() {
                return Err("Attach Render Objects features to one Camera".into());
            }
            owner = Some(node.id);
            if !ids.insert(feature.id) || ids.len() > LIMIT {
                return Err(format!(
                    "Expected at most {LIMIT} distinct Render Objects features"
                ));
            }
            name(feature)?;
            event(feature)?;
            settings(feature)?;
        }
    }
    Ok(())
}

pub(crate) fn export(
    scene: &Scene,
    namespace: &str,
    registry: &ProjectRegistry,
) -> Result<SceneExport, String> {
    let native = |source: &Scene| {
        export_scene(source, namespace, registry)
            .map_err(|error| format!("Managed game native export: {error}"))
    };
    if super::game_renderer_asset::selection(scene)?.is_some() {
        return Err("Resolve Renderer Asset before exporting Camera V2".into());
    }
    let owner = scene.nodes().find(|n| n.component(TYPE).is_some());
    let has_slot = scene.nodes().any(|n| n.component("cc.Camera").is_some_and(|c| c.get(renderer_asset::PROPERTY).is_some()));
    if owner.is_none() && !has_slot { return native(scene); }
    validate(scene)?;
    let mut stripped = scene.clone();
    let ids: Vec<_> = scene.nodes().filter(|n| n.component(TYPE).is_some()
        || n.component("cc.Camera").is_some_and(|c| c.get(renderer_asset::PROPERTY).is_some())).map(|n| n.id).collect();
    for id in ids {
        let node = stripped.node_mut(id).ok_or("Missing Camera")?;
        node.components.retain(|c| c.type_id != TYPE);
        for c in node.components.iter_mut().filter(|c| c.type_id == "cc.Camera") {
            c.props.remove(renderer_asset::PROPERTY);
        }
    }
    let Some(owner) = owner else { return native(&stripped); };
    let stack: Vec<_> = features(owner).collect();
    let mut result = native(&stripped)?;
    if let [feature] = stack.as_slice()
        && feature.enabled
        && feature.get("featureName").is_none()
        && feature.get("injectionPoint").is_none()
    {
        result.table[0]["renderObjectsV1"] = settings(feature)?;
    } else {
        // Disabled drafts stay in the source scene. In particular they may
        // reference an unassigned Material. Even an empty list selects the stack profile.
        let mut entries = Vec::new();
        for feature in stack.into_iter().filter(|f| f.enabled) {
            entries.push(json!({
                "name": name(feature)?, "enabled": true,
                "event": event(feature)?, "settings": settings(feature)?
            }));
        }
        result.table[0]["renderObjectsV2"] = Json::Array(entries);
    }
    Ok(result)
}

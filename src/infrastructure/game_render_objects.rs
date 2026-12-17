//! Extract a Camera V2 feature from the play snapshot. Native Cocos has
//! no such component, so it must never reach the native deserializer.
use crate::domain::{Component, Scene, Value};
use super::scene_export::{SceneExport, export_scene, registry::ProjectRegistry};
use serde_json::{Value as Json, json};

pub(super) const TYPE: &str = "v2.RenderObjects";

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
    let id = asset.filter(|id| !id.is_empty()).ok_or("Assign a Material asset for Render Objects")?;
    Ok(Some((id, pass)))
}

pub(super) fn selection(scene: &Scene) -> Result<Option<(&str, i64)>, String> {
    match scene.nodes().find_map(|node| node.component(TYPE)) {
        Some(feature) => project_pass(feature),
        None => Ok(None),
    }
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
    if feature.props.keys().any(|key| !matches!(key.as_str(),
        "filterLayers" | "stencilLayers" | "overrideColor" | "overrideMaterial" | "stencil"
        | "materialAsset" | "passIndex")) {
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
    let mut found = false;
    for node in scene.nodes() {
        for feature in node.components.iter().filter(|c| c.type_id == TYPE) {
            if found || node.component("cc.Camera").is_none() {
                return Err("Attach one Render Objects feature to the Camera".into());
            }
            settings(feature)?;
            found = true;
        }
    }
    Ok(())
}

pub(crate) fn export(scene: &Scene, namespace: &str, registry: &ProjectRegistry) -> Result<SceneExport, String> {
    let native = |source: &Scene| export_scene(source, namespace, registry)
        .map_err(|error| format!("Managed game native export: {error}"));
    let Some(owner) = scene.nodes().find(|n| n.component(TYPE).is_some()) else {
        return native(scene);
    };
    validate(scene)?;
    let feature = owner.component(TYPE).ok_or("Missing Render Objects")?;
    let mut stripped = scene.clone();
    stripped.node_mut(owner.id).ok_or("Missing Camera")?.components.retain(|c| c.type_id != TYPE);
    let mut result = native(&stripped)?;
    if feature.enabled {
        result.table[0]["renderObjectsV1"] = settings(feature)?;
    }
    Ok(result)
}

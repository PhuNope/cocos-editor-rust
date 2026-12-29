//! Lower Renderer Assets to the existing managed game stack on the worker.
use std::path::Path;
use crate::domain::{ComponentId, Scene, Value, asset::{AssetInfo, uuid_for_url},
    render_objects, renderer_asset::{KIND, MAX_BYTES, PROPERTY, RendererAsset}};
use super::{game_render_objects, shader_catalog::resolve_file, web_compilation::read_plain};

pub(super) fn selection(scene: &Scene) -> Result<Option<(crate::domain::NodeId, &str)>, String> {
    let mut target = None;
    for node in scene.nodes() {
        for camera in node.components.iter().filter(|c| c.type_id == "cc.Camera") {
            match camera.get(PROPERTY) {
                None | Some(Value::Asset(None)) => {}
                Some(Value::Asset(Some(uuid))) if !uuid.is_empty() && target.is_none() => {
                    target = Some((node.id, uuid.as_str()));
                }
                _ => return Err("Camera V2 requires one valid Renderer Asset selection".into()),
            }
        }
    }
    Ok(target)
}

pub(crate) fn lower(scene: &Scene, root: &Path, assets: &[AssetInfo]) -> Result<Scene, String> {
    let Some((owner, id)) = selection(scene)? else { return Ok(scene.clone()); };
    let mut candidates = assets.iter().filter(|a| a.uuid == id);
    let entry = candidates.next().ok_or("Renderer Asset is missing from Assets")?;
    if candidates.next().is_some() || entry.asset_type != KIND || entry.editor_only || entry.is_dir
        || entry.size > MAX_BYTES || super::asset_identity::identity_at(root,&entry.url)? != id
        || !entry.url.to_ascii_lowercase().ends_with(".renderer") {
        return Err("Assign an unambiguous runtime .renderer asset up to 64 KiB".into());
    }
    let relative = entry.url.strip_prefix("db://assets/").ok_or("Invalid Renderer Asset URL")?;
    let path = resolve_file(&root.join("assets"), relative)?;
    let document = RendererAsset::parse(&read_plain(&path, MAX_BYTES)?)?;
    // Use a private Play snapshot. Neither source nor the on-disk asset is written.
    let mut resolved = scene.clone();
    let stack: Vec<_> = document.features.into_iter()
        .map(|feature| feature.into_component(ComponentId(resolved.alloc_id()))).collect();
    let node = resolved.node_mut(owner).ok_or("Missing Renderer Asset Camera")?;
    node.components.retain(|c| c.type_id != render_objects::TYPE);
    let camera = node.components.iter_mut().find(|c| c.type_id == "cc.Camera").ok_or("Missing Camera")?;
    camera.props.remove(PROPERTY);
    node.components.extend(stack);
    game_render_objects::validate(&resolved)?;
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::{NodeId, asset::{AssetInfo, uuid_for_url}, render_objects::features}, infrastructure::{game_render_objects, host_process::RunDirectory}};
    use std::fs;

    #[test]
    fn shared_asset_replaces_inline_stack_without_mutating_source() {
        let mut scene: Scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-material-stack.scene")).unwrap();
        let root = RunDirectory::create().unwrap();
        let asset_dir = root.0.join("assets");
        fs::create_dir(&asset_dir).unwrap();
        let camera = NodeId(2);
        let inline = scene.node(camera).unwrap();
        assert!(inline.component("cc.Camera").is_some());
        let mut definition = serde_json::json!({"version": 1, "features": features(inline).map(|f|
            serde_json::json!({"enabled": f.enabled, "props": f.props})).collect::<Vec<_>>()});
        // The selected asset, not the inline draft, controls authored order.
        definition["features"].as_array_mut().unwrap().reverse();
        let content = serde_json::to_vec(&definition).unwrap();
        let url = "db://assets/Mixed.renderer";
        let path = asset_dir.join("Mixed.renderer");
        fs::write(&path, &content).unwrap();
        let info = AssetInfo { uuid: uuid_for_url(url), url: url.into(), name: "Mixed.renderer".into(),
            asset_type: "renderer".into(), is_dir: false, size: content.len() as u64,
            children: vec![], sub_type: None, editor_only: false };
        let c = scene.node_mut(camera).unwrap().components.iter_mut().find(|c| c.type_id == "cc.Camera").unwrap();
        c.props.insert(PROPERTY.into(), Value::Asset(Some(info.uuid.clone())));
        let original = serde_json::to_vec(&scene).unwrap();

        let effective = lower(&scene, &root.0, std::slice::from_ref(&info)).unwrap();
        let mut expected: Scene = serde_json::from_slice(&original).unwrap();
        let draft = expected.node_mut(camera).unwrap();
        draft.components[0].props.remove(PROPERTY);
        draft.components.swap(1, 2);
        assert_eq!(game_render_objects::selection(&effective).unwrap(), game_render_objects::selection(&expected).unwrap());
        assert_eq!(features(effective.node(camera).unwrap()).map(|f| &f.props).collect::<Vec<_>>(),
            features(expected.node(camera).unwrap()).map(|f| &f.props).collect::<Vec<_>>());
        assert!(effective.node(camera).unwrap().component("cc.Camera").unwrap().get(PROPERTY).is_none());
        let registry = super::super::game_sprite::registry(super::super::game_sprite::validate(&effective).unwrap());
        let scene_url = "db://assets/Equivalent.scene";
        assert_eq!(game_render_objects::export(&effective, scene_url, &registry).unwrap().table,
            game_render_objects::export(&expected, scene_url, &registry).unwrap().table);
        assert!(game_render_objects::export(&scene, scene_url, &registry).is_err());
        assert_eq!(serde_json::to_vec(&scene).unwrap(), original);
        assert_eq!(fs::read(&path).unwrap(), content);
        assert!(lower(&scene, &root.0, &[]).is_err());
        assert!(lower(&scene, &root.0, &[info.clone(), info.clone()]).is_err());
        fs::write(&path, br#"{"version":2,"features":[]}"#).unwrap();
        assert!(lower(&scene, &root.0, std::slice::from_ref(&info)).is_err());
        fs::write(&path, &content).unwrap();
        let mut hidden = info.clone();
        hidden.editor_only = true;
        assert!(lower(&scene, &root.0, &[hidden]).is_err());
        fs::write(asset_dir.join(".editor-only"), "").unwrap();
        assert!(lower(&scene, &root.0, &[info]).is_err());
    }
}

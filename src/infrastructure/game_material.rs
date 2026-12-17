//! Keep asset selection on the editor side and bounded reads on the stage worker.
//! Material identity uses the Assets URL. Effects use their Cocos .meta identity.
use std::path::{Path, PathBuf};
use serde_json::{Value as Json, json};
use crate::{application::build::BuildControl, domain::{Scene, asset::{AssetInfo, uuid_for_url}}};
use super::{
    game_render_objects::selection, shader_catalog::{effect_uuid, resolve_file},
    shader_discovery::digest, web_compilation::read_plain,
};

const MATERIAL_LIMIT: u64 = 64 * 1024;
const EFFECT_LIMIT: u64 = 128 * 1024;
const MAX_EFFECTS: usize = 256;

#[derive(Clone)]
pub(super) struct MaterialSource {
    root: PathBuf,
    uuid: String,
    material: String,
    effects: Vec<String>,
}

fn relative(info: &AssetInfo) -> Result<String, String> {
    if info.editor_only || info.is_dir || uuid_for_url(&info.url) != info.uuid {
        return Err("Use a runtime Material or Effect from Assets".into());
    }
    let path = info.url.strip_prefix("db://assets/").ok_or("Invalid Material or Effect URL")?;
    Ok(path.to_owned())
}

impl MaterialSource {
    pub fn resolve(scene: &Scene, root: &Path, assets: &[AssetInfo]) -> Result<Option<Self>, String> {
        let Some((id, _)) = selection(scene)? else { return Ok(None) };
        let mut matches = assets.iter().filter(|asset| asset.uuid == id);
        let info = matches.next().ok_or("Missing Render Objects Material in Assets")?;
        if matches.next().is_some() || info.asset_type != "material"
            || !info.url.to_ascii_lowercase().ends_with(".mtl") || info.size > MATERIAL_LIMIT {
            return Err("Assign one unambiguous .mtl up to 64 KiB".into());
        }
        let material = relative(info)?;
        let mut effects = Vec::new();
        for entry in assets.iter().filter(|a| !a.editor_only && !a.is_dir && a.asset_type == "effect") {
            if effects.len() >= MAX_EFFECTS { return Err("Camera V2 supports up to 256 indexed Effects".into()); }
            if !entry.url.to_ascii_lowercase().ends_with(".effect") { return Err("Invalid Effect extension".into()); }
            effects.push(relative(entry)?);
        }
        Ok(Some(Self { root: root.join("assets"), uuid: id.into(), material, effects }))
    }

    fn effect(&self, id: &str, control: &BuildControl) -> Result<PathBuf, String> {
        let mut found = None;
        for relative in &self.effects {
            control.checkpoint()?;
            let path = resolve_file(&self.root, relative)?;
            let mut meta = path.as_os_str().to_owned();
            meta.push(".meta");
            if !Path::new(&meta).try_exists().map_err(|e| e.to_string())? { continue; }
            if effect_uuid(&path)? == id && found.replace(path).is_some() {
                return Err(format!("Duplicate Effect UUID {id}"));
            }
        }
        found.ok_or_else(|| format!("No runtime .effect.meta for Material effect {id}"))
    }

    pub fn packet(&self, scene: &Scene, control: &BuildControl) -> Result<Vec<u8>, String> {
        let (uuid, pass) = selection(scene)?.ok_or("Missing Material selection")?;
        if uuid != self.uuid { return Err("Material snapshot changed".into()); }
        control.checkpoint()?;
        let path = resolve_file(&self.root, &self.material)?;
        let material = String::from_utf8(read_plain(&path, MATERIAL_LIMIT)?)
            .map_err(|_| "Material must be UTF-8")?;
        let record: Json = serde_json::from_str(&material).map_err(|e| format!("Invalid Material JSON: {e}"))?;
        if record["__type__"] != "cc.Material" { return Err("Expected cc.Material".into()); }
        let id = record["_effectAsset"]["__uuid__"].as_str().ok_or("Missing Material Effect UUID")?;
        let path = self.effect(id, control)?;
        let effect = String::from_utf8(read_plain(&path, EFFECT_LIMIT)?)
            .map_err(|_| "Effect must be UTF-8")?;
        if effect_uuid(&path)? != id { return Err("Effect identity changed during capture".into()); }
        let chunks = super::game_chunks::capture(&self.root, &effect, control)?;
        let packet = serde_json::to_vec(&json!({
            "chunks": chunks,
            "uuid": uuid, "passIndex": pass, "material": material, "effectUuid": id, "effect": effect,
            "materialSha256": digest(material.as_bytes()), "effectSha256": digest(effect.as_bytes())
        })).map_err(|e| e.to_string())?;
        if packet.len() > 1024 * 1024 { return Err("Material packet exceeds 1 MiB".into()); }
        Ok(packet)
    }
}

pub(super) fn detail_id(packet: &[u8]) -> Result<Option<String>, String> {
    let data: Json = serde_json::from_slice(packet).map_err(|e| e.to_string())?;
    let record: Json = serde_json::from_str(data["material"].as_str().ok_or("Missing Material")?)
        .map_err(|e| e.to_string())?;
    let pass = data["passIndex"].as_u64().ok_or("Missing pass")? as usize;
    Ok(record["_props"][pass]["detailTexture"]["__uuid__"].as_str().map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::{Value, asset::EDITOR_ONLY_MARKER}, infrastructure::host_process::RunDirectory};
    use std::fs;

    fn asset(file: &str, kind: &str) -> AssetInfo {
        let url = format!("db://assets/{file}");
        AssetInfo {
            uuid: uuid_for_url(&url), url, name: file.into(), asset_type: kind.into(), is_dir: false,
            size: 0, children: Vec::new(), sub_type: None, editor_only: false,
        }
    }

    #[test]
    fn material_packet_binds_effect_metadata_and_rejects_ambiguous_or_hidden_assets() {
        let root = RunDirectory::create().unwrap();
        let dir = root.0.join("assets");
        fs::create_dir(&dir).unwrap();
        let mut scene: Scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-sprite-material.scene")).unwrap();
        let mtl = asset("aurora.mtl", "material");
        let fx = asset("aurora.effect", "effect");
        let files = [mtl.clone(), fx.clone()];
        let control = BuildControl::default();
        assert!(MaterialSource::resolve(&scene, &root.0, &[fx.clone()]).is_err());
        let source = MaterialSource::resolve(&scene, &root.0, &files).unwrap().unwrap();
        fs::write(dir.join("aurora.mtl"), include_bytes!("../../sample-project/assets/aurora.mtl")).unwrap();
        fs::write(dir.join("aurora.effect"), include_bytes!("../../sample-project/assets/aurora.effect")).unwrap();
        assert!(source.packet(&scene, &control).is_err());
        fs::write(dir.join("aurora.effect.meta"), include_bytes!("../../sample-project/assets/aurora.effect.meta")).unwrap();
        let packet: Json = serde_json::from_slice(&source.packet(&scene, &control).unwrap()).unwrap();
        assert_eq!(packet["passIndex"], 1);
        assert_eq!(packet["effectSha256"], digest(include_bytes!("../../sample-project/assets/aurora.effect")));
        let duplicate = MaterialSource::resolve(&scene, &root.0, &[mtl, fx.clone(), fx]).unwrap().unwrap();
        assert!(duplicate.packet(&scene, &control).is_err());
        fs::write(dir.join(EDITOR_ONLY_MARKER), "").unwrap();
        assert!(source.packet(&scene, &control).is_err());
        let camera = scene.nodes().find(|n| n.component("cc.Camera").is_some()).unwrap().id;
        let feature = &mut scene.node_mut(camera).unwrap().components[1];
        feature.props.insert("passIndex".into(), Value::Int(16));
        assert!(selection(&scene).is_err());
        scene.node_mut(camera).unwrap().components[1].props.insert("passIndex".into(), Value::Int(0));
        scene.node_mut(camera).unwrap().components[1].enabled = false;
        assert!(MaterialSource::resolve(&scene, &root.0, &[]).unwrap().is_none());
    }
}

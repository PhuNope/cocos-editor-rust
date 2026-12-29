//! Keep asset selection on the editor side and bounded reads on the stage worker.
//! Material identity uses project asset metadata. Effects use their Cocos .meta identity.
use std::collections::{BTreeMap, BTreeSet};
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
    materials: BTreeMap<String, String>,
    passes: Vec<(String, i64)>,
    effects: Vec<String>,
}

fn relative(root:&Path,info: &AssetInfo) -> Result<String, String> {
    if info.editor_only || info.is_dir || super::asset_identity::identity_at(root,&info.url)? != info.uuid {
        return Err("Use a runtime Material or Effect from Assets".into());
    }
    let path = info.url.strip_prefix("db://assets/").ok_or("Invalid Material or Effect URL")?;
    Ok(path.to_owned())
}

impl MaterialSource {
    pub fn resolve(scene: &Scene, root: &Path, assets: &[AssetInfo]) -> Result<Option<Self>, String> {
        let passes = selection(scene)?;
        if passes.is_empty() { return Ok(None); }
        let mut materials = BTreeMap::new();
        for &(id, _) in &passes {
            if materials.contains_key(id) { continue; }
            let mut matches = assets.iter().filter(|asset| asset.uuid == id);
            let info = matches.next().ok_or("Missing Render Objects Material in Assets")?;
            if matches.next().is_some() || info.asset_type != "material"
                || !info.url.to_ascii_lowercase().ends_with(".mtl") || info.size > MATERIAL_LIMIT {
                return Err("Assign one unambiguous .mtl up to 64 KiB".into());
            }
            materials.insert(id.to_owned(), relative(root,info)?);
        }
        let passes = passes.into_iter().map(|(id, pass)| (id.to_owned(), pass)).collect();
        let mut effects = Vec::new();
        for entry in assets.iter().filter(|a| !a.editor_only && !a.is_dir && a.asset_type == "effect") {
            if effects.len() >= MAX_EFFECTS { return Err("Camera V2 supports up to 256 indexed Effects".into()); }
            if !entry.url.to_ascii_lowercase().ends_with(".effect") { return Err("Invalid Effect extension".into()); }
            effects.push(relative(root,entry)?);
        }
        Ok(Some(Self { root: root.join("assets"), materials, passes, effects }))
    }

    fn effect_index(&self, control: &BuildControl) -> Result<BTreeMap<String, Vec<PathBuf>>, String> {
        let mut index = BTreeMap::<String, Vec<PathBuf>>::new();
        for relative in &self.effects {
            control.checkpoint()?;
            let path = resolve_file(&self.root, relative)?;
            let mut meta = path.as_os_str().to_owned();
            meta.push(".meta");
            if !Path::new(&meta).try_exists().map_err(|e| e.to_string())? { continue; }
            index.entry(effect_uuid(&path)?).or_default().push(path);
        }
        Ok(index)
    }

    pub fn packet(&self, scene: &Scene, control: &BuildControl) -> Result<Vec<u8>, String> {
        if !selection(scene)?.into_iter().eq(self.passes.iter().map(|(id, pass)| (id.as_str(), *pass))) {
            return Err("Material snapshot changed".into());
        }
        let effects = self.effect_index(control)?;
        let mut sources = BTreeMap::new();
        let mut packet = Vec::new();
        let multiple = self.passes.len() > 1;
        if multiple { packet.push(b'['); }
        for (index, (uuid, pass)) in self.passes.iter().enumerate() {
            control.checkpoint()?;
            let record = match sources.entry(uuid) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => entry.insert(self.capture(uuid, &effects, control)?),
            };
            record["passIndex"] = json!(pass);
            if index > 0 { packet.push(b','); }
            serde_json::to_writer(&mut packet, record).map_err(|e| e.to_string())?;
            if packet.len() + usize::from(multiple) > 1024 * 1024 {
                return Err("Combined Material packet exceeds 1 MiB".into());
            }
        }
        if multiple { packet.push(b']'); }
        Ok(packet)
    }

    fn capture(&self, uuid: &str, effects: &BTreeMap<String, Vec<PathBuf>>, control: &BuildControl) -> Result<Json, String> {
        let relative=self.materials.get(uuid).ok_or("Missing Material binding")?;
        let index=super::asset_identity::Index::load(self.root.parent().ok_or("Missing project root")?)?;
        if index.resolve(&format!("db://assets/{relative}"))?!=uuid{return Err("Material identity changed after capture".into())}
        let path = resolve_file(&self.root, relative)?;
        let material = String::from_utf8(read_plain(&path, MATERIAL_LIMIT)?)
            .map_err(|_| "Material must be UTF-8")?;
        let record: Json = serde_json::from_str(&material).map_err(|e| format!("Invalid Material JSON: {e}"))?;
        if record["__type__"] != "cc.Material" { return Err("Expected cc.Material".into()); }
        let id = record["_effectAsset"]["__uuid__"].as_str().ok_or("Missing Material Effect UUID")?;
        let paths = effects.get(id).ok_or_else(|| format!("No runtime .effect.meta for Material effect {id}"))?;
        let [path] = paths.as_slice() else { return Err(format!("Duplicate Effect UUID {id}")); };
        let effect = String::from_utf8(read_plain(path, EFFECT_LIMIT)?)
            .map_err(|_| "Effect must be UTF-8")?;
        if effect_uuid(path)? != id { return Err("Effect identity changed during capture".into()); }
        let chunks = super::game_chunks::capture(&self.root, &effect, control)?;
        index.verify_current()?;
        Ok(json!({
            "chunks": chunks,
            "uuid": uuid, "material": material, "effectUuid": id, "effect": effect,
            "materialSha256": digest(material.as_bytes()), "effectSha256": digest(effect.as_bytes())
        }))
    }
}

pub(super) fn texture_ids(packet: &[u8]) -> Result<Vec<String>, String> {
    let data: Json = serde_json::from_slice(packet).map_err(|e| e.to_string())?;
    let records = data.as_array().map(Vec::as_slice).unwrap_or_else(|| std::slice::from_ref(&data));
    let mut ids = BTreeSet::new();
    for record in records {
        let material = crate::domain::material::Material::parse(record["material"].as_str().ok_or("Missing Material")?)?;
        let pass = record["passIndex"].as_u64().ok_or("Missing pass")? as usize;
        ids.extend(material.texture_ids(pass)?);
    }
    Ok(ids.into_iter().collect())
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

    fn stack() -> (Scene, MaterialSource) {
        let scene: Scene = serde_json::from_str(include_str!(
            "../../sample-project/assets/scenes/runtime-material-stack.scene"
        )).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
        let assets = [asset("aurora.mtl", "material"), asset("prism.mtl", "material"),
            asset("aurora.effect", "effect"), asset("prism.effect", "effect")];
        assert!(MaterialSource::resolve(&scene, &root, &assets[1..]).is_err());
        let source = MaterialSource::resolve(&scene, &root, &assets).unwrap().unwrap();
        (scene, source)
    }

    #[test]
    fn material_stack_collects_selected_textures_and_rejects_stale_bindings() {
        let (mut scene, source) = stack();
        let control = BuildControl::default();
        let bytes = source.packet(&scene, &control).unwrap();
        let records: Vec<Json> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["passIndex"], 0);
        assert_eq!(records[1]["passIndex"], 1);
        assert_eq!(texture_ids(&bytes).unwrap().len(), 2);
        let node = scene.node_mut(crate::domain::NodeId(2)).unwrap();
        node.components[2].enabled = false;
        assert!(source.packet(&scene, &control).is_err());
    }

    #[test]
    fn distinct_passes_of_one_source_share_capture_and_repeated_pairs_are_deduplicated() {
        let (mut scene, _) = stack();
        let node = scene.node_mut(crate::domain::NodeId(2)).unwrap();
        let mut other = node.components[1].clone();
        other.id = node.components[2].id;
        other.props.insert("passIndex".into(), Value::Int(1));
        node.components[2] = other.clone();
        other.id = crate::domain::ComponentId(22);
        node.components.push(other);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
        let assets = [asset("aurora.mtl", "material"), asset("aurora.effect", "effect")];
        let source = MaterialSource::resolve(&scene, &root, &assets).unwrap().unwrap();
        let bytes = source.packet(&scene, &BuildControl::default()).unwrap();
        let records: Vec<Json> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["materialSha256"], records[1]["materialSha256"]);
        assert_ne!(records[0]["passIndex"], records[1]["passIndex"]);
    }
}

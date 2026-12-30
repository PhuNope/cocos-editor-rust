//! Bounded full-image SpriteFrame dependencies for a private game stage.
//! Resolve identity in memory. Only the worker opens and decodes project data.
use std::{collections::{BTreeMap, BTreeSet}, fs, io::Cursor, path::{Path, PathBuf}};
use crate::application::build::BuildControl;
use crate::domain::{Node, Scene, Value, asset::{AssetInfo, EDITOR_ONLY_MARKER, is_editor_folder_name, uuid_for_url}};
use super::{scene_export::registry::{AssetMapping, ProjectRegistry}, web_compilation::read_plain};

const MAX_PNG: u64 = 4 * 1024 * 1024;
const MAX_SIDE: u32 = 1024;

const MAX_SPRITES: usize = 64;
const MAX_TEXTURES: usize = 16;
const MAX_PACKET: usize = 16 * 1024 * 1024;

pub(crate) fn validate(scene: &Scene) -> Result<BTreeSet<String>, String> {
    let camera = scene.nodes().find_map(|n| n.component("cc.Camera")).ok_or("Missing Camera")?;
    let Some(Value::Int(mask)) = camera.get("visibility") else { return Err("Missing Camera visibility".into()); };
    let mut uuids = BTreeSet::new();
    let mut count = 0;
    for node in scene.nodes() {
        let sorting = node.component("cc.Sorting2D");
        if node.component("cc.Sprite").is_none() {
            if sorting.is_some() || node.component("cc.UITransform").is_some() {
                return Err("UITransform and Sorting2D require a Sprite in Camera V2".into());
            }
            continue;
        }
        count += 1;
        if count > MAX_SPRITES { return Err("Camera V2 supports up to 64 Sprites".into()); }
        if !scene.runtime_ui.panel_parent(scene,node.id) || !node.active || node.components.iter().any(|c| !c.enabled)
            || node.components.len() != (if sorting.is_some() { 3 } else { 2 }) {
            return Err("Each Sprite needs an active root child with UITransform and optional Sorting2D".into());
        }
        if let Some(sort) = sorting {
            if !matches!(sort.get("sortingLayer"), Some(Value::Enum(0..=2)))
                || !matches!(sort.get("sortingOrder"), Some(Value::Int(-32768..=32767))) {
                return Err("Use Background, Default or Foreground and a signed 16-bit sorting order".into());
            }
        }
        uuids.insert(texture_id(node, *mask,scene.runtime_ui.slices.contains_key(&node.id))?.to_owned());
        if uuids.len() > MAX_TEXTURES { return Err("Camera V2 supports up to 16 distinct PNGs".into()); }
    }
    if count == 0 { return Err("Missing Sprite".into()); }
    Ok(uuids)
}

fn texture_id(node: &Node, visibility: i64,sliced:bool) -> Result<&str, String> {
    let ui = node.component("cc.UITransform").ok_or("Sprite needs UITransform")?;
    let sprite = node.component("cc.Sprite").unwrap();
    if !matches!(ui.get("contentSize"), Some(Value::Vec2(v))
        if [v.x, v.y].iter().all(|n| n.is_finite() && *n > 0. && *n <= 4096.))
        || !matches!(ui.get("anchorPoint"), Some(Value::Vec2(v))
            if (0. ..=1.).contains(&v.x) && (0. ..=1.).contains(&v.y)) {
        return Err("Sprite needs a positive size up to 4096 and an anchor in 0..1".into());
    }
    if sprite.get("type")!=Some(&Value::Enum(if sliced{1}else{0}))
        || !matches!(sprite.get("sizeMode"), Some(Value::Enum(0)))
        || !matches!(sprite.get("color"), Some(Value::Color(_)))
        || !matches!(sprite.get("grayscale"), None | Some(Value::Bool(false))) {
        return Err("Sprite V2 requires SIMPLE or explicit SLICED metadata, CUSTOM size, tint and no grayscale".into());
    }
    if visibility & node.layer == 0 {
        return Err("Camera visibility excludes the Sprite layer".into());
    }
    match sprite.get("spriteFrame") {
        Some(Value::Asset(Some(id))) if !id.is_empty() => Ok(id),
        _ => Err("Assign a PNG texture to Sprite Frame".into()),
    }
}

pub(crate) fn registry(uuids: BTreeSet<String>) -> ProjectRegistry {
    let mut assets = ProjectRegistry::default();
    for id in &uuids {
        assets.assets.insert(id.clone(), AssetMapping {
            runtime_uuid: id.clone(), asset_class: "cc.SpriteFrame".into(),
        });
    }
    assets.restrict_assets(uuids);
    assets
}

#[derive(Clone)]
pub(super) struct SpriteSource {
    root: PathBuf,
    // One indexed source per UUID in canonical packet order.
    textures: BTreeMap<String, String>,
    candidates: Vec<AssetInfo>,
}

impl SpriteSource {
    pub(super) fn resolve(scene: &Scene, root: &Path, assets: &[AssetInfo]) -> Result<Self, String> {
        let mut textures = BTreeMap::new();
        for id in validate(scene)? {
            let relative = Self::relative_path(root,&id, assets)?;
            textures.insert(id, relative);
        }
        let candidates = if !super::game_render_objects::selection(scene)?.is_empty() {
            assets.iter().filter(|a| !a.is_dir && a.asset_type == "texture").cloned().collect()
        } else { Vec::new() };
        Ok(Self { root: root.join("assets"), textures, candidates })
    }

    fn relative_path(root:&Path,id: &str, assets: &[AssetInfo]) -> Result<String, String> {
        let mut matches = assets.iter().filter(|a| a.uuid == id);
        let info = matches.next().ok_or("Sprite Frame texture is missing from Assets")?;
        let relative = info.url.strip_prefix("db://assets/").ok_or("Invalid Sprite URL")?;
        if matches.next().is_some() || info.asset_type != "texture" || info.editor_only
            || info.is_dir || super::asset_identity::identity_at(root,&info.url)? != id || info.size > MAX_PNG
            || !relative.to_ascii_lowercase().ends_with(".png")
            || relative.split('/').any(|s| s.is_empty() || s.starts_with('.') || s.contains([':', '\\'])
                || is_editor_folder_name(s) || s.chars().any(char::is_control)) {
            return Err("Use one unambiguous project PNG up to 4 MiB outside editor folders".into());
        }
        Ok(relative.into())
    }

    pub(super) fn packet(&self, scene: &Scene, control: &BuildControl) -> Result<Vec<u8>, String> {
        if !validate(scene)?.iter().eq(self.textures.keys()) { return Err("Sprite snapshot changed".into()); }
        self.pack(&self.textures, scene,control)
    }

    pub(super) fn with_samplers(&self, scene: &Scene, ids: &[String], control: &BuildControl) -> Result<Vec<u8>, String> {
        if !validate(scene)?.iter().eq(self.textures.keys()) { return Err("Sprite snapshot changed".into()); }
        let mut textures = self.textures.clone();
        for id in ids {
            textures.insert(id.clone(), Self::relative_path(self.root.parent().ok_or("Missing project root")?,id, &self.candidates)?);
        }
        if textures.len() > MAX_TEXTURES { return Err("Material exceeds Camera texture budget".into()); }
        self.pack(&textures,scene,control)
    }

    fn pack(&self, textures: &BTreeMap<String, String>,scene:&Scene, control: &BuildControl) -> Result<Vec<u8>, String> {
        let mut packet = Vec::new();
        let index=super::asset_identity::Index::load(self.root.parent().ok_or("Missing project root")?)?;
        for (uuid, relative) in textures {
            control.checkpoint()?;
            if index.resolve(&format!("db://assets/{relative}"))?!=*uuid{return Err("Sprite asset identity changed after capture".into())}
            let image = self.decode(relative)?;
            for (&id,insets) in &scene.runtime_ui.slices{if scene.node(id).and_then(|n|n.component("cc.Sprite")).and_then(|c|c.get("spriteFrame"))==Some(&Value::Asset(Some(uuid.clone()))){insets.validate(image.width(),image.height())?;}}
            for (&id,atlas) in &scene.runtime_ui.flipbooks{if scene.node(id).and_then(|n|n.component("cc.Sprite")).and_then(|c|c.get("spriteFrame"))==Some(&Value::Asset(Some(uuid.clone()))){atlas.validate(image.width(),image.height())?;}}
            if packet.len() + 44 + image.as_raw().len() > MAX_PACKET {
                return Err("Decoded Sprite packet exceeds 16 MiB".into());
            }
            packet.extend_from_slice(uuid.as_bytes());
            packet.extend(image.width().to_be_bytes());
            packet.extend(image.height().to_be_bytes());
            packet.extend_from_slice(image.as_raw());
        }
        index.verify_current()?;
        Ok(packet)
    }

    fn decode(&self, relative: &str) -> Result<image::RgbaImage, String> {
        let mut path = self.root.clone();
        for name in relative.split('/') {
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir())
                || path.join(EDITOR_ONLY_MARKER).try_exists().map_err(|e| e.to_string())? {
                return Err("Sprite must stay inside plain runtime asset directories".into());
            }
            path.push(name);
        }
        let bytes = read_plain(&path, MAX_PNG)?;
        let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(32 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode().map_err(|_| "Invalid Sprite PNG or dimensions over 1024")?.into_rgba8();
        Ok(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;

    fn sample() -> (Scene, AssetInfo) {
        let scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-sprite.scene")).unwrap();
        let url = "db://assets/signal.png";
        let info = AssetInfo {
            uuid: uuid_for_url(url), url: url.into(), name: "signal.png".into(), asset_type: "texture".into(),
            is_dir: false, size: 0, children: vec![], sub_type: None, editor_only: false,
        };
        (scene, info)
    }

    #[test]
    fn png_is_bounded_and_cannot_follow_editor_only_changes() {
        let (scene, info) = sample();
        let root = RunDirectory::create().unwrap();
        let assets = root.0.join("assets");
        fs::create_dir(&assets).unwrap();
        let path = assets.join("signal.png");
        let source = SpriteSource::resolve(&scene, &root.0, &[info.clone()]).unwrap();
        assert!(source.packet(&scene, &BuildControl::default()).is_err());
        fs::write(&path, b"invalid").unwrap();
        assert!(source.packet(&scene, &BuildControl::default()).is_err());
        image::RgbaImage::new(1025, 1).save(&path).unwrap();
        assert!(source.packet(&scene, &BuildControl::default()).is_err());
        fs::write(&path, include_bytes!("../../sample-project/assets/signal.png")).unwrap();
        let packet = source.packet(&scene, &BuildControl::default()).unwrap();
        assert_eq!(&packet[..36], info.uuid.as_bytes());
        assert_eq!(&packet[36..44], &[0, 0, 0, 32, 0, 0, 0, 32]);
        assert_eq!(packet.len(), 44 + 32 * 32 * 4);
        fs::write(assets.join(EDITOR_ONLY_MARKER), "").unwrap();
        assert!(source.packet(&scene, &BuildControl::default()).is_err());
    }

    #[test]
    fn reject_ambiguous_texture_and_invalid_sprite() {
        let (mut scene, mut info) = sample();
        let root = Path::new("project");
        assert!(SpriteSource::resolve(&scene, root, &[]).is_err());
        assert!(SpriteSource::resolve(&scene, root, &[info.clone(), info.clone()]).is_err());
        info.editor_only = true;
        assert!(SpriteSource::resolve(&scene, root, &[info]).is_err());
        let id = scene.nodes().find(|n| n.component("cc.Sprite").is_some()).unwrap().id;
        let sprite = scene.node_mut(id).unwrap().components.iter_mut().find(|c| c.type_id == "cc.Sprite").unwrap();
        sprite.props.insert("type".into(), Value::Enum(1));
        assert!(validate(&scene).is_err());
    }

    #[test]
    fn prism_material_shares_panel_with_sprites_and_adds_one_png() {
        let scene: Scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-prism.scene")).unwrap();
        let (_, signal) = sample();
        let assets = ["signal.png", "panel.png", "prism.png"].map(|name| {
            let mut asset = signal.clone();
            asset.url = format!("db://assets/{name}");
            asset.uuid = uuid_for_url(&asset.url);
            asset.name = name.into();
            asset
        });
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
        let source = SpriteSource::resolve(&scene, &root, &assets).unwrap();
        let control = BuildControl::default();
        let base = source.packet(&scene, &control).unwrap();
        let doc = crate::domain::material::Material::parse(include_str!("../../sample-project/assets/prism.mtl")).unwrap();
        let mut ids = doc.texture_ids(1).unwrap();
        let packet = source.with_samplers(&scene, &ids, &control).unwrap();
        assert_eq!(packet.len(), base.len() + 44 + 2 * 2 * 4);
        ids.push(assets[2].uuid.clone());
        assert_eq!(source.with_samplers(&scene, &ids, &control).unwrap(), packet);
        ids.push("missing".into());
        assert!(source.with_samplers(&scene, &ids, &control).is_err());
    }

    #[test]
    fn four_sprites_pack_two_sorted_textures_and_reject_a_changed_dependency() {
        let mut scene: Scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-sprite-layers.scene")).unwrap();
        let (_, signal) = sample();
        let mut panel = signal.clone();
        panel.url = "db://assets/panel.png".into();
        panel.uuid = uuid_for_url(&panel.url);
        let root = RunDirectory::create().unwrap();
        let assets = root.0.join("assets");
        fs::create_dir(&assets).unwrap();
        fs::write(assets.join("signal.png"), include_bytes!("../../sample-project/assets/signal.png")).unwrap();
        fs::write(assets.join("panel.png"), include_bytes!("../../sample-project/assets/panel.png")).unwrap();
        let source = SpriteSource::resolve(&scene, &root.0, &[signal.clone(), panel.clone()]).unwrap();
        let control = BuildControl::default();
        let packet = source.packet(&scene, &control).unwrap();
        let second = 44 + 16 * 16 * 4;
        assert_eq!(packet.len(), second + 44 + 32 * 32 * 4);
        assert_eq!(&packet[..36], panel.uuid.as_bytes());
        assert_eq!(&packet[second..second+36], signal.uuid.as_bytes());
        let id = scene.nodes().find(|n| n.name == "Signal").unwrap().id;
        let owner = scene.node_mut(id).unwrap();
        owner.components[1].props.insert("spriteFrame".into(), Value::Asset(Some(panel.uuid)));
        assert!(source.packet(&scene, &control).is_err());
        scene.node_mut(id).unwrap().components[2].props.insert("sortingOrder".into(), Value::Int(32768));
        assert!(validate(&scene).is_err());
    }
}

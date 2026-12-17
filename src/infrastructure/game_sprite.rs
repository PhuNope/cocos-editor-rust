//! One explicit full-image SpriteFrame dependency for a private game stage.
//! Resolve identity in memory. Only the worker opens and decodes project data.
use std::{fs, io::Cursor, path::{Path, PathBuf}};
use crate::domain::{Scene, Value, asset::{AssetInfo, EDITOR_ONLY_MARKER, is_editor_folder_name, uuid_for_url}};
use super::{scene_export::registry::{AssetMapping, ProjectRegistry}, web_compilation::read_plain};

const MAX_PNG: u64 = 4 * 1024 * 1024;
const MAX_SIDE: u32 = 1024;

pub(super) fn validate(scene: &Scene) -> Result<&str, String> {
    let mut sprites = scene.nodes().filter(|node| node.component("cc.Sprite").is_some());
    let node = sprites.next().ok_or("Missing Sprite")?;
    if sprites.next().is_some() || node.parent != Some(scene.root) || !node.active
        || node.components.len() != 2 || node.components.iter().any(|c| !c.enabled)
        || scene.nodes().any(|n| n.id != node.id && n.component("cc.UITransform").is_some()) {
        return Err("Use one active root child with only UITransform and Sprite".into());
    }
    let ui = node.component("cc.UITransform").ok_or("Sprite needs UITransform")?;
    let sprite = node.component("cc.Sprite").unwrap();
    if !matches!(ui.get("contentSize"), Some(Value::Vec2(v))
        if [v.x, v.y].iter().all(|n| n.is_finite() && *n > 0. && *n <= 4096.))
        || !matches!(ui.get("anchorPoint"), Some(Value::Vec2(v))
            if (0. ..=1.).contains(&v.x) && (0. ..=1.).contains(&v.y)) {
        return Err("Sprite needs a positive size up to 4096 and an anchor in 0..1".into());
    }
    if !matches!(sprite.get("type"), Some(Value::Enum(0)))
        || !matches!(sprite.get("sizeMode"), Some(Value::Enum(0)))
        || !matches!(sprite.get("color"), Some(Value::Color(_)))
        || !matches!(sprite.get("grayscale"), None | Some(Value::Bool(false))) {
        return Err("Sprite V2 requires SIMPLE, CUSTOM size, tint and no grayscale".into());
    }
    let camera = scene.nodes().find_map(|n| n.component("cc.Camera")).ok_or("Missing Camera")?;
    if !matches!(camera.get("visibility"), Some(Value::Int(mask)) if *mask & node.layer != 0) {
        return Err("Camera visibility excludes the Sprite layer".into());
    }
    match sprite.get("spriteFrame") {
        Some(Value::Asset(Some(id))) if !id.is_empty() => Ok(id),
        _ => Err("Assign a PNG texture to Sprite Frame".into()),
    }
}

pub(crate) fn registry(uuid: &str) -> ProjectRegistry {
    let mut assets = ProjectRegistry::default();
    assets.assets.insert(uuid.to_owned(), AssetMapping {
        runtime_uuid: uuid.to_owned(), asset_class: "cc.SpriteFrame".into(),
    });
    assets.restrict_assets([uuid.to_owned()].into_iter().collect());
    assets
}

#[derive(Clone)]
pub(super) struct SpriteSource {
    root: PathBuf,
    relative: String,
    uuid: String,
}

impl SpriteSource {
    pub(super) fn resolve(scene: &Scene, root: &Path, assets: &[AssetInfo]) -> Result<Self, String> {
        let id = validate(scene)?;
        let mut matches = assets.iter().filter(|a| a.uuid == id);
        let info = matches.next().ok_or("Sprite Frame texture is missing from Assets")?;
        let relative = info.url.strip_prefix("db://assets/").ok_or("Invalid Sprite URL")?;
        if matches.next().is_some() || info.asset_type != "texture" || info.editor_only
            || info.is_dir || uuid_for_url(&info.url) != id || info.size > MAX_PNG
            || !relative.to_ascii_lowercase().ends_with(".png")
            || relative.split('/').any(|s| s.is_empty() || s.starts_with('.') || s.contains([':', '\\'])
                || is_editor_folder_name(s) || s.chars().any(char::is_control)) {
            return Err("Use one unambiguous project PNG up to 4 MiB outside editor folders".into());
        }
        Ok(Self { root: root.join("assets"), relative: relative.into(), uuid: id.into() })
    }

    pub(super) fn packet(&self, scene: &Scene) -> Result<Vec<u8>, String> {
        if validate(scene)? != self.uuid { return Err("Sprite snapshot changed".into()); }
        let mut path = self.root.clone();
        for name in self.relative.split('/') {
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
        let mut packet = self.uuid.as_bytes().to_vec();
        packet.extend(image.width().to_be_bytes());
        packet.extend(image.height().to_be_bytes());
        packet.extend_from_slice(image.as_raw());
        Ok(packet)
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
        assert!(source.packet(&scene).is_err());
        fs::write(&path, b"invalid").unwrap();
        assert!(source.packet(&scene).is_err());
        image::RgbaImage::new(1025, 1).save(&path).unwrap();
        assert!(source.packet(&scene).is_err());
        fs::write(&path, include_bytes!("../../sample-project/assets/signal.png")).unwrap();
        let packet = source.packet(&scene).unwrap();
        assert_eq!(&packet[..36], info.uuid.as_bytes());
        assert_eq!(&packet[36..44], &[0, 0, 0, 32, 0, 0, 0, 32]);
        assert_eq!(packet.len(), 44 + 32 * 32 * 4);
        fs::write(assets.join(EDITOR_ONLY_MARKER), "").unwrap();
        assert!(source.packet(&scene).is_err());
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
}

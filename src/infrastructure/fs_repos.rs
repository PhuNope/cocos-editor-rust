//! File-system implementations of the application ports.
//! The project layout follows the original: `<project>/assets/...` addressed as `db://assets/...`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::application::ports::{AssetRepository, SceneRepository, SceneRevision};
use crate::domain::Scene;
use crate::domain::asset::{AssetInfo, AssetTypeTable, uuid_for_url};

const DB_PREFIX: &str = "db://assets";

#[derive(Clone)]
pub struct ProjectPaths {
    pub root: PathBuf,
}

impl ProjectPaths {
    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }

    /// `db://assets/a/b.png` -> `<root>/assets/a/b.png`, refusing anything that leaves the folder.
    pub fn to_path(&self, url: &str) -> Result<PathBuf, String> {
        let rel = url.strip_prefix(DB_PREFIX).ok_or_else(|| format!("not an asset url: {url}"))?;
        let rel = rel.trim_start_matches('/');
        if rel.split('/').any(|seg| seg == ".." || seg.contains(':') || seg.contains('\\')) {
            return Err(format!("invalid asset url: {url}"));
        }
        Ok(if rel.is_empty() { self.assets_dir() } else { self.assets_dir().join(rel) })
    }

    pub fn to_url(&self, path: &Path) -> String {
        let rel = path.strip_prefix(self.assets_dir()).unwrap_or(path);
        let s = rel.to_string_lossy().replace('\\', "/");
        if s.is_empty() { DB_PREFIX.to_owned() } else { format!("{DB_PREFIX}/{s}") }
    }
}

pub struct FsSceneRepository {
    pub paths: ProjectPaths,
}

impl SceneRepository for FsSceneRepository {
    fn load(&self,url:&str)->Result<Scene,String>{self.load_versioned(url).map(|(scene,_)|scene)}

    fn load_versioned(&self,url:&str)->Result<(Scene,SceneRevision),String>{
        use super::atomic_scene_file::{read_bounded,MAX_SCENE_BYTES};
        let bytes=read_bounded(&self.paths.to_path(url)?,MAX_SCENE_BYTES)?.ok_or("Scene file is missing")?;
        let scene:Scene=serde_json::from_slice(&bytes).map_err(|e|format!("not a scene file ({e})"))?;
        scene.validate_loaded_graph()?;
        Ok((scene,SceneRevision::of_bytes(&bytes)))
    }

    fn revision(&self,url:&str)->Result<Option<SceneRevision>,String>{
        super::atomic_scene_file::revision(&self.paths.to_path(url)?)
    }

    fn save(&self,url:&str,scene:&Scene)->Result<(),String>{
        let bytes=scene_bytes(scene)?;
        super::atomic_scene_file::publish(&self.paths.to_path(url)?,&bytes,false,||Ok(()))
    }

    fn save_checked(&self,url:&str,scene:&Scene,expected:SceneRevision)->Result<SceneRevision,String>{
        let path=self.paths.to_path(url)?;
        let bytes=scene_bytes(scene)?;
        super::atomic_scene_file::publish(&path,&bytes,false,||{
            if super::atomic_scene_file::revision(&path)?!=Some(expected) {
                return Err("Scene changed or disappeared on disk; review in Scene Safety".into());
            }
            Ok(())
        })?;
        Ok(SceneRevision::of_bytes(&bytes))
    }

    fn save_new(&self,url:&str,scene:&Scene)->Result<(),String>{
        self.save_new_versioned(url,scene).map(|_|())
    }

    fn save_new_versioned(&self,url:&str,scene:&Scene)->Result<SceneRevision,String>{
        let bytes=scene_bytes(scene)?;
        super::atomic_scene_file::publish(&self.paths.to_path(url)?,&bytes,true,||Ok(()))?;
        Ok(SceneRevision::of_bytes(&bytes))
    }
}

fn scene_bytes(scene:&Scene)->Result<Vec<u8>,String>{
    let bytes=serde_json::to_vec_pretty(scene).map_err(|e|e.to_string())?;
    if bytes.len()>super::atomic_scene_file::MAX_SCENE_BYTES{return Err("Scene exceeds size limit".into());}
    Ok(bytes)
}

pub struct FsAssetRepository {
    pub paths: ProjectPaths,
    pub types: AssetTypeTable,
    pub max_entries: usize,
}

impl FsAssetRepository {
    fn walk(&self, dir: &Path, out: &mut Vec<AssetInfo>, editor_only: bool) -> Vec<String> {
        let mut entries: Vec<_> = match fs::read_dir(dir) {
            Ok(r) => r.filter_map(Result::ok).collect(),
            Err(_) => return Vec::new(),
        };
        entries.sort_by_key(|e| (!e.path().is_dir(), e.file_name().to_string_lossy().to_lowercase()));
        let mut urls = Vec::new();
        for e in entries {
            if out.len() >= self.max_entries {
                break;
            }
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.ends_with(".meta") || name.ends_with(".tmp") {
                continue;
            }
            let url = self.paths.to_url(&path);
            let is_dir = path.is_dir();
            let asset_type = if is_dir {
                "folder".to_owned()
            } else {
                let ext = path.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                self.types.type_for_extension(&ext).to_owned()
            };
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            let idx = out.len();
            let sub_type = if asset_type == "scriptable" { scriptable_type(&path) } else { None };
            let editor_only = editor_only
                || (is_dir && (crate::domain::asset::is_editor_folder_name(&name) || path.join(crate::domain::asset::EDITOR_ONLY_MARKER).exists()));
            out.push(AssetInfo { uuid: uuid_for_url(&url), url: url.clone(), name, asset_type, is_dir, size, children: Vec::new(), sub_type, editor_only });
            if is_dir {
                let kids = self.walk(&path, out, editor_only);
                out[idx].children = kids;
            }
            urls.push(url);
        }
        urls
    }
}

impl AssetRepository for FsAssetRepository {
    fn scan(&self) -> Result<Vec<AssetInfo>, String> {
        let root = self.paths.assets_dir();
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let mut out = vec![AssetInfo {
            uuid: uuid_for_url(DB_PREFIX),
            url: DB_PREFIX.to_owned(),
            name: "assets".into(),
            asset_type: "folder".into(),
            is_dir: true,
            size: 0,
            children: Vec::new(),
            sub_type: None,
            editor_only: false,
        }];
        let kids = self.walk(&root, &mut out, false);
        out[0].children = kids;
        Ok(out)
    }

    fn create_folder(&self, parent_url: &str, name: &str) -> Result<String, String> {
        let p = self.paths.to_path(parent_url)?.join(sanitize(name)?);
        fs::create_dir_all(&p).map_err(|e| e.to_string())?;
        Ok(self.paths.to_url(&p))
    }

    fn create_file(&self, parent_url: &str, name: &str, contents: &[u8]) -> Result<String, String> {
        let p = self.paths.to_path(parent_url)?.join(sanitize(name)?);
        if p.exists() {
            return Err(format!("{} already exists", self.paths.to_url(&p)));
        }
        fs::write(&p, contents).map_err(|e| e.to_string())?;
        Ok(self.paths.to_url(&p))
    }

    fn delete(&self, url: &str) -> Result<(), String> {
        let p = self.paths.to_path(url)?;
        if p == self.paths.assets_dir() {
            return Err("the assets folder itself can't be deleted".into());
        }
        if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) }.map_err(|e| e.to_string())
    }

    fn rename(&self, url: &str, new_name: &str) -> Result<String, String> {
        let p = self.paths.to_path(url)?;
        let to = p.with_file_name(sanitize(new_name)?);
        if to.exists() {
            return Err(format!("{} already exists", self.paths.to_url(&to)));
        }
        fs::rename(&p, &to).map_err(|e| e.to_string())?;
        Ok(self.paths.to_url(&to))
    }

    fn read_text(&self, url: &str) -> Result<String, String> {
        let p = self.paths.to_path(url)?;
        let meta = fs::metadata(&p).map_err(|e| e.to_string())?;
        if meta.len() > 512 * 1024 {
            return Err("file too large to preview".into());
        }
        fs::read_to_string(p).map_err(|e| e.to_string())
    }

    fn read_mesh_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let relative = url.strip_prefix("db://assets/").ok_or("Invalid mesh asset URL")?;
        if !relative.to_ascii_lowercase().ends_with(".mesh") { return Err("Expected .mesh asset".into()); }
        let path = super::shader_catalog::resolve_file(&self.paths.assets_dir(), relative)?;
        super::web_compilation::read_plain(&path, crate::domain::static_mesh::MESH_LIMIT)
    }

    fn modified(&self, url: &str) -> Option<u64> {
        let m = fs::metadata(self.paths.to_path(url).ok()?).ok()?;
        m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
    }

    fn write_text(&self, url: &str, text: &str) -> Result<(), String> {
        let p = self.paths.to_path(url)?;
        let tmp = p.with_extension("tmp");
        fs::write(&tmp, text).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &p).map_err(|e| e.to_string())
    }

    fn write_text_checked(&self,url:&str,expected:&str,text:&str)->Result<(),String>{
        use super::atomic_scene_file::{publish,read_bounded};
        const LIMIT:usize=512*1024;
        if text.len()>LIMIT {return Err("Prefab exceeds authoring text limit".into());}
        let path=self.paths.to_path(url)?;
        publish(&path,text.as_bytes(),false,||{
            if read_bounded(&path,LIMIT)?.as_deref()!=Some(expected.as_bytes()) {
                return Err("Prefab changed or disappeared on disk; reopen before saving".into());
            }
            Ok(())
        })
    }

    fn root_label(&self) -> String {
        self.paths.root.display().to_string()
    }

    fn absolute_path(&self, url: &str) -> Option<PathBuf> {
        self.paths.to_path(url).ok()
    }
}

/// The `__type__` of a ScriptableObject file, read from its JSON.
fn scriptable_type(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let j: serde_json::Value = serde_json::from_str(&text).ok()?;
    j.get("__type__")?.as_str().map(str::to_owned)
}

fn sanitize(name: &str) -> Result<&str, String> {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." || n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        Err(format!("'{name}' is not a valid file name"))
    } else {
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_cannot_escape() {
        let p = ProjectPaths { root: PathBuf::from("/tmp/proj") };
        assert!(p.to_path("db://assets/../secret").is_err());
        assert!(p.to_path("db://assets/a/b.png").is_ok());
    }
}

/// Settings files: per user in `%APPDATA%/cocos-editor-rs/` (or `~/.config/cocos-editor-rs/`),
/// project settings in `<project>/settings/project.json`.
pub struct FsSettingsStore {
    pub user_dir: PathBuf,
    pub project: ProjectPaths,
}

impl FsSettingsStore {
    pub fn new(project: ProjectPaths) -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| project.root.join(".user"));
        Self { user_dir: base.join("cocos-editor-rs"), project }
    }

    fn path(&self, scope: crate::application::settings::SettingsScope) -> PathBuf {
        use crate::application::settings::SettingsScope as S;
        match scope {
            S::Preferences => self.user_dir.join("preferences.json"),
            S::Shortcuts => self.user_dir.join("shortcuts.json"),
            S::Layout => self.user_dir.join("layout.json"),
            S::RecentAssets => {
                use sha2::{Digest,Sha256};
                let root=self.project.root.canonicalize().unwrap_or_else(|_| self.project.root.clone());
                let digest=Sha256::digest(root.to_string_lossy().as_bytes());
                self.user_dir.join("recent-assets").join(format!("{digest:x}.json"))
            }
            S::Project => self.project.root.join("settings").join("project.json"),
        }
    }
}

impl crate::application::ports::SettingsStore for FsSettingsStore {
    fn load(&self, scope: crate::application::settings::SettingsScope) -> Option<serde_json::Value> {
        let path=self.path(scope);
        if scope==crate::application::settings::SettingsScope::RecentAssets
            && fs::metadata(&path).ok()?.len()>64*1024 {return None;}
        let text = fs::read_to_string(path).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn save(&self, scope: crate::application::settings::SettingsScope, value: &serde_json::Value) -> Result<(), String> {
        let p = self.path(scope);
        if let Some(d) = p.parent() {
            fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = p.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(value).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &p).map_err(|e| e.to_string())
    }

    fn location(&self, scope: crate::application::settings::SettingsScope) -> String {
        self.path(scope).display().to_string()
    }
}

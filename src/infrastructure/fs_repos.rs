//! File-system implementations of the application ports.
//! The project layout follows the original: `<project>/assets/...` addressed as `db://assets/...`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::application::ports::{AssetRepository, SceneRepository, SceneRevision};
use crate::domain::Scene;
use crate::domain::asset::{AssetInfo, AssetTypeTable, uuid_for_url};
use super::asset_identity::{self,Index};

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
        let rel = if url==DB_PREFIX{""}else{url.strip_prefix("db://assets/").ok_or_else(||format!("not an asset url: {url}"))?};
        if !rel.is_empty()&&rel.split('/').any(|seg| seg.is_empty()||seg=="."||seg==".."||seg.contains(':')||seg.contains('\\')||seg.chars().any(char::is_control)) {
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
        let target=self.paths.to_path(url)?;
        let mut index=Index::load(&self.paths.root)?;
        let registered=index.register_created(url,false)?;
        super::atomic_scene_file::publish(&target,&bytes,true,||Ok(()))?;
        if registered{index.save().map_err(|e|format!("Scene created but metadata registration failed; repair Asset Identity: {e}"))?;}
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
    fn walk(&self, dir:&Path,out:&mut Vec<AssetInfo>,editor_only:bool,depth:usize)->Result<Vec<String>,String>{
        if depth>64{return Err("Asset directory depth exceeds 64".into())}
        let mut entries=fs::read_dir(dir).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        entries.sort_by_key(|e| (!e.file_type().map(|t|t.is_dir()).unwrap_or(false), e.file_name().to_string_lossy().to_lowercase()));
        let mut urls=Vec::new();
        for e in entries{
            let path=e.path();
            let name=e.file_name().into_string().map_err(|_|"Non-UTF-8 asset name")?;
            if name.starts_with('.')||name.to_ascii_lowercase().ends_with(".meta")||name.to_ascii_lowercase().ends_with(".tmp"){continue}
            if out.len()>=self.max_entries{return Err("Asset scan entry budget exceeded".into())}
            let metadata=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
            if !asset_identity::plain_asset(&metadata){return Err("Asset symlink or reparse point is not supported".into())}
            let url=self.paths.to_url(&path);
            let is_dir=metadata.is_dir();
            if !is_dir&&!metadata.is_file(){return Err("Expected regular asset file or directory".into())}
            let asset_type = if is_dir {
                "folder".to_owned()
            } else {
                let ext = path.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                self.types.type_for_extension(&ext).to_owned()
            };
            let size = metadata.len();
            let idx = out.len();
            let sub_type = if asset_type == "scriptable" { scriptable_type(&path) } else { None };
            let editor_only = editor_only
                || (is_dir && (crate::domain::asset::is_editor_folder_name(&name) || path.join(crate::domain::asset::EDITOR_ONLY_MARKER).exists()));
            out.push(AssetInfo { uuid: uuid_for_url(&url), url: url.clone(), name, asset_type, is_dir, size, children: Vec::new(), sub_type, editor_only });
            if is_dir {
                let kids = self.walk(&path, out, editor_only,depth+1)?;
                out[idx].children = kids;
            }
            urls.push(url);
        }
        Ok(urls)
    }
    fn inventory(&self)->Result<Vec<AssetInfo>,String>{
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
        asset_identity::plain_path(&self.paths,DB_PREFIX)?;
        let kids = self.walk(&root, &mut out, false,0)?;
        out[0].children = kids;
        Ok(out)
    }
    fn transfer(&self,url:&str,folder:&str,name:&str)->Result<String,String>{
        if url==DB_PREFIX{return Err("Assets root cannot be moved".into())}
        let name=sanitize(name)?;
        if name.starts_with('.')||name.ends_with('.')||name.to_ascii_lowercase().ends_with(".meta")||name.to_ascii_lowercase().ends_with(".tmp"){return Err("Reserved asset name".into())}
        let from=asset_identity::plain_path(&self.paths,url)?;
        let parent=asset_identity::plain_path(&self.paths,folder)?;
        if !parent.is_dir(){return Err("Destination must be a folder".into())}
        let to=parent.join(name);
        let dest=self.paths.to_url(&to);
        if dest==url{return Ok(dest)}
        if to.starts_with(&from){return Err("Cannot move a folder into itself".into())}
        if to.try_exists().map_err(|e|e.to_string())?{return Err("Destination already exists".into())}
        let mut assets=self.inventory()?;
        let mut index=Index::load(&self.paths.root)?;
        index.apply(&mut assets)?;
        index.register_all(&assets)?;
        index.remap_prefix(url,&dest)?;
        let from_meta=adjacent_meta(&from);let to_meta=adjacent_meta(&to);
        let move_meta=match fs::symlink_metadata(&from_meta){
            Ok(m) if m.is_file()&&asset_identity::plain_asset(&m)=>true,
            Ok(_)=>return Err("Adjacent .meta must be a regular file".into()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>false,
            Err(e)=>return Err(e.to_string()),
        };
        if to_meta.try_exists().map_err(|e|e.to_string())?{return Err("Destination .meta already exists".into())}
        move_exclusive(&from,&to)?;
        if move_meta {
            if let Err(e)=move_exclusive(&from_meta,&to_meta){
                let rollback=move_exclusive(&to,&from);
                return Err(format!("Asset .meta transfer failed: {e}; source rollback: {rollback:?}"));
            }
        }
        if let Err(e)=index.save(){
            let m=if move_meta{move_exclusive(&to_meta,&from_meta)}else{Ok(())};
            let rollback=move_exclusive(&to,&from);
            return Err(format!("Asset identity publish failed: {e}; source rollback: {rollback:?}, metadata rollback: {m:?}"));
        }
        Ok(dest)
    }
}

fn adjacent_meta(p:&Path)->PathBuf{let mut s=p.as_os_str().to_os_string();s.push(".meta");PathBuf::from(s)}
#[cfg(windows)]
fn move_exclusive(from:&Path,to:&Path)->Result<(),String>{
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let a:Vec<_>=from.as_os_str().encode_wide().chain([0]).collect();
    let b:Vec<_>=to.as_os_str().encode_wide().chain([0]).collect();
    if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),0)}==0{Err(std::io::Error::last_os_error().to_string())}else{Ok(())}
}
#[cfg(not(windows))]
fn move_exclusive(from:&Path,to:&Path)->Result<(),String>{
    if fs::symlink_metadata(to).is_ok(){return Err("Destination exists".into())}
    fs::rename(from,to).map_err(|e|e.to_string())
}

impl AssetRepository for FsAssetRepository {
    fn scan(&self)->Result<Vec<AssetInfo>,String>{
        let mut assets=self.inventory()?;
        Index::load(&self.paths.root)?.apply(&mut assets)?;
        Ok(assets)
    }
    fn identity_migrated(&self)->bool{Index::load(&self.paths.root).map(|i|i.migrated()).unwrap_or(true)}
    fn identity_for_url(&self,url:&str)->Result<String,String>{asset_identity::identity_at(&self.paths.root,url)}
    fn identity_report(&self)->Result<crate::domain::asset_identity::IdentityReport,String>{
        Ok(Index::load(&self.paths.root)?.report(&self.inventory()?))
    }
    fn migrate_identities(&self)->Result<usize,String>{
        let mut idx=Index::load(&self.paths.root)?;
        let count=idx.register_all(&self.inventory()?)?;
        if count>0||!idx.migrated(){idx.save()?;}
        Ok(count)
    }
    fn repair_identity_move(&self,old:&str,new:&str)->Result<(),String>{
        let mut idx=Index::load(&self.paths.root)?;
        idx.repair_move(&self.inventory()?,old,new)?;idx.save()
    }
    fn retire_missing_identity(&self,url:&str)->Result<(),String>{
        let mut idx=Index::load(&self.paths.root)?;idx.retire_missing(&self.inventory()?,url)?;idx.save()
    }
    fn repair_identity_collision(&self,keep:&str,change:&str)->Result<(),String>{
        let mut idx=Index::load(&self.paths.root)?;
        idx.repair_collision(&self.inventory()?,keep,change)?;idx.save()
    }
    fn move_asset(&self,url:&str,folder:&str)->Result<String,String>{
        let name=url.rsplit('/').next().ok_or("Invalid asset name")?;
        self.transfer(url,folder,name)
    }

    fn create_folder(&self, parent_url: &str, name: &str) -> Result<String, String> {
        let p=asset_identity::plain_path(&self.paths,parent_url)?.join(sanitize(name)?);
        let url=self.paths.to_url(&p);
        if p.is_dir(){return Ok(url)}
        let mut index=Index::load(&self.paths.root)?;
        let register=index.register_created(&url,true)?;
        fs::create_dir(&p).map_err(|e|e.to_string())?;
        if register{index.save().map_err(|e|format!("Folder created but metadata registration failed: {e}"))?;}
        Ok(url)
    }

    fn create_file(&self, parent_url: &str, name: &str, contents: &[u8]) -> Result<String, String> {
        let p=asset_identity::plain_path(&self.paths,parent_url)?.join(sanitize(name)?);
        let url=self.paths.to_url(&p);
        let mut index=Index::load(&self.paths.root)?;
        let register=if name.starts_with('.')||name.to_ascii_lowercase().ends_with(".meta")||name.to_ascii_lowercase().ends_with(".tmp"){false}else{index.register_created(&url,false)?};
        super::atomic_scene_file::publish(&p,contents,true,||Ok(()))?;
        if register{index.save().map_err(|e|format!("Asset created but metadata registration failed: {e}"))?;}
        Ok(url)
    }

    fn delete(&self,url:&str)->Result<(),String>{
        let p=asset_identity::plain_path(&self.paths,url)?;
        if p==self.paths.assets_dir(){return Err("the assets folder itself can't be deleted".into())}
        let mut index=Index::load(&self.paths.root)?;
        if p.is_dir(){fs::remove_dir_all(&p)}else{fs::remove_file(&p)}.map_err(|e|e.to_string())?;
        if index.migrated(){index.remove_prefix(url);index.save().map_err(|e|format!("Asset removed; identity metadata needs repair: {e}"))?;}
        Ok(())
    }
    fn rename(&self,url:&str,new_name:&str)->Result<String,String>{
        let(folder,_)=url.rsplit_once('/').ok_or("Invalid asset URL")?;
        self.transfer(url,folder,new_name)
    }

    fn read_text(&self, url: &str) -> Result<String, String> {
        let p = self.paths.to_path(url)?;
        let meta = fs::metadata(&p).map_err(|e| e.to_string())?;
        if meta.len() > 512 * 1024 {
            return Err("file too large to preview".into());
        }
        fs::read_to_string(p).map_err(|e| e.to_string())
    }

    fn read_dependency_text(&self,url:&str,limit:u64)->Result<String,String>{
        let path=asset_identity::plain_path(&self.paths,url)?;
        let bytes=super::web_compilation::read_plain(&path,limit.min(512*1024))?;
        String::from_utf8(bytes).map_err(|e|e.to_string())
    }
    fn model_dependency_uris(&self,url:&str,limit:u64)->Result<Vec<(String,u64)>,String>{
        let path=asset_identity::plain_path(&self.paths,url)?;
        let glb=url.to_ascii_lowercase().ends_with(".glb");
        if !glb&&!url.to_ascii_lowercase().ends_with(".gltf"){return Err("Unsupported model dependency format".into())}
        let bytes=super::web_compilation::read_plain(&path,limit.min(16*1024*1024))?;
        super::asset_import::model_dependency_uris(&bytes,&self.identity_for_url(url)?,glb)
    }
    fn native_effect_id(&self,url:&str)->Result<String,String>{
        if !url.to_ascii_lowercase().ends_with(".effect"){return Err("Expected Effect asset".into())}
        let path=asset_identity::plain_path(&self.paths,url)?;
        let mut meta=path.as_os_str().to_os_string();meta.push(".meta");
        let m=fs::symlink_metadata(PathBuf::from(meta)).map_err(|e|e.to_string())?;
        if !m.is_file()||!asset_identity::plain_asset(&m){return Err("Effect metadata must be a plain file".into())}
        super::shader_catalog::effect_uuid(&path)
    }
    fn read_resource_bytes(&self,url:&str,limit:u64)->Result<Vec<u8>,String>{
        let path=asset_identity::plain_path(&self.paths,url)?;
        super::web_compilation::read_plain(&path,limit.min(16*1024*1024))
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
        let path=asset_identity::plain_path(&self.paths,url)?;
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
        assert!(p.to_path("db://assets-other/secret").is_err());
        assert!(p.to_path("db://assets/a//b").is_err());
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
            S::RecentAssets | S::FavoriteAssets | S::ActionOverrides => {
                use sha2::{Digest,Sha256};
                let root=self.project.root.canonicalize().unwrap_or_else(|_| self.project.root.clone());
                let digest=Sha256::digest(root.to_string_lossy().as_bytes());
                self.user_dir.join(match scope{S::RecentAssets=>"recent-assets",S::FavoriteAssets=>"favorite-assets",_=>"action-overrides"}).join(format!("{digest:x}.json"))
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
        if scope==crate::application::settings::SettingsScope::FavoriteAssets && fs::metadata(&path).ok()?.len()>512*1024{return None;}
        if scope==crate::application::settings::SettingsScope::ActionOverrides && fs::metadata(&path).ok()?.len()>64*1024{return None;}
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

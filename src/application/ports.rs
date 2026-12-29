//! Interfaces the application needs from the outside world (Dependency Inversion).
//! The infrastructure layer implements them; tests can swap in fakes.

use crate::domain::{ComponentSchema, Scene};
use crate::domain::asset::AssetInfo;

/// Exact content revision of a scene file. Filesystem repositories hash raw
/// bytes (including formatting), not timestamps. Memory ports hash serialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SceneRevision(pub [u8;32]);
impl SceneRevision {
    pub fn of_bytes(bytes:&[u8])->Self {
        use sha2::{Digest,Sha256};
        Self(Sha256::digest(bytes).into())
    }
    pub fn of_scene(scene:&Scene)->Result<Self,String> {
        serde_json::to_vec_pretty(scene).map(|b|Self::of_bytes(&b)).map_err(|e|e.to_string())
    }
    pub fn short(&self)->String { self.0[..6].iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("") }
}

pub trait SceneRepository {
    fn load(&self, url: &str) -> Result<Scene, String>;
    fn save(&self, url: &str, scene: &Scene) -> Result<(), String>;
    fn load_versioned(&self,url:&str)->Result<(Scene,SceneRevision),String> {
        let scene=self.load(url)?;
        let revision=SceneRevision::of_scene(&scene)?;
        Ok((scene,revision))
    }
    fn revision(&self,url:&str)->Result<Option<SceneRevision>,String> {
        self.load_versioned(url).map(|(_,revision)|Some(revision))
    }
    /// Compare with the loaded revision; production FS overrides this with a
    /// post-stage recheck and returns the exact published bytes' digest.
    fn save_checked(&self,url:&str,scene:&Scene,expected:SceneRevision)->Result<SceneRevision,String> {
        if self.revision(url)?!=Some(expected) {return Err("Scene changed on disk; review in Scene Safety".into());}
        let revision=SceneRevision::of_scene(scene)?;
        self.save(url,scene)?;
        Ok(revision)
    }
    fn save_new_versioned(&self,url:&str,scene:&Scene)->Result<SceneRevision,String> {
        let revision=SceneRevision::of_scene(scene)?;
        self.save_new(url,scene)?;
        Ok(revision)
    }
    /// Publish a new scene only if destination does not exist. No overwrite.
    fn save_new(&self, _url: &str, _scene: &Scene) -> Result<(), String> {
        Err("Scene repository does not support exclusive creation".into())
    }
}

pub trait AssetRepository {
    /// Re-read the project's assets; returns every asset keyed by url order.
    fn scan(&self) -> Result<Vec<AssetInfo>, String>;
    fn create_folder(&self, parent_url: &str, name: &str) -> Result<String, String>;
    fn create_file(&self, parent_url: &str, name: &str, contents: &[u8]) -> Result<String, String>;
    fn delete(&self, url: &str) -> Result<(), String>;
    fn rename(&self, url: &str, new_name: &str) -> Result<String, String>;
    fn identity_migrated(&self)->bool{false}
    fn identity_for_url(&self,url:&str)->Result<String,String>{Ok(crate::domain::asset::uuid_for_url(url))}
    fn identity_report(&self)->Result<crate::domain::asset_identity::IdentityReport,String>{Err("Asset identity metadata is not supported".into())}
    fn migrate_identities(&self)->Result<usize,String>{Err("Asset identity metadata is not supported".into())}
    fn repair_identity_move(&self,_old:&str,_new:&str)->Result<(),String>{Err("Asset identity metadata is not supported".into())}
    fn retire_missing_identity(&self,_url:&str)->Result<(),String>{Err("Asset identity metadata is not supported".into())}
    fn repair_identity_collision(&self,_keep:&str,_change:&str)->Result<(),String>{Err("Asset identity metadata is not supported".into())}
    fn move_asset(&self,_url:&str,_folder:&str)->Result<String,String>{Err("Asset move is not supported".into())}

    fn read_text(&self, url: &str) -> Result<String, String>;
    /// Bounded read for explicit dependency audit.
    fn read_dependency_text(&self,url:&str,limit:u64)->Result<String,String>{
        let text=self.read_text(url)?;
        if text.len() as u64>limit{return Err("Dependency source exceeds byte limit".into())}
        Ok(text)
    }
    fn model_dependency_uris(&self,_url:&str,_limit:u64)->Result<Vec<(String,u64)>,String>{Err("Model dependency catalog unavailable".into())}
    fn native_effect_id(&self,_url:&str)->Result<String,String>{Err("Native Effect metadata unavailable".into())}
    /// Bounded raw indexed mesh data for authoring; filesystem implementations
    /// enforce the same plain-file contract as managed game staging.
    fn read_resource_bytes(&self,url:&str,limit:u64)->Result<Vec<u8>,String>{
        let b=self.read_text(url)?.into_bytes();if b.len() as u64>limit{return Err("Resource exceeds copy limit".into())}Ok(b)
    }
    fn read_mesh_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let bytes = self.read_text(url)?.into_bytes();
        if bytes.len() as u64 > crate::domain::static_mesh::MESH_LIMIT {
            return Err("Triangle mesh exceeds byte limit".into());
        }
        Ok(bytes)
    }
    /// Last change time (seconds) of a file, for noticing edits made outside the editor.
    fn modified(&self, _url: &str) -> Option<u64> {
        None
    }
    /// Replace a file's contents (data assets).
    fn write_text(&self, url: &str, text: &str) -> Result<(), String>;
    /// Replace only the exact source inspected by the authoring stage.
    /// Filesystem implementation compares after staging, immediately before publish.
    fn write_text_checked(&self,url:&str,expected:&str,text:&str)->Result<(),String>{
        if self.read_text(url)?!=expected {return Err("Asset changed outside this stage".into());}
        self.write_text(url,text)
    }
    /// Root folder on disk, shown in the title bar.
    fn root_label(&self) -> String;
    /// Absolute path of an asset (for previews such as images).
    fn absolute_path(&self, url: &str) -> Option<std::path::PathBuf>;
}

/// Reads game scripts (TypeScript) and returns the component / ScriptableObject types they declare.
pub trait ScriptSchemaParser {
    fn parse(&self, source: &str, url: &str) -> Vec<ComponentSchema>;
    /// Interfaces the script declares (for `getComponent<IFoo>()` and serialization).
    fn interfaces(&self, _source: &str) -> Vec<String> {
        Vec::new()
    }
    /// Editor customisations the script declares (custom inspectors, drawers, windows, menus).
    fn editors(&self, _source: &str, _url: &str) -> Vec<ScriptEditorDecl> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptEditorKind {
    /// `@customEditor(Target)`: the Inspector of a component (Unity CustomEditor).
    ComponentEditor,
    /// `@customPropertyDrawer(Type)`: how a nested serializable type is drawn (Unity PropertyDrawer).
    PropertyDrawer,
    /// `@editorWindow('Title')`: a panel (Unity EditorWindow).
    Window,
    /// `@menuItem('Menu/Label')` on a static field of editor actions (Unity MenuItem).
    Menu,
}

/// A declarative editor customisation read from a TypeScript editor script.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptEditorDecl {
    pub kind: ScriptEditorKind,
    /// Target class (as written: identifier or string), window title, or menu path.
    pub target: String,
    /// The TypeScript class that declares it.
    pub class_name: String,
    /// The static `layout` (widgets / inspector layout) or the menu item's actions, as JSON.
    pub data: serde_json::Value,
    pub source: String,
}

/// Where settings live: per-user files for preferences, shortcuts and layout; the project
/// folder for project settings.
pub trait SettingsStore {
    fn load(&self, scope: super::settings::SettingsScope) -> Option<serde_json::Value>;
    fn save(&self, scope: super::settings::SettingsScope, value: &serde_json::Value) -> Result<(), String>;
    /// Where a scope is stored, shown to the person.
    fn location(&self, scope: super::settings::SettingsScope) -> String;
}

/// Loads a validated semantic snapshot; callers own generation/freshness policy.
pub trait SemanticMetadataSource {
    fn load(&self) -> Result<crate::domain::semantic::SemanticIndex, String>;
}

/// Detached draft. Revision identifies the entire validated source file,
/// not just its collision matrix; saving a stale draft must fail.
#[derive(Clone, Debug)]
pub struct CollisionMatrixDocument {
    pub revision: String,
    pub matrix: Option<crate::domain::physics::CollisionMatrix>,
}

pub trait CollisionMatrixStore {
    fn load(&self) -> Result<CollisionMatrixDocument, String>;
    fn save(&self, document: &CollisionMatrixDocument) -> Result<CollisionMatrixDocument, String>;
}

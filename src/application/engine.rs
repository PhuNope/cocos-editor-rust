//! The game engine (TypeScript) as the editor sees it: where it is, whether it changed since it
//! was last compiled, compiling it in the background (the original's Developer > Compile Engine),
//! and refreshing the declarations the IDE uses for API suggestions.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EngineKind {
    /// A custom engine folder (its own git repository) that can be edited and compiled.
    Custom,
    /// The engine shipped with an installed Cocos Creator (read-only, already compiled).
    Builtin,
    #[default]
    Missing,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EngineInfo {
    pub kind: EngineKind,
    pub path: Option<PathBuf>,
    pub name: String,
    pub version: String,
    /// `.d.ts` files describing the engine API.
    pub declarations: Vec<PathBuf>,
    /// The custom engine has no compiled declarations yet, so the API comes from the installed
    /// Cocos Creator's built-in engine until it is compiled.
    pub api_from_builtin: bool,
    /// The engine's sources changed since the last compile.
    pub changed: bool,
    pub fingerprint: String,
}

/// What updating the IDE files did.
#[derive(Clone, Debug, Default)]
pub struct IdeUpdate {
    pub written: Vec<PathBuf>,
    /// JetBrains settings folders whose code-insight file size limit was raised (restart the IDE).
    pub jetbrains_limit_raised: Vec<PathBuf>,
}

/// Progress of a background engine job (compile, set-up copy); shared with the Dashboard.
pub use cocos_shared::engines::EngineEvent;

pub trait EngineTools {
    /// Find the engine: the configured folder, else a sibling `engine` folder, else the
    /// installed Cocos Creator's built-in engine.
    fn locate(&self, configured: &str, creator_path: &str) -> EngineInfo;
    /// Compile a custom engine in the background (npm install when needed, then its build script).
    fn start_compile(&self, engine: &std::path::Path) -> Result<Receiver<EngineEvent>, String>;
    /// Write the project's IDE files (tsconfig, declarations) so the IDE suggests the engine API.
    /// Returns the files written.
    fn update_ide_api(&self, info: &EngineInfo, ide: &super::profile::IdeProfile) -> Result<IdeUpdate, String>;
    /// Remember the engine's current state as compiled.
    fn mark_compiled(&self, info: &EngineInfo) -> Result<(), String>;
    /// Create a custom engine folder: copy an engine's sources (without native code, packages
    /// and caches) and add the editor bridge, in the background.
    fn start_setup(&self, source: Option<&std::path::Path>, target: &std::path::Path) -> Result<Receiver<EngineEvent>, String>;
    /// Where a new custom engine goes by default (a folder beside the editor, outside its repo).
    fn default_custom_location(&self) -> PathBuf;
    /// Keep the engine features (ScriptableObject, ISerializable...) in a custom engine up to date
    /// with the editor and exported from module 'cc'. Returns what changed (empty = up to date).
    fn sync_features(&self, engine: &std::path::Path) -> Result<Vec<String>, String>;
}

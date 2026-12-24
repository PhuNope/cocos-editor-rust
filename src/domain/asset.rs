//! Assets as the editor sees them: files under the project's `assets` folder,
//! addressed by a `db://assets/...` url and a stable uuid.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssetInfo {
    pub uuid: String,
    /// `db://assets/textures/hero.png`
    pub url: String,
    pub name: String,
    /// Asset type from the data table (`texture`, `scene`, `script`, `folder`...).
    pub asset_type: String,
    pub is_dir: bool,
    pub size: u64,
    /// Urls of direct children (folders only), sorted folders first.
    pub children: Vec<String>,
    /// For ScriptableObject assets: the data type (`game.EnemyConfig`).
    #[serde(default)]
    pub sub_type: Option<String>,
    /// In an editor-only folder: used by the editor, never built into the game.
    #[serde(default)]
    pub editor_only: bool,
}

/// A folder holding this file is editor-only (Assets panel > Editor-only folder).
pub const EDITOR_ONLY_MARKER: &str = ".editor-only";

/// Folders named `editor` (any case) are editor-only, like Unity's `Editor` folders.
pub fn is_editor_folder_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("editor")
}

impl AssetInfo {
    /// Whether this asset fits a property's `asset_type` (`texture`, or `so:<type>` for data assets).
    pub fn matches(&self, wanted: Option<&str>) -> bool {
        match wanted {
            None => true,
            Some(w) => match w.strip_prefix("so:") {
                Some(t) => self.asset_type == "scriptable" && self.sub_type.as_deref() == Some(t),
                None => self.asset_type == w,
            },
        }
    }
}

/// Maps file extensions to asset types; loaded from data so new types need no code.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AssetTypeTable {
    pub types: Vec<AssetTypeDecl>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetTypeDecl {
    pub id: String,
    pub label: String,
    pub extensions: Vec<String>,
    /// Icon glyph shown in the assets panel.
    #[serde(default)]
    pub icon: String,
    /// RGB tint of the icon.
    #[serde(default)]
    pub color: Option<[u8; 3]>,
}

impl AssetTypeTable {
    pub fn type_for_extension(&self, ext: &str) -> &str {
        let ext = ext.to_ascii_lowercase();
        self.types
            .iter()
            .find(|t| t.extensions.iter().any(|e| e.eq_ignore_ascii_case(&ext)))
            .map(|t| t.id.as_str())
            .unwrap_or("unknown")
    }

    pub fn decl(&self, id: &str) -> Option<&AssetTypeDecl> {
        self.types.iter().find(|t| t.id == id)
    }
}

/// Runtime node identity shared by native scene export and viewer-layout import.
pub fn runtime_scene_node_uuid(namespace: &str, id: super::NodeId) -> String {
    uuid_for_url(&format!("{namespace}#node:{}", id.0))
}

/// Stable id derived from the url (FNV-1a), formatted like a uuid.
pub fn uuid_for_url(url: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in url.bytes() {
        h1 = (h1 ^ b as u64).wrapping_mul(0x100000001b3);
        h2 = (h2 ^ b as u64).wrapping_mul(0x1000193_0000_01b3);
    }
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        h1 >> 32,
        (h1 >> 16) & 0xffff,
        h1 & 0xffff,
        h2 >> 48,
        h2 & 0xffff_ffff_ffff
    )
}

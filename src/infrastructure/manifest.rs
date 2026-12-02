//! Extension manifest (`package.json`), shaped like the original's: `name`, `title`,
//! `panels` and `contributions` (menu, shortcuts, messages, inspector...), plus data-driven
//! additions: component schemas, node templates, asset types, simple-json panels and
//! simple-json inspectors.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::application::actions::Action;
use crate::application::templates::NodeTemplate;
use crate::domain::ComponentSchema;
use crate::domain::asset::AssetTypeDecl;
use crate::extension::model::{InspectorLayout, MenuItem, PanelDecl, ShortcutDecl};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub panels: BTreeMap<String, PanelDecl>,
    #[serde(default)]
    pub contributions: Contributions,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Contributions {
    #[serde(default)]
    pub components: Vec<ComponentSchema>,
    /// Data-asset types (ScriptableObject), declared like components.
    #[serde(default)]
    pub scriptable_objects: Vec<ComponentSchema>,
    #[serde(default)]
    pub node_templates: Vec<NodeTemplate>,
    #[serde(default)]
    pub asset_types: Vec<AssetTypeDecl>,
    #[serde(default)]
    pub menu: Vec<MenuItem>,
    #[serde(default)]
    pub shortcuts: Vec<ShortcutDecl>,
    /// Settings pages or extra sections for existing pages (`preferences`, `project-settings`).
    #[serde(default)]
    pub settings: Vec<crate::application::settings::SettingsPage>,
    /// Message name -> actions run when it arrives.
    #[serde(default)]
    pub messages: BTreeMap<String, Vec<Action>>,
    #[serde(default)]
    pub inspector: InspectorContrib,
    /// Initial values for the shared store (`store.<key>`).
    #[serde(default)]
    pub store: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InspectorContrib {
    /// Component type -> custom inspector layout.
    #[serde(default)]
    pub component: BTreeMap<String, InspectorLayout>,
    /// Asset type -> custom inspector layout.
    #[serde(default)]
    pub asset: BTreeMap<String, InspectorLayout>,
}

/// One loaded manifest with where it came from.
#[derive(Clone, Debug)]
pub struct LoadedManifest {
    pub manifest: ExtensionManifest,
    pub origin: String,
    pub builtin: bool,
}

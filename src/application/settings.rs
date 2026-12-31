//! Settings windows as data: pages (Preferences, Project Settings...) list sections and fields
//! that point into the editor profile by dotted key (`scene.grid_color`). Extensions can add
//! pages or sections; the window that shows them is generic.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsScope {
    /// Per user, all projects (Unity's Preferences).
    Preferences,
    /// Stored with the project (Unity's Project Settings).
    Project,
    /// Keyboard shortcut overrides (per user).
    Shortcuts,
    /// Window layout (per user).
    Layout,
    /// Per user and per project: recent resource identities.
    RecentAssets,
    /// Per user and project: pinned resource identities.
    FavoriteAssets,
    /// Per user and project: input action rebindings.
    ActionOverrides,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
    Bool,
    Int,
    Float,
    String,
    Color,
    Enum,
    StringList,
    LayerList,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingField {
    /// Dotted path into the profile (`scene.wheel_speed`), or `store.<key>` for extension data.
    pub key: String,
    pub kind: FieldKind,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
    /// For `enum`: allowed text values.
    #[serde(default)]
    pub options: Vec<String>,
}

impl SettingField {
    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::domain::schema::humanize(self.key.rsplit('.').next().unwrap_or(&self.key)))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsSection {
    pub title: String,
    #[serde(default)]
    pub fields: Vec<SettingField>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsPage {
    pub id: String,
    pub title: String,
    pub scope: SettingsScope,
    #[serde(default)]
    pub sections: Vec<SettingsSection>,
}

/// Read a dotted key from JSON.
pub fn get_path<'a>(root: &'a Json, key: &str) -> Option<&'a Json> {
    key.split('.').try_fold(root, |j, k| j.get(k))
}

/// Write a dotted key into JSON, creating objects on the way.
pub fn set_path(root: &mut Json, key: &str, v: Json) {
    let mut cur = root;
    let parts: Vec<&str> = key.split('.').collect();
    for (i, p) in parts.iter().enumerate() {
        if !cur.is_object() {
            *cur = Json::Object(Default::default());
        }
        let obj = cur.as_object_mut().expect("object");
        if i + 1 == parts.len() {
            obj.insert((*p).to_owned(), v);
            return;
        }
        cur = obj.entry((*p).to_owned()).or_insert(Json::Object(Default::default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_paths() {
        let mut j = serde_json::json!({ "scene": { "grid_step": 50 } });
        assert_eq!(get_path(&j, "scene.grid_step"), Some(&Json::from(50)));
        set_path(&mut j, "scene.snap.on", Json::from(true));
        assert_eq!(get_path(&j, "scene.snap.on"), Some(&Json::from(true)));
    }
}

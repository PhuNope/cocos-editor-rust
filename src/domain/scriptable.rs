//! ScriptableObject assets (like Unity's): a data file of a declared type, edited in the
//! Inspector and referenced from components. Stored as JSON: `{ "__type__": "...", "props": {...} }`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::schema::ComponentSchema;
use super::value::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScriptableAsset {
    #[serde(rename = "__type__")]
    pub type_id: String,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
}

impl ScriptableAsset {
    pub fn new(schema: &ComponentSchema) -> Self {
        Self { type_id: schema.id.clone(), props: schema.default_props() }
    }

    /// Value of a property, falling back to the schema default (fields added later still work).
    pub fn get(&self, schema: Option<&ComponentSchema>, name: &str) -> Option<Value> {
        self.props.get(name).cloned().or_else(|| schema?.property(name).map(|p| p.default_value()))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("not a ScriptableObject file ({e})"))
    }
}

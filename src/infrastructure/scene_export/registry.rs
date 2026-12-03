//! Explicit project runtime identities. No UUID or script ID guessing.
use std::collections::{BTreeMap,BTreeSet};
use serde::Deserialize;

#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct FieldRule {
    pub target: String,
    pub kind: String,
    #[serde(default)]
    pub bit: Option<u32>,
    #[serde(default)]
    pub component: Option<String>,
    #[serde(default)]
    pub asset_class: Option<String>,
    #[serde(default)]
    pub element: Option<Box<FieldRule>>,
    #[serde(default)]
    pub object_type: Option<String>,
}

#[derive(Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct ClassMapping {
    pub class_id: String,
    pub fields: BTreeMap<String,FieldRule>,
}
#[derive(Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct AssetMapping {
    pub runtime_uuid: String,
    pub asset_class: String,
}

pub trait ExportResolver {
    fn asset(&self, editor_uuid:&str, expected_class:&str)->Option<&str>;
    fn class(&self, editor_type:&str)->Option<&ClassMapping>;
}

#[derive(Default,Debug,Deserialize)]
#[serde(default)]
pub struct ProjectRegistry {
    pub assets: BTreeMap<String,AssetMapping>,
    pub classes: BTreeMap<String,ClassMapping>,
    #[serde(skip)]
    included_assets: BTreeSet<String>,
}
impl ProjectRegistry {
    pub fn restrict_assets(&mut self, included:BTreeSet<String>) {
        self.included_assets = included;
    }
}
impl ExportResolver for ProjectRegistry {
    fn asset(&self, editor_uuid:&str, expected_class:&str)->Option<&str> {
        let a=self.assets.get(editor_uuid)?;
        (self.included_assets.contains(editor_uuid) && a.asset_class==expected_class && !a.runtime_uuid.trim().is_empty())
            .then_some(a.runtime_uuid.as_str())
    }
    fn class(&self,editor_type:&str)->Option<&ClassMapping> { self.classes.get(editor_type) }
}

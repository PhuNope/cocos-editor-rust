//! Explicit project runtime identities. No UUID or script ID guessing.
use std::collections::{BTreeMap,BTreeSet};
use serde::Deserialize;
use crate::domain::semantic::SemanticIndex;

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
    fn semantic(&self)->Option<&SemanticIndex>{None}
    fn managed_asset(&self,editor_uuid:&str,expected_class:&str)->Option<(String,String)>{
        self.asset(editor_uuid,expected_class).map(|uuid|(uuid.into(),expected_class.into()))
    }
    fn scriptable_class(&self,_editor_uuid:&str)->Option<&str>{None}
}

#[derive(Default,Debug,Deserialize)]
#[serde(default)]
pub struct ProjectRegistry {
    pub assets: BTreeMap<String,AssetMapping>,
    pub classes: BTreeMap<String,ClassMapping>,
    #[serde(skip)]
    included_assets: BTreeSet<String>,
    #[serde(skip)]
    semantic:Option<SemanticIndex>,
    #[serde(skip)]
    scriptable_types:BTreeMap<String,String>,
}
impl ProjectRegistry {
    pub fn enable_managed(&mut self,index:SemanticIndex)->Result<(),String>{
        if !index.binding_ready(){return Err("Native managed export requires fresh binding-ready semantic index".into())}
        self.semantic=Some(index);Ok(())
    }
    pub fn register_native_asset(&mut self,editor_uuid:&str,class:&str)->Result<String,String>{
        if !self.included_assets.contains(editor_uuid){return Err("Native asset is not part of the build".into())}
        let entry=self.assets.entry(editor_uuid.into()).or_insert_with(||AssetMapping{runtime_uuid:editor_uuid.into(),asset_class:class.into()});
        if entry.asset_class!=class||entry.runtime_uuid.trim().is_empty(){return Err(format!("Conflicting native asset mapping for {editor_uuid}"))}
        Ok(entry.runtime_uuid.clone())
    }
    pub fn register_scriptable(&mut self,uuid:String,class:String)->Result<(),String>{
        if self.scriptable_types.insert(uuid,class).is_some(){return Err("Duplicate managed ScriptableObject UUID".into())}Ok(())
    }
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
    fn semantic(&self)->Option<&SemanticIndex>{self.semantic.as_ref()}
    fn scriptable_class(&self,editor_uuid:&str)->Option<&str>{self.scriptable_types.get(editor_uuid).map(String::as_str)}
    fn managed_asset(&self,editor_uuid:&str,expected_class:&str)->Option<(String,String)>{
        let a=self.assets.get(editor_uuid)?;
        let compatible=a.asset_class==expected_class||expected_class=="cc.Asset"&&a.asset_class!="cc.ManagedScriptableAsset"
            ||self.semantic.as_ref().is_some_and(|i|crate::domain::semantic::managed_authoring::class_assignable(i,&a.asset_class,expected_class));
        (compatible&&self.included_assets.contains(editor_uuid)&&!a.runtime_uuid.trim().is_empty()).then(||(a.runtime_uuid.clone(),a.asset_class.clone()))
    }
}

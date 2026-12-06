//! Project asset catalog input, independent of Engine subprocess and filesystem.
use std::collections::BTreeMap;
use serde::{Deserialize,Serialize};
use serde_json::Value;
use super::build::BuildControl;

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderAssetPackage {
    pub id:String,
    /// Relative to project assets; empty means all assets (single root only).
    pub asset_root:String,
    pub dependencies:Vec<String>,
    /// Optional directory relative to asset_root; include IDs are relative
    /// to this directory with the .chunk extension removed.
    pub chunk_root:Option<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderEffectPolicy {
    pub requires:Vec<String>,
    pub defaults:BTreeMap<String,Value>,
    #[serde(default)]
    pub externals:Vec<ShaderExternalProgram>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderExternalProgram {
    pub name:String,
    pub package:String,
    /// Raw GLSL program relative to the declared owner package asset root.
    pub path:String,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderCatalogOptions {
    /// Engine feature-plan v1. Engine remains authoritative for feature closure.
    pub features:Value,
    pub toolchain_sha256:String,
    pub boot:Vec<String>,
    pub on_demand:Vec<String>,
    pub packages:Vec<ShaderAssetPackage>,
    /// Explicit policy by canonical Effect .meta UUID.
    pub effects:BTreeMap<String,ShaderEffectPolicy>,
    /// Engine retained-variant records for runtime-created consumers.
    pub retained:Vec<Value>,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderCatalogAsset {
    pub package:String,
    pub id:String,
    pub url:String,
    pub kind:String,
    pub sha256:String,
}
#[derive(Debug)]
pub struct ShaderCatalogSnapshot {
    pub catalog_json:Vec<u8>,
    pub catalog_sha256:String,
    /// Sorted provenance; material ID matches the existing URL-based AssetInfo UUID.
    pub assets:Vec<ShaderCatalogAsset>,
    pub sources:BTreeMap<String,Vec<u8>>,
}
pub trait ShaderCatalogCollector:Send+Sync {
    fn collect(&self,options:&ShaderCatalogOptions,control:&BuildControl)->Result<ShaderCatalogSnapshot,String>;
}

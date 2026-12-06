//! Multi-group shader build orchestration contracts.
use std::path::PathBuf;
use serde::{Deserialize,Serialize};
use serde_json::Value;
use super::shader_discovery::ShaderPreparationMode;

/// Renderer policy is deliberately provided by a caller, not inferred
/// from shader code or a Material's name.
pub trait ShaderGroupPolicy {
    fn resolve(&self,group:&Value)->Result<ShaderPreparationMode,String>;
}
impl<F> ShaderGroupPolicy for F where F:Fn(&Value)->Result<ShaderPreparationMode,String>{
    fn resolve(&self,group:&Value)->Result<ShaderPreparationMode,String>{self(group)}
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderBatchEntry{
    pub group_key:String,
    pub bundle_sha256:String,
    pub request_sha256:String,
    pub preparation_sha256:String,
    pub manifest_sha256:String,
    pub stage_count:usize,
    pub pipeline_count:usize,
    pub artifact_count:usize,
    pub binary_bytes:u64,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderBatchIndex{
    pub version:u32,
    pub status:String,
    pub target:String,
    pub toolchain_sha256:String,
    pub catalog_sha256:String,
    pub discovery_sha256:String,
    pub discovery_fingerprint:String,
    pub build_qualified:bool,
    pub runtime_qualified:bool,
    pub batches:Vec<ShaderBatchEntry>,
    pub unique_binary_count:usize,
    pub unique_binary_bytes:u64,
    pub logical_binary_bytes:u64,
}
#[derive(Debug)]
pub struct ShaderBatchReport{
    pub out_dir:PathBuf,
    pub index_sha256:String,
    pub index:ShaderBatchIndex,
    /// Execution metrics are not included in deterministic publication identity.
    pub cache_hits:usize,
    pub cache_misses:usize,
    pub hard_linked_files:usize,
    pub copied_duplicate_files:usize,
}

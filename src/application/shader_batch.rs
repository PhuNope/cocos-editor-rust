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
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderBatchReport{
    pub out_dir:PathBuf,
    pub index_sha256:String,
    pub index:ShaderBatchIndex,
    /// Execution metrics are not included in deterministic publication identity.
    pub cache_hits:usize,
    pub cache_misses:usize,
    /// Groups whose compiled payload was reused, not compiler cache hits.
    #[serde(default)]
    pub reused_groups:usize,
    /// Subset of reused groups with freshly bound provenance.
    #[serde(default)]
    pub rebound_groups:usize,
    pub hard_linked_files:usize,
    pub copied_duplicate_files:usize,
}


/// Portable selection of a project-local shader build recipe.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaderBatchBuildOptions {
    pub recipe:String,
}
impl Default for ShaderBatchBuildOptions{
    fn default()->Self{Self{recipe:"settings/shaders/build.json".into()}}
}
impl ShaderBatchBuildOptions{
    pub fn validate(&self)->Result<(),String>{
        let s=&self.recipe;
        if s.len()>512||!s.starts_with("settings/")||!s.ends_with(".json")||s.split('/').any(|p|
            p.is_empty()||p.starts_with('.')||p.ends_with('.')||
            !p.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))){
            return Err("Use a project-relative settings/ JSON shader build recipe".into());
        }
        Ok(())
    }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderPassPolicy {
    pub effect_uuid:String,
    pub technique:usize,
    pub pass:usize,
    pub preparation:ShaderPreparationMode,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderBatchRecipe{
    pub version:u32,
    pub features:Value,
    pub boot:Vec<String>,
    pub on_demand:Vec<String>,
    pub packages:Vec<super::shader_catalog::ShaderAssetPackage>,
    pub effects:std::collections::BTreeMap<String,super::shader_catalog::ShaderEffectPolicy>,
    #[serde(default)]
    pub retained:Vec<Value>,
    /// Curated relative paths, never a host checkout path.
    #[serde(default)]
    pub engine_packages:std::collections::BTreeMap<String,Vec<String>>,
    pub policies:Vec<ShaderPassPolicy>,
}
impl ShaderBatchRecipe{
    pub fn resolver(&self)->Result<PassPolicyResolver,String>{
        if self.policies.is_empty(){return Err("Shader build requires at least one pass policy".into());}
        self.inspection_resolver()
    }
    /// Missing coverage is a diagnostic during inspection, not a reason
    /// to hide every discovered group. Malformed or duplicate rules still fail.
    pub fn inspection_resolver(&self)->Result<PassPolicyResolver,String>{
        if self.version!=1||self.features["version"].as_u64()!=Some(1)
            ||self.features["target"].as_str()!=Some("linux-vulkan")||self.policies.len()>1024{
            return Err("Invalid Linux Vulkan shader build recipe".into());
        }
        super::shader_recipe_edit::validate_recipe_variants(self)?;
        let mut rules=std::collections::BTreeMap::new();
        for rule in &self.policies{
            if !self.effects.contains_key(&rule.effect_uuid)||rule.technique>255||rule.pass>1023
                ||rules.insert((rule.effect_uuid.clone(),rule.technique,rule.pass),rule.preparation.clone()).is_some(){
                return Err("Invalid or duplicate shader pass policy".into());
            }
        }
        Ok(PassPolicyResolver(rules))
    }
}
pub struct PassPolicyResolver(std::collections::BTreeMap<(String,usize,usize),ShaderPreparationMode>);
impl ShaderGroupPolicy for PassPolicyResolver{
    fn resolve(&self,group:&Value)->Result<ShaderPreparationMode,String>{
        let uuid=group["effectUuid"].as_str().ok_or("Missing discovered Effect UUID")?;
        let technique=group["technique"].as_u64().filter(|n|*n<=255).ok_or("Invalid discovered technique")? as usize;
        let pass=group["pass"].as_u64().filter(|n|*n<=1023).ok_or("Invalid discovered pass")? as usize;
        self.0.get(&(uuid.to_owned(),technique,pass)).cloned()
            .ok_or_else(||format!("Missing shader pass policy: {uuid}, technique {technique}, pass {pass}"))
    }
}


/// Read-only projection of a verified Engine discovery report. A matched
/// policy is not a successful reflection or device qualification.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderVariantStage {
    pub plan_key:String,
    /// Engine discovery leaves an omitted source entry point null; prepare defaults to main.
    pub entry_point:Option<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderVariantConsumer {
    pub kind:String,
    pub package:String,
    pub id:String,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderVariantGroup {
    pub key:String,
    pub effect_uuid:String,
    pub technique:usize,
    pub pass:usize,
    pub owner:String,
    pub defines:std::collections::BTreeMap<String,Value>,
    pub stages:std::collections::BTreeMap<String,ShaderVariantStage>,
    pub consumers:Vec<ShaderVariantConsumer>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SkippedShaderPass {
    pub kind:String,
    pub package:String,
    pub id:String,
    pub effect_uuid:String,
    pub technique:usize,
    pub pass:usize,
    pub reason:String,
    pub r#macro:String,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderVariantRow {
    pub group:ShaderVariantGroup,
    pub effect_url:Option<String>,
    /// Only the mode is exposed here; the recipe remains authoritative.
    pub policy_mode:Option<String>,
    pub policy_error:Option<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ShaderVariantInspection {
    pub recipe:String,
    pub recipe_sha256:String,
    pub summary:super::shader_discovery::ShaderDiscoverySummary,
    pub asset_count:usize,
    pub source_count:usize,
    pub groups:Vec<ShaderVariantRow>,
    pub skipped:Vec<SkippedShaderPass>,
    pub missing_policy_count:usize,
    pub group_limit:usize,
}
impl ShaderVariantInspection {
    pub fn has_policy_coverage(&self)->bool{
        self.missing_policy_count==0&&!self.groups.is_empty()&&self.groups.len()<=self.group_limit
    }
}
impl ShaderPreparationMode {
    pub fn mode_name(&self)->&'static str{
        match self {
            Self::Reflected{..}=>"reflected",
            Self::Material{..}=>"material",
            Self::UiMask{..}=>"ui-mask",
            Self::DynamicMaterial{..}=>"dynamic-material",
            Self::DynamicUiMask{..}=>"dynamic-ui-mask",
        }
    }
}

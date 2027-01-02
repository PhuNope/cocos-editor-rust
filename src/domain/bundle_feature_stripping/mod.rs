//! BF0 immutable Engine-owned capability inventory. No build flags, saved
//! policy or enableable lazy execution is introduced before BF1–BF6.
pub mod discovery;
pub mod split;
pub mod compiled;
pub mod admission;
use serde::Deserialize;
use sha2::{Digest,Sha256};
use std::{collections::BTreeSet,sync::OnceLock};
pub const SOURCE_JSON:&str=include_str!("bf0-capabilities.json");
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Inventory{
    pub version:u32,pub status:String,pub build_qualified:bool,pub lazy_enabled:bool,pub source_sha256:String,pub fingerprint:String,
    pub toolchain:Toolchain,pub stats:Stats,pub host_features:Vec<String>,pub host_units:Vec<String>,
    pub targets:Vec<Target>,pub compiler:Vec<CompilerFeature>,pub logical:Vec<LogicalFeature>,pub modules:Vec<Module>,pub anchors:Vec<Anchor>,pub boundaries:Vec<Boundary>,
}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Toolchain{pub typescript:String,pub ccbuild:String,pub cc_config_sha256:String,pub feature_catalog_sha256:String,pub index_module_sha256:String}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Stats{pub source_files:usize,pub source_bytes:u64,pub static_edges:usize,pub type_edges:usize,pub dynamic_edges:usize,pub boot_source_files:usize,pub cycle_groups:usize,pub parse_diagnostics:usize,pub witness_counts:std::collections::BTreeMap<String,usize>}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Target{pub id:String,pub status:String,pub lazy_enabled:bool,pub tooltip:String}
#[derive(Clone,Copy,Debug,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum Capability{Resident,LazyCandidate,Unsupported}
impl Capability{
    pub fn label(self)->&'static str{match self{Self::Resident=>"Resident / boot",Self::LazyCandidate=>"Lazy candidate",Self::Unsupported=>"Unsupported"}}
    pub fn disabled_reason(self)->&'static str{match self{Self::Resident=>"Keep resident: current managed boot or static dependency closure.",Self::LazyCandidate=>"Source candidate only. BF3/BF4 must qualify split executable bytes and initialization; BF6 authoring is not available.",Self::Unsupported=>"No admitted lazy Engine adapter in the current managed WebGL2 runtime."}}
}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct CompilerFeature{
    pub id:String,pub status:Capability,pub reason:String,pub units:Vec<String>,pub dependent_modules:Vec<String>,pub dependent_assets:Vec<String>,pub override_constants:serde_json::Value,pub intrinsic_flags:serde_json::Value,pub blockers:Vec<String>,pub byte_estimate:Option<u64>,pub lazy_enabled:bool
}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct LogicalFeature{pub id:String,pub status:Capability,pub reason:String,pub compiler_features:Vec<String>,pub requires:Vec<String>,pub lazy_enabled:bool}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Module{
    pub id:String,pub entry:String,pub source_count:usize,pub boot_overlap_count:usize,pub exclusive_source_count:usize,
    pub entry_in_boot:bool,pub direct_runtime_targets:Vec<String>,pub direct_boot_targets:Vec<String>,pub all_direct_targets_in_boot:bool,
    pub static_unit_dependencies:Vec<String>,pub boot_witness_paths:Vec<BootPath>,pub closure_sha256:String,pub unresolved_static:usize,pub external_native_or_wasm:usize,pub dynamic_imports:usize,pub witness_counts:std::collections::BTreeMap<String,usize>,pub witnesses:Vec<Witness>,pub blockers:Vec<String>
}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Witness{pub path:String,pub line:usize,pub kind:String,pub scope:String,pub detail:String}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Anchor{pub label:String,pub path:String,pub line:usize,pub sha256:String}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct BootPath{pub target:String,pub path:Vec<String>}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Boundary{pub resolution:String,pub specifier:Option<String>,pub edges:usize,pub boot_edges:usize,pub locked_version:Option<String>,pub first_witness:BoundaryWitness}
#[derive(Clone,Debug,Deserialize)]
pub struct BoundaryWitness{pub path:String,pub line:usize}
fn hash_ok(v:&str)->bool{v.len()==64&&v.bytes().all(|v|v.is_ascii_digit()||matches!(v,b'a'..=b'f'))}
fn id_ok(v:&str)->bool{!v.is_empty()&&v.len()<=80&&v.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'-'|b'.'))&&!v.starts_with('.')&&!v.ends_with('.')&&!v.contains("..")}
fn keys<'a,I:IntoIterator<Item=&'a str>>(rows:I)->Result<BTreeSet<&'a str>,String>{let mut out=BTreeSet::new();for id in rows{if !id_ok(id)||!out.insert(id){return Err("BF0 invalid or duplicate feature ID".into())}}Ok(out)}
fn path_ok(p:&str)->bool{!p.is_empty()&&p.len()<=512&&!p.contains('\\')&&!p.contains(':')&&p.split('/').all(|s|!s.is_empty()&&s!="."&&s!="..")}
pub fn decode(raw:&str)->Result<Inventory,String>{
    if raw.len()>2*1024*1024{return Err("BF0 summary quota".into())}
    let mut value:serde_json::Value=serde_json::from_str(raw).map_err(|e|e.to_string())?;
    let pin=value.as_object_mut().and_then(|m|m.remove("fingerprint")).and_then(|v|v.as_str().map(str::to_owned)).ok_or("BF0 fingerprint missing")?;
    let canonical=serde_json::to_vec(&value).map_err(|e|e.to_string())?;
    if !hash_ok(&pin)||format!("{:x}",Sha256::digest(&canonical))!=pin{return Err("BF0 exact summary fingerprint mismatch".into())}
    let r:Inventory=serde_json::from_str(raw).map_err(|e|e.to_string())?;
    if r.version!=1||r.status!="source-inventory-advisory"||r.build_qualified||r.lazy_enabled||!hash_ok(&r.source_sha256)||r.fingerprint!=pin||r.toolchain.typescript!="5.8.3"||r.toolchain.ccbuild!="2.3.16"||
        ![&r.toolchain.cc_config_sha256,&r.toolchain.feature_catalog_sha256,&r.toolchain.index_module_sha256].into_iter().all(|p|hash_ok(p))||r.stats.source_files==0||r.stats.boot_source_files==0||r.stats.boot_source_files>r.stats.source_files||r.stats.source_files>10000||r.compiler.len()>128||r.logical.len()>128||r.modules.len()>128{return Err("BF0 invalid advisory header".into())}
    let targets=keys(r.targets.iter().map(|x|x.id.as_str()))?;
    let expected=["android-gles3","android-vulkan","ios-metal","linux-vulkan","macos-metal","mini-game","web-webgl2","web-webgpu","windows-vulkan"].into_iter().collect::<BTreeSet<_>>();
    if targets!=expected||r.targets.iter().any(|t|t.lazy_enabled||t.tooltip.is_empty()||t.status!=if t.id=="web-webgl2"{"audit-only"}else{"unsupported"}){return Err("BF0 target matrix must disable all lazy builds".into())}
    let cs=keys(r.compiler.iter().map(|x|x.id.as_str()))?;let ls=keys(r.logical.iter().map(|x|x.id.as_str()))?;let ms=keys(r.modules.iter().map(|x|x.id.as_str()))?;
    if r.host_features.iter().any(|id|!cs.contains(id.as_str())||!r.compiler.iter().any(|c|c.id==*id&&c.status==Capability::Resident))||r.host_units.iter().any(|id|!ms.contains(id.as_str())){return Err("BF0 boot closure mismatch".into())}
    if r.compiler.iter().any(|f|f.lazy_enabled||f.byte_estimate.is_some()||f.reason.is_empty()||f.units.iter().chain(&f.dependent_modules).any(|u|!ms.contains(u.as_str())))||
       r.logical.iter().any(|f|f.lazy_enabled||f.reason.is_empty()||f.compiler_features.iter().any(|u|!cs.contains(u.as_str()))||f.requires.iter().any(|u|!ls.contains(u.as_str())))||
       r.modules.iter().any(|m|!path_ok(&m.entry)||!hash_ok(&m.closure_sha256)||m.source_count>r.stats.source_files||m.boot_overlap_count.checked_add(m.exclusive_source_count)!=Some(m.source_count)||m.static_unit_dependencies.iter().any(|u|!ms.contains(u.as_str()))||m.boot_witness_paths.iter().any(|w|!path_ok(&w.target)||w.path.is_empty()||w.path.last()!=Some(&w.target)||w.path.iter().any(|p|!path_ok(p)))||m.witnesses.iter().any(|w|!path_ok(&w.path)||w.line==0))||
       r.anchors.iter().any(|a|!path_ok(&a.path)||!hash_ok(&a.sha256)||a.line==0)||r.boundaries.iter().any(|b|b.boot_edges>b.edges||b.edges==0||!path_ok(&b.first_witness.path)||b.first_witness.line==0){return Err("BF0 source graph/feature mapping invalid".into())}
    Ok(r)
}
pub fn embedded()->Result<&'static Inventory,&'static str>{
    static V:OnceLock<Result<Inventory,String>>=OnceLock::new();V.get_or_init(||decode(SOURCE_JSON)).as_ref().map_err(|e|e.as_str())
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn bf0_exact_engine_inventory_and_disabled_targets(){
  let r=embedded().unwrap();assert!(r.stats.source_files>100&&r.stats.static_edges>100);assert_eq!(r.targets.len(),9);
  assert!(r.compiler.iter().any(|x|x.status==Capability::Resident));assert!(r.compiler.iter().any(|x|x.status==Capability::LazyCandidate));assert!(r.compiler.iter().any(|x|x.status==Capability::Unsupported));
  assert!(r.targets.iter().all(|x|!x.lazy_enabled));let bad=SOURCE_JSON.replace("\"buildQualified\": false","\"buildQualified\": true");assert!(decode(&bad).is_err());
 }
}
pub mod addressable_admission;
pub mod signed_admission;

pub mod qualification;

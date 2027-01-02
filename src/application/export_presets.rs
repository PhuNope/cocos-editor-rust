//! GD15 project-owned export presets and bounded job history.
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap,BTreeSet},path::PathBuf};
use super::build::BuildMode;
pub const MAX_PRESETS:usize=16;
#[derive(Clone,Copy,Debug,Default,Eq,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum Target {#[default] Webgl2}
/// FC6 explicit measured baseline and per-WebGL2-preset budget policy.
/// None means no cap; zero is a real cap (e.g. native bytes must be zero).
#[derive(Clone,Debug,Default,Eq,PartialEq,Serialize,Deserialize)]
#[serde(default,deny_unknown_fields,rename_all="camelCase")]
pub struct SizeOptions{
    pub full_baseline:bool,
    pub compare_to:Option<String>,
    pub baseline_sha256:Option<String>,
    pub limits:BTreeMap<String,u64>,
    pub max_increase_bytes:BTreeMap<String,u64>,
    pub max_increase_bps:BTreeMap<String,u64>,
}
pub const SIZE_METRICS:&[&str]=&["installedBytes","rawTransferBytes","gzipTransferBytes","brotliTransferBytes","engine-js.rawBytes","gameplay-js.rawBytes","native.rawBytes","wasm.rawBytes","shader.rawBytes","texture.rawBytes","audio.rawBytes","font.rawBytes","content.rawBytes","shared-mixed.rawBytes","runtime-js.rawBytes","declarations.rawBytes","metadata.rawBytes","launcher.rawBytes","other.rawBytes"];
impl SizeOptions{
    pub fn is_default(&self)->bool{self==&Self::default()}
    pub fn validate(&self,preset:&str)->Result<(),String>{
        let valid_sha=|s:&str|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'));
        if self.compare_to.as_ref().is_some_and(|id|!slug(id)||id==preset)||self.baseline_sha256.as_ref().is_some_and(|s|!valid_sha(s)||self.compare_to.is_none())
            ||self.full_baseline&&self.compare_to.is_some()||(!self.max_increase_bytes.is_empty()||!self.max_increase_bps.is_empty())&&(self.compare_to.is_none()||self.baseline_sha256.is_none())
            ||[&self.limits,&self.max_increase_bytes,&self.max_increase_bps].into_iter().any(|m|m.len()>SIZE_METRICS.len()||m.iter().any(|(k,v)|!SIZE_METRICS.contains(&k.as_str())||*v>1024*1024*1024))
            ||self.max_increase_bps.values().any(|v|*v>100_000){
            return Err("FC6 invalid size budget or comparison; pin an exact full baseline for regression limits".into())
        }Ok(())
    }
}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id:String,
    #[serde(default)]
    pub target:Target,
    pub scene_uuid:String,
    pub mode:BuildMode,
    pub bundles:BTreeSet<String>,
    #[serde(default,skip_serializing_if="SizeOptions::is_default")]pub size:SizeOptions,
}
pub fn slug(id:&str)->bool {
    !id.is_empty()&&id.len()<=40&&id.bytes().next().is_some_and(|b|b.is_ascii_lowercase())
    &&id.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')
    &&!matches!(id,"con"|"prn"|"aux"|"nul"|"com1"|"com2"|"com3"|"com4"|"com5"|"com6"|"com7"|"com8"|"com9"|"lpt1"|"lpt2"|"lpt3"|"lpt4"|"lpt5"|"lpt6"|"lpt7"|"lpt8"|"lpt9")
}
impl Preset {
    pub fn validate(&self)->Result<(),String>{
        if !slug(&self.id)||!crate::domain::audio_mixer::uuid_valid(&self.scene_uuid)||self.bundles.len()>64
            ||self.bundles.iter().any(|s|!slug(s)||s=="editor-only"){
            return Err("Invalid export preset ID, scene UUID or bundle selection".into())
        }
        self.size.validate(&self.id)
    }
}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog{pub version:u32,pub presets:Vec<Preset>}
impl Default for Catalog{fn default()->Self{Self{version:1,presets:vec![]}}}
impl Catalog{
    pub fn validate(&self)->Result<(),String>{
        if self.version!=1||self.presets.len()>MAX_PRESETS{return Err("Unsupported export catalog version or too many presets".into())}
        let mut ids=BTreeSet::new();
        for p in &self.presets{p.validate()?;if !ids.insert(&p.id){return Err("Duplicate export preset ID".into())}}
        Ok(())
    }
}
pub struct Request {
    pub archived:Option<super::addressable_build::Intent>,
    pub feature_profile:Option<crate::domain::feature_profiles::BuildIntent>,
    pub preset:Preset,
    pub snapshot:super::build::BuildSnapshot,
    pub scene_revision:super::ports::SceneRevision,
    pub asset_types:crate::domain::asset::AssetTypeTable,
    pub bundle_config:super::asset_bundles::BundleConfig,
}
#[derive(Clone,Debug,Eq,PartialEq)]
pub enum JobState{Queued,Running,Complete,Failed,Cancelled}
#[derive(Clone,Debug)]
pub struct JobRow{pub archived:bool,pub archive:Option<super::addressable_build::Output>,pub preset:Preset,pub state:JobState,pub message:String,pub output:Option<PathBuf>,pub receipt_sha256:Option<String>,pub size_report:Option<SizeSummary>}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct ExportReport{#[serde(default)] pub archive:Option<super::addressable_build::Output>,pub preset:Preset,pub receipt_sha256:String,pub runtime_bytes:u64,pub resource_bytes:u64,pub resource_count:usize,pub total_bytes:u64,pub launch:PathBuf,#[serde(default)]pub size_report:Option<SizeSummary>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SizeCategory{pub name:String,pub files:usize,pub raw_bytes:u64,pub raw_transfer_bytes:u64,pub gzip_transfer_bytes:u64,pub brotli_transfer_bytes:u64}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SizeTotals{pub installed_bytes:u64,pub raw_transfer_bytes:u64,pub gzip_transfer_bytes:u64,pub brotli_transfer_bytes:u64}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SizeComparison{pub baseline_receipt_sha256:String,pub baseline_kind:String,pub baseline:SizeTotals,pub baseline_memory:serde_json::Value,pub deltas:BTreeMap<String,i64>,pub reusable_resource_bytes:u64,pub new_unique_resource_bytes:u64,pub changed_paths:usize,pub removed_paths:usize,pub reused_hashes:Vec<String>,pub new_hashes:Vec<String>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SizeSummary{pub totals:SizeTotals,pub categories:Vec<SizeCategory>,pub comparison:Option<SizeComparison>,pub kind:String,pub report_path:Option<PathBuf>}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rejects_invalid_and_duplicate_ids(){
        let p=Preset{id:"web-release".into(),target:Target::Webgl2,scene_uuid:"01234567-89ab-cdef-0123-456789abcdef".into(),mode:BuildMode::Release,bundles:BTreeSet::new(),size:Default::default()};
        assert!(p.validate().is_ok());
        for id in ["../web","COM1","con","", "a/b"]{let mut q=p.clone();q.id=id.into();assert!(q.validate().is_err());}
        assert!(Catalog{version:1,presets:vec![p.clone(),p]}.validate().is_err());
    }
}

/// Shared preflight and worker selection. Source bytes are not packed output
/// bytes; the worker measures actual bytes after native staging.
#[derive(Clone,Debug)]
pub struct PackPlan{pub included:BTreeSet<String>,pub assets:usize,pub source_bytes:u64,pub skipped_scripts:usize}
pub fn script_asset(a:&super::asset_bundles::BundleAsset)->bool{
    a.kind=="script"||a.url.rsplit_once('.').is_some_and(|(_,ext)|["ts","tsx","js","jsx","mjs","cjs"].iter().any(|s|ext.eq_ignore_ascii_case(s)))
}
pub fn plan_packs(report:&super::asset_bundles::BundleReport,selected:&BTreeSet<String>)->Result<PackPlan,String>{
    let bundles:std::collections::BTreeMap<_,_>=report.bundles.iter().map(|b|(b.id.as_str(),b)).collect();
    let by_url:std::collections::BTreeMap<_,_>=report.assets.iter().map(|a|(a.url.as_str(),a)).collect();
    let by_id:std::collections::BTreeMap<_,_>=report.assets.iter().map(|a|(a.uuid.as_str(),a)).collect();
    let mut included=selected.clone();
    loop{
        let before=included.len();
        for id in included.clone(){let bundle=bundles.get(id.as_str()).ok_or_else(||format!("Unknown export bundle: {id}"))?;included.extend(bundle.declared.iter().cloned());}
        if included.len()==before{break}
    }
    for issue in &report.issues{
        if included.contains(&issue.owner)||by_url.get(issue.owner.as_str()).is_some_and(|a|included.contains(&a.bundle)){
            return Err(format!("Bundle export blocked: {}: {} ({})",issue.kind,issue.owner,issue.detail))
        }
    }
    for edge in &report.edges{
        let from=by_id.get(edge.from.as_str()).ok_or("Missing bundle edge owner")?;
        let to=by_id.get(edge.to.as_str()).ok_or("Missing bundle edge target")?;
        if included.contains(&from.bundle)&&!script_asset(from)&&(!included.contains(&to.bundle)||script_asset(to)){return Err(format!("Excluded dependency: {}",to.url))}
    }
    let mut plan=PackPlan{included,assets:0,source_bytes:0,skipped_scripts:0};
    for a in report.assets.iter().filter(|a|plan.included.contains(&a.bundle)){
        if script_asset(a){plan.skipped_scripts+=1;continue}
        plan.assets+=1;plan.source_bytes=plan.source_bytes.checked_add(a.bytes).ok_or("Resource byte count overflow")?;
        if a.bytes>16*1024*1024||plan.source_bytes>128*1024*1024||plan.assets>4096{return Err("Extra resource pack exceeds file/count/128 MiB budget".into())}
    }
    Ok(plan)
}

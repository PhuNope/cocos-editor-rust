//! GD15 project-owned export presets and bounded job history.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet,path::PathBuf};
use super::build::BuildMode;
pub const MAX_PRESETS:usize=16;
#[derive(Clone,Copy,Debug,Default,Eq,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum Target {#[default] Webgl2}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id:String,
    #[serde(default)]
    pub target:Target,
    pub scene_uuid:String,
    pub mode:BuildMode,
    pub bundles:BTreeSet<String>,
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
        Ok(())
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
pub struct JobRow{pub preset:Preset,pub state:JobState,pub message:String,pub output:Option<PathBuf>,pub receipt_sha256:Option<String>}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct ExportReport{pub preset:Preset,pub receipt_sha256:String,pub runtime_bytes:u64,pub resource_bytes:u64,pub resource_count:usize,pub total_bytes:u64,pub launch:PathBuf}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rejects_invalid_and_duplicate_ids(){
        let p=Preset{id:"web-release".into(),target:Target::Webgl2,scene_uuid:"01234567-89ab-cdef-0123-456789abcdef".into(),mode:BuildMode::Release,bundles:BTreeSet::new()};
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

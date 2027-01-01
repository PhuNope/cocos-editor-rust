//! FC6 measured artifact size report via the pinned Engine's trusted Node
//! analyzer. Actual export inventory and budget checks precede publication.
use super::{digest,FileRecord,Receipt,plain_dir};
use crate::{application::{build::{BuildControl,BuildSnapshot},asset_bundles::BundleConfig,export_presets::{Preset,SizeSummary,SizeTotals,SizeCategory,SizeComparison}},domain::feature_profiles::Snapshot,
    infrastructure::{asset_identity::plain_asset,game_runtime_artifacts::VerifiedGameArtifacts,host_process::{RunDirectory,wait_controlled_checked,diagnostics,node_entry_path},atomic_scene_file}};
use serde_json::{Value as J,json};
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
const LIMIT:u64=16*1024*1024;
fn baked(path:&str)->bool{!path.starts_with("engine/")&&!path.starts_with("types/")&&!path.starts_with("resources/")&&!matches!(path,"config.json"|"fc3-receipt.json"|"fc4-plan.json"|"fc5-installed.json"|"fc6-context.json"|"resource-manifest.json"|"run-web.cmd"|"export-server.mjs")}
/// Only measurement identity, never a claim that requested quality metadata
/// is already applied by the managed runtime.
pub(super) fn comparison_settings(preset:&Preset,snapshot:&BuildSnapshot,bundles:&BundleConfig)->Result<String,String>{
    Ok(digest(&serde_json::to_vec(&(&preset.scene_uuid,&preset.mode,&preset.target,&preset.bundles,&snapshot.runtime_systems,&snapshot.audio_mixer,snapshot.design,bundles)).map_err(|e|e.to_string())?))
}
pub(super) fn context(preset:&Preset,url:&str,settings:&str,source:&str,profile:Option<&Snapshot>,artifacts:&VerifiedGameArtifacts,files:&[FileRecord])->Result<Vec<u8>,String>{
    let config:J=serde_json::from_slice(artifacts.asset("config.json").ok_or("FC6 missing verified config")?).map_err(|e|e.to_string())?;
    let (compiler,quality,rows)=if let Some(p)=profile{
        let physical:J=serde_json::from_slice(artifacts.asset("fc3-receipt.json").ok_or("FC6 missing physical receipt")?).map_err(|e|e.to_string())?;
        let mut compiler=serde_json::Map::new();
        for k in ["compilerSourceSha256","catalogFingerprint","ccConfigSha256","mappingSha256","engineToolVersion","typescriptVersion","target","architecture","distribution","mode","flags","remoteContent"]{
            compiler.insert(k.into(),physical[k].clone());
        }
        (J::Object(compiler),serde_json::to_value(&p.receipt.profile.quality).map_err(|e|e.to_string())?,serde_json::to_value(&p.receipt.rows).map_err(|e|e.to_string())?)
    }else{(J::Null,J::Null,json!([]))};
    let mut data:Vec<_>=files.iter().filter(|f|baked(&f.path)).cloned().collect();data.sort_by(|a,b|a.path.cmp(&b.path));
    let kind=if preset.size.full_baseline{"full-baseline"}else if profile.is_some(){"clipped"}else{"independent"};
    let raw=serde_json::to_vec(&json!({"version":1,"kind":kind,"target":"webgl2","sourceSha256":source,"settingsSha256":settings,
        "sceneUrl":url,"sceneUuid":preset.scene_uuid,"mode":preset.mode,"bundles":preset.bundles,
        "config":config,"baked":data,"compiler":compiler,"quality":quality,"featureRows":rows})).map_err(|e|e.to_string())?;
    if raw.len()>4*1024*1024{return Err("FC6 comparison context quota".into())}Ok(raw)
}
fn trusted(var:&str,dir:bool)->Result<PathBuf,String>{
    let path=PathBuf::from(std::env::var_os(var).ok_or_else(||format!("Configure trusted {var}"))?);
    if !path.is_absolute(){return Err(format!("Invalid trusted {var}"))}
    let m=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
    if !plain_asset(&m)||(if dir{!m.is_dir()}else{!m.is_file()}){return Err(format!("Invalid trusted {var}"))}path.canonicalize().map_err(|e|e.to_string())
}
pub(super) struct Measured{pub summary:SizeSummary,raw:Vec<u8>}
impl Measured{
    pub(super) fn save(&mut self,project:&Path,preset:&Preset,receipt_hash:&str)->Result<(),String>{
        let build=project.join("build");plain_dir(&build)?;let dir=build.join("size-reports");plain_dir(&dir)?;
        let path=dir.join(format!("{}-{receipt_hash}.json",preset.id));
        if path.exists(){
            let m=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
            if !plain_asset(&m)||!m.is_file()||m.len()>LIMIT||fs::read(&path).map_err(|e|e.to_string())?!=self.raw{return Err("FC6 report path already has different bytes; preserve it".into())}
        }else{atomic_scene_file::publish(&path,&self.raw,true,||Ok(()))?;}
        self.summary.report_path=Some(path);Ok(())
    }
}
pub(super) fn measure(project:&Path,stage:&Path,preset:&Preset,receipt:&Receipt,receipt_bytes:&[u8],control:&BuildControl)->Result<Measured,String>{
    control.checkpoint()?;let node=trusted("COCOS_MANAGED_GAME_NODE",false)?;let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?;
    let tool=engine.join("scripts/feature-clipping/size-report.mjs");
    let tool=tool.canonicalize().map_err(|e|e.to_string())?;
    if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("Invalid trusted FC6 analyzer path".into())}
    let baseline=if let Some(id)=&preset.size.compare_to{
        let path=project.join("build").join("exports").join(id);
        for d in [project.join("build"),project.join("build/exports"),path.clone()]{
            if !fs::symlink_metadata(d).is_ok_and(|m|plain_asset(&m)&&m.is_dir()){return Err("FC6 baseline archive missing; build the full baseline first".into())}
        }Some(path.canonicalize().map_err(|e|e.to_string())?)
    }else{None};
    let run=RunDirectory::create()?;let request=run.0.join("size-request.json");let stdout=run.0.join("size-report.json");let stderr=run.0.join("stderr.txt");
    fs::write(&request,serde_json::to_vec(&json!({"baseline":baseline,"baselineSha256":preset.size.baseline_sha256,"limits":preset.size.limits,"maxIncreaseBytes":preset.size.max_increase_bytes,"maxIncreaseBps":preset.size.max_increase_bps})).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let mut child=Command::new(node).arg(node_entry_path(&tool)?).arg(stage.canonicalize().map_err(|e|e.to_string())?).arg(request.canonicalize().map_err(|e|e.to_string())?).current_dir(&run.0)
        .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?)
        .spawn().map_err(|e|format!("FC6 analyzer start: {e}"))?;
    let status=wait_controlled_checked(&mut child,Some(control),Duration::from_secs(180),"FC6 measured size",||{
        if fs::metadata(&stdout).map_or(0,|m|m.len())>LIMIT||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("FC6 analyzer output quota".into())}Ok(())
    })?;
    if !status.success(){return Err(format!("FC6 publication blocked: {}",diagnostics(&stderr)))}
    let mut raw=fs::read(&stdout).map_err(|e|e.to_string())?;
    if raw.len() as u64>LIMIT{return Err("FC6 report quota".into())}
    while raw.last().is_some_and(|b|*b==b'\n'||*b==b'\r'){raw.pop();}
    if raw.is_empty(){return Err(format!("FC6 analyzer returned empty stdout: {}",diagnostics(&stderr)))}
    let report:J=serde_json::from_slice(&raw).map_err(|e|format!("FC6 invalid analyzer report: {e}"))?;
    if report["version"]!=1||report["status"]!="measured"||report["receiptSha256"]!=digest(receipt_bytes)||report["budget"]["passed"]!=true||report["budget"]["violations"]!=json!([]){return Err("FC6 measured receipt/budget mismatch".into())}
    let totals:SizeTotals=serde_json::from_value(report["totals"].clone()).map_err(|e|e.to_string())?;
    let categories:Vec<SizeCategory>=serde_json::from_value(report["categories"].clone()).map_err(|e|e.to_string())?;
    let comparison:Option<SizeComparison>=serde_json::from_value(report["comparison"].clone()).map_err(|e|e.to_string())?;
    let kind=if preset.size.full_baseline{"full-baseline"}else if receipt.feature_profile.is_some(){"clipped"}else{"independent"};
    let actual_files=report["files"].as_array().ok_or("FC6 file inventory missing")?;
    let expected:std::collections::BTreeMap<_,_>=receipt.files.iter().map(|f|(f.path.as_str(),(f.bytes,f.sha256.clone()))).chain(std::iter::once(("export-receipt.json",(receipt_bytes.len() as u64,digest(receipt_bytes))))).collect();
    let mut seen=std::collections::BTreeSet::new();
    for f in actual_files{
        let path=f["path"].as_str().ok_or("FC6 measured path missing")?;
        let (bytes,sha)=expected.get(path).ok_or("FC6 measured unexpected path")?;
        if !seen.insert(path)||f["sha256"]!=*sha||f["rawBytes"]!=*bytes{return Err("FC6 measured file inventory mismatch".into())}
    }
    if seen.len()!=expected.len()||totals.installed_bytes!=receipt.total_bytes+receipt_bytes.len() as u64||totals.raw_transfer_bytes>totals.installed_bytes
        ||totals.gzip_transfer_bytes>totals.raw_transfer_bytes||totals.brotli_transfer_bytes>totals.raw_transfer_bytes||categories.len()>32
        ||categories.iter().map(|c|c.raw_bytes).sum::<u64>()!=totals.installed_bytes||categories.iter().map(|c|c.raw_transfer_bytes).sum::<u64>()!=totals.raw_transfer_bytes
        ||categories.iter().map(|c|c.gzip_transfer_bytes).sum::<u64>()!=totals.gzip_transfer_bytes||categories.iter().map(|c|c.brotli_transfer_bytes).sum::<u64>()!=totals.brotli_transfer_bytes
        ||report["kind"]!=kind||comparison.is_some()!=baseline.is_some()||preset.size.baseline_sha256.as_ref().is_some_and(|p|comparison.as_ref().is_none_or(|c|&c.baseline_receipt_sha256!=p)){
        return Err("FC6 measured size/summary differs from staged artifact inventory".into())
    }
    // Check absolute and relative caps again at the Rust publication seam,
    // even when the trusted host claimed success.
    let metric=|k:&str|->Option<u64>{match k{"installedBytes"=>Some(totals.installed_bytes),"rawTransferBytes"=>Some(totals.raw_transfer_bytes),"gzipTransferBytes"=>Some(totals.gzip_transfer_bytes),"brotliTransferBytes"=>Some(totals.brotli_transfer_bytes),_=>k.strip_suffix(".rawBytes").map(|n|categories.iter().find(|c|c.name==n).map_or(0,|c|c.raw_bytes))}};
    for (k,cap) in &preset.size.limits{if metric(k).is_none_or(|n|n>*cap){return Err(format!("FC6 size budget exceeded: {k}"))}}
    if let Some(c)=&comparison{
        for (k,cap) in &preset.size.max_increase_bytes{if c.deltas.get(k).is_none_or(|d|*d>*cap as i64){return Err(format!("FC6 regression budget exceeded: {k}"))}}
        for (k,cap) in &preset.size.max_increase_bps{
            let current=metric(k).ok_or("FC6 missing measured metric")? as i128;
            let delta=*c.deltas.get(k).ok_or("FC6 missing compared metric")? as i128;let previous=current-delta;
            if previous<0||delta.max(0)*10000>previous*(*cap as i128){return Err(format!("FC6 percentage regression budget exceeded: {k}"))}
        }
    }
    Ok(Measured{summary:SizeSummary{totals,categories,comparison,kind:kind.into(),report_path:None},raw})
}

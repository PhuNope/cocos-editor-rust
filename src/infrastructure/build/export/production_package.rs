//! FC8: explicit local production package from a verified GD15 receipt.
//! Engine owns platform policy, package staging, signing and readback.
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
use serde_json::Value;
use crate::{application::{build::BuildControl,export_presets::slug},
    infrastructure::{asset_identity::plain_asset,host_process::{RunDirectory,node_entry_path,wait_controlled_checked,diagnostics},web_compilation::read_plain}};
use super::{digest,plain_dir};

fn trusted(var:&str,dir:bool)->Result<PathBuf,String>{
    let p=PathBuf::from(std::env::var_os(var).ok_or_else(||format!("Configure trusted {var}"))?);
    let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
    if !p.is_absolute()||!plain_asset(&m)||(if dir{!m.is_dir()}else{!m.is_file()}){return Err(format!("Invalid trusted {var}"))}
    p.canonicalize().map_err(|e|e.to_string())
}
fn invoke(args:&[&std::ffi::OsStr])->Result<Value,String>{
    let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?;
    let node=trusted("COCOS_MANAGED_GAME_NODE",false)?;
    let entry=engine.join("scripts/feature-clipping/production-package.mjs").canonicalize().map_err(|e|e.to_string())?;
    if !entry.starts_with(&engine)||!fs::symlink_metadata(&entry).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("FC8 invalid trusted Engine packager".into())}
    let run=RunDirectory::create()?;let stdout=run.0.join("stdout.json");let stderr=run.0.join("stderr.txt");
    let mut child=Command::new(node).arg(node_entry_path(&entry)?).args(args).current_dir(&run.0)
        .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null())
        .stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?)
        .spawn().map_err(|e|format!("FC8 packager start: {e}"))?;
    let status=wait_controlled_checked(&mut child,None,Duration::from_secs(180),"FC8 local production package",||{
        if fs::metadata(&stdout).map_or(0,|m|m.len())>1024*1024||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("FC8 subprocess output quota".into())}
        Ok(())
    })?;
    if !status.success(){return Err(format!("FC8 blocked: {}",diagnostics(&stderr)))}
    let raw=read_plain(&stdout,1024*1024)?;
    if raw.is_empty(){return Err(format!("FC8 empty host response: {}",diagnostics(&stderr)))}
    serde_json::from_slice(&raw).map_err(|e|format!("FC8 invalid host response: {e}"))
}
pub(crate) fn production_matrix()->Result<Value,String>{
    let report=invoke(&["matrix".as_ref()])?;
    let targets=report["targets"].as_array().ok_or("FC8 matrix missing targets")?;
    if report["version"]!=1||report["scope"]!="local-host-discovery-not-device-certification"||targets.len()!=8
        ||targets.iter().any(|x|x["device"]!="not-qualified"||x["target"].as_str().is_none_or(|t|t.is_empty())){
        return Err("FC8 invalid platform matrix".into())
    }
    Ok(report)
}
#[derive(Debug)]
pub(crate) struct ProductionPackage{pub path:PathBuf,pub manifest_sha256:String,pub bytes:u64}
/// Recheck the exact published receipt, not merely the row's successful flag.
/// No UI signing key or deployment credentials are accepted.
pub(crate) fn package_production(root:&Path,id:&str,expected:&str)->Result<ProductionPackage,String>{
    if !slug(id){return Err("FC8 invalid preset id".into())}
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    let build=root.join("build");let exports=build.join("exports");let source=exports.join(id);
    for path in [&build,&exports,&source]{
        if !fs::symlink_metadata(path).is_ok_and(|m|plain_asset(&m)&&m.is_dir()){return Err("FC8 export directory missing or linked".into())}
    }
    let (_,receipt)=super::readiness::receipt(&source,Some(expected),&BuildControl::default())?;
    if receipt.preset.id!=id||receipt.preset.mode!=crate::application::build::BuildMode::Release||receipt.preset.size.full_baseline||receipt.feature_profile.is_none(){
        return Err("FC8 requires a clipped Release export, not measurement baseline".into())
    }
    let parent=build.join("production");plain_dir(&parent)?;
    let parent=node_entry_path(&parent.canonicalize().map_err(|e|e.to_string())?)?;
    let source=node_entry_path(&source.canonicalize().map_err(|e|e.to_string())?)?;
    let dest=parent.join(id);
    let report=invoke(&["package".as_ref(),source.as_os_str(),dest.as_os_str(),id.as_ref(),expected.as_ref()])?;
    let sha=report["manifestSha256"].as_str().ok_or("FC8 missing manifest digest")?;
    let bytes=read_plain(&dest.join("package.json"),256*1024)?;
    let manifest:Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    if digest(&bytes)!=sha||manifest!=report["manifest"]||manifest["receiptSha256"]!=expected||manifest["profile"]["presetId"]!=id
        ||manifest["status"]!="local-production-candidate"||manifest["qualification"]["device"]!="not-qualified"||manifest["qualification"]["deployment"]!="not-authorized"{
        return Err("FC8 published package manifest identity mismatch".into())
    }
    Ok(ProductionPackage{path:dest,manifest_sha256:sha.into(),bytes:manifest["payloadBytes"].as_u64().ok_or("FC8 missing payload byte count")?})
}

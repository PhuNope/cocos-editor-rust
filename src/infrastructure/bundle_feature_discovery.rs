//! Exact saved AB1 capture + FC1/BF1 trusted host; no writes to project.
use super::{addressables::capture,asset_identity::plain_asset,fs_repos::FsAssetRepository,host_process::{RunDirectory,node_entry_path,wait_controlled_checked,diagnostics},web_compilation::read_plain};
use crate::domain::{bundle_feature_stripping::discovery::{self,Report},content_addressables::planner::{canonical,digest}};
use serde_json::json;
use sha2::{Digest,Sha256};
use std::{fs,path::PathBuf,process::{Command,Stdio},time::Duration};
fn trusted(vars:&[&str],dir:bool)->Result<PathBuf,String>{
 let p=PathBuf::from(vars.iter().find_map(|v|std::env::var_os(v)).ok_or_else(||format!("Configure trusted {}",vars.join(" or ")))?);
 let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
 if !p.is_absolute()||!plain_asset(&m)||if dir{!m.is_dir()}else{!m.is_file()}{return Err("BF1 invalid trusted tool path".into())}
 p.canonicalize().map_err(|e|e.to_string())
}
fn scan(repo:&FsAssetRepository,preset:&str,expected_revision:&str,split:bool)->Result<Vec<u8>,String>{
 let (revision,req)=capture(repo)?;if revision.as_deref()!=Some(expected_revision){return Err("BF1 saved settings changed; Reload".into())}
 let root=repo.paths.root.canonicalize().map_err(|e|e.to_string())?;
 let project=||read_plain(&root.join("settings/project.json"),4*1024*1024);
 let before=project()?;
 let raw=canonical(&json!({"version":1,"target":"web-webgl2","presetId":preset,"savedRevision":expected_revision,"addressables":req}))?;
 if raw.len()>4*1024*1024{return Err("BF1 request quota".into())}
 let run=RunDirectory::create()?;let input=run.0.join("bf1-request.json");let stdout=run.0.join("bf1-result.json");let stderr=run.0.join("stderr.txt");
 fs::write(&input,&raw).map_err(|e|e.to_string())?;
 let engine=trusted(&["COCOS_MANAGED_GAME_ENGINE"],true)?;
 let node=trusted(&["COCOS_MANAGED_GAME_NODE","COCOS_SEMANTIC_NODE"],false)?;
 let ts=trusted(&["COCOS_FEATURE_TYPESCRIPT","COCOS_SEMANTIC_TYPESCRIPT"],true)?;
 let tool=engine.join("scripts/feature-clipping/plan-project-cli.mjs").canonicalize().map_err(|e|e.to_string())?;
 if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("BF1 invalid trusted scanner".into())}
 let mut child=Command::new(node).arg(node_entry_path(&tool)?).arg(if split{"--bundle-split"}else{"--bundle-features"}).arg(node_entry_path(&root)?).arg(node_entry_path(&ts)?).arg(node_entry_path(&input.canonicalize().map_err(|e|e.to_string())?)?).current_dir(&run.0).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("BF1 scanner start: {e}"))?;
 let status=wait_controlled_checked(&mut child,None,Duration::from_secs(if split{180}else{120}),"BF1 bundle discovery",||{
  if fs::metadata(&stdout).map_or(0,|m|m.len())>8*1024*1024+1||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("BF1 output quota".into())}Ok(())
 })?;
 if !status.success(){return Err(format!("BF1 blocked: {}",diagnostics(&stderr)))}
 let bytes=read_plain(&stdout,8*1024*1024+1)?;let value=if split{crate::domain::bundle_feature_stripping::split::decode(&bytes)?.value}else{discovery::decode(&bytes)?.value};let p=&value["pins"];
 if p["savedRevision"]!=expected_revision||p["presetId"]!=preset||p["sourceFingerprint"]!=req.source_fingerprint||p["configFingerprint"]!=digest(&req.config)?||value["profile"]["id"]!=req.profile_id||p["projectSettingsSha256"]!=format!("{:x}",Sha256::digest(&before)){return Err("BF1 result input mismatch".into())}
 let (rev,next)=capture(repo)?;if rev!=revision||next!=req||project()?!=before{return Err("BF1 inputs changed; Analyze again".into())}
 Ok(bytes)
}
pub fn analyze(repo:&FsAssetRepository,preset:&str,revision:&str)->Result<Report,String>{discovery::decode(&scan(repo,preset,revision,false)?)}
pub fn plan_split(repo:&FsAssetRepository,preset:&str,revision:&str)->Result<crate::domain::bundle_feature_stripping::split::Report,String>{crate::domain::bundle_feature_stripping::split::decode(&scan(repo,preset,revision,true)?)}

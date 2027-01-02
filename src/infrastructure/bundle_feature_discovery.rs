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

/// Explicit detached compile into a fresh project build/bf3 child. No normal
/// player export/policy mutation. Recheck saved inputs and every emitted byte.
pub fn compile_split(repo:&FsAssetRepository,preset:&str,revision:&str,compare:bool)->Result<(PathBuf,crate::domain::bundle_feature_stripping::compiled::Report),String>{
 use std::time::{SystemTime,UNIX_EPOCH};
 use crate::domain::bundle_feature_stripping::compiled;
 let (rev,req)=capture(repo)?;if rev.as_deref()!=Some(revision)||!crate::application::export_presets::slug(preset){return Err("BF3 saved settings/preset changed; Reload".into())}
 let root=repo.paths.root.canonicalize().map_err(|e|e.to_string())?;
 let project=||read_plain(&root.join("settings/project.json"),4*1024*1024);let before=project()?;
 let raw=canonical(&json!({"version":1,"target":"web-webgl2","presetId":preset,"savedRevision":revision,"addressables":req}))?;
 if raw.len()>4*1024*1024{return Err("BF3 request quota".into())}
 let mut parent=root.clone();for seg in ["build","bf3"]{parent.push(seg);match fs::create_dir(&parent){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())}
  if !fs::symlink_metadata(&parent).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF3 nonplain output parent".into())}}
 let stamp=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
 let out=node_entry_path(&parent.canonicalize().map_err(|e|e.to_string())?)?.join(format!("{preset}-{}-{stamp}",std::process::id()));
 let run=RunDirectory::create()?;let input=run.0.join("bf3-request.json");let stdout=run.0.join("bf3-result.json");let stderr=run.0.join("stderr.txt");fs::write(&input,raw).map_err(|e|e.to_string())?;
 let engine=trusted(&["COCOS_MANAGED_GAME_ENGINE"],true)?;let node=trusted(&["COCOS_MANAGED_GAME_NODE","COCOS_SEMANTIC_NODE"],false)?;let ts=trusted(&["COCOS_FEATURE_TYPESCRIPT","COCOS_SEMANTIC_TYPESCRIPT"],true)?;
 let tool=engine.join("scripts/bundle-feature-stripping/bf3-compiled-cli.mjs").canonicalize().map_err(|e|e.to_string())?;
 if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("BF3 invalid trusted compiler".into())}
 let mut cmd=Command::new(node);cmd.arg(node_entry_path(&tool)?).arg("--compile").arg(node_entry_path(&root)?).arg(node_entry_path(&ts)?).arg(node_entry_path(&input.canonicalize().map_err(|e|e.to_string())?)?).arg(&out);if !compare{cmd.arg("--split-only");}
 if std::env::var_os("COCOS_BF0_CCBUILD").is_none(){cmd.env("COCOS_BF0_CCBUILD",node_entry_path(&engine)?.join("node_modules/@cocos/ccbuild"));}
 let mut child=cmd.current_dir(&run.0).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("BF3 compiler start: {e}"))?;
 let status=wait_controlled_checked(&mut child,None,Duration::from_secs(1500),"BF3 actual compiled split",||{if fs::metadata(&stdout).map_or(0,|m|m.len())>8*1024*1024+1||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("BF3 output quota".into())}Ok(())})?;
 if !status.success(){return Err(format!("BF3 blocked: {}",diagnostics(&stderr)))}
 let bytes=read_plain(&stdout,8*1024*1024+1)?;let r=compiled::decode(bytes.strip_suffix(b"\n").unwrap_or(&bytes))?;
 let p=&r.value["pins"];if p["savedRevision"]!=revision||p["presetId"]!=preset||p["sourceFingerprint"]!=req.source_fingerprint||p["configFingerprint"]!=digest(&req.config)?||r.value["profile"]["id"]!=req.profile_id||p["projectSettingsSha256"]!=format!("{:x}",Sha256::digest(&before)){return Err("BF3 result input mismatch".into())}
 let (after,next)=capture(repo)?;if after!=rev||next!=req||project()?!=before{return Err("BF3 inputs changed; compiled output not selected".into())}
 let disk=read_plain(&out.join("bf3-manifest.json"),8*1024*1024)?;if disk!=canonical(&r.value)?{return Err("BF3 output manifest mismatch".into())}
 fn walk(root:&std::path::Path,dir:&std::path::Path,rows:&mut std::collections::BTreeMap<String,(u64,String)>,total:&mut u64)->Result<(),String>{
  for e in fs::read_dir(dir).map_err(|e|e.to_string())?{let p=e.map_err(|e|e.to_string())?.path();let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;if !plain_asset(&m){return Err("BF3 nonplain generated file".into())}
   if m.is_dir(){walk(root,&p,rows,total)?;}else if m.is_file(){let rel=p.strip_prefix(root).map_err(|e|e.to_string())?.to_string_lossy().replace('\\',"/");if rel=="bf3-manifest.json"{continue}
    let b=read_plain(&p,32*1024*1024)?;*total+=b.len() as u64;if *total>128*1024*1024||rows.len()>=1024{return Err("BF3 generated package quota".into())}rows.insert(rel,(b.len() as u64,format!("{:x}",Sha256::digest(&b))));
   }else{return Err("BF3 invalid output file".into())}
  }Ok(())
 }
 let mut files=std::collections::BTreeMap::new();walk(&out,&out,&mut files,&mut 0)?;
 for row in r.value["files"].as_array().ok_or("BF3 files")?{let name=row["path"].as_str().ok_or("BF3 path")?;let (bytes,sha)=files.remove(name).ok_or("BF3 missing output file")?;if row["bytes"].as_u64()!=Some(bytes)||row["sha256"]!=sha{return Err("BF3 generated file pin mismatch".into())}}
 if !files.is_empty(){return Err("BF3 unexpected generated files".into())}
 Ok((out,r))
}

/// Seal an already compiled, independently verified BF3 package. Writes only
/// a fresh build/bf4 child; no normal export/persistent policy is touched.
pub fn seal_bf4(project:&std::path::Path,source:&std::path::Path,pin:&str)->Result<(PathBuf,crate::domain::bundle_feature_stripping::admission::Report),String>{
 use std::time::{SystemTime,UNIX_EPOCH};
 use crate::domain::bundle_feature_stripping::{compiled,admission};
 if !source.is_absolute()||pin.len()!=64||!pin.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("BF4 exact absolute compiled package and SHA-256 pin required".into())}
 let root=project.canonicalize().map_err(|e|e.to_string())?;let source=source.canonicalize().map_err(|e|e.to_string())?;
 if !fs::symlink_metadata(&source).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF4 invalid compiled directory".into())}
 let bf3=compiled::decode(&read_plain(&source.join("bf3-manifest.json"),8*1024*1024)?)?;
 if bf3.value["fingerprint"]!=pin{return Err("BF4 wrong compiled BF3 manifest pin".into())}
 let mut parent=root;for seg in ["build","bf4"]{parent.push(seg);match fs::create_dir(&parent){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())}if !fs::symlink_metadata(&parent).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF4 nonplain output path".into())}}
 let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
 let out=node_entry_path(&parent.canonicalize().map_err(|e|e.to_string())?)?.join(format!("admission-{}-{now}",std::process::id()));
 let run=RunDirectory::create()?;let stdout=run.0.join("bf4-result.json");let stderr=run.0.join("stderr.txt");
 let engine=trusted(&["COCOS_MANAGED_GAME_ENGINE"],true)?;let node=trusted(&["COCOS_MANAGED_GAME_NODE","COCOS_SEMANTIC_NODE"],false)?;let ts=trusted(&["COCOS_FEATURE_TYPESCRIPT","COCOS_SEMANTIC_TYPESCRIPT"],true)?;
 let tool=engine.join("scripts/bundle-feature-stripping/bf4-qualify-cli.mjs").canonicalize().map_err(|e|e.to_string())?;if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("BF4 invalid trusted host".into())}
 let mut child=Command::new(node).arg(node_entry_path(&tool)?).arg("--seal").arg(node_entry_path(&source)?).arg(pin).arg(node_entry_path(&ts)?).arg(&out).current_dir(&run.0).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("BF4 start: {e}"))?;
 let status=wait_controlled_checked(&mut child,None,Duration::from_secs(180),"BF4 verified installed admission",||{if fs::metadata(&stdout).map_or(0,|m|m.len())>8*1024*1024+1||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("BF4 output quota".into())}Ok(())})?;
 if !status.success(){return Err(format!("BF4 blocked: {}",diagnostics(&stderr)))}let b=read_plain(&stdout,8*1024*1024+1)?;let r=admission::decode(b.strip_suffix(b"\n").unwrap_or(&b))?;
 if r.value["bf3Fingerprint"]!=pin||r.value["compiledAbiSha256"]!=bf3.value["abi"]["compiledAbiSha256"]||r.value["runtimeQualified"]!=false||read_plain(&out.join("bf4-receipt.json"),8*1024*1024)?!=canonical(&r.value)?{return Err("BF4 exact output identity mismatch".into())}
 for f in r.value["files"].as_array().ok_or("BF4 output inventory")?{let rel=f["path"].as_str().ok_or("BF4 path")?;let p=out.join(rel);let b=read_plain(&p,32*1024*1024)?;if f["bytes"].as_u64()!=Some(b.len() as u64)||f["sha256"]!=format!("{:x}",Sha256::digest(&b)){return Err("BF4 output byte pin mismatch".into())}}
 Ok((out,r))
}

/// BF5 binds an exact independently verified installed BF4 and AB2 package.
pub fn seal_bf5(project:&std::path::Path,source:&std::path::Path,pin:&str,archive:&std::path::Path,archive_pin:&str)->Result<(PathBuf,crate::domain::bundle_feature_stripping::addressable_admission::Report),String>{
 use std::time::{SystemTime,UNIX_EPOCH};
 use crate::domain::bundle_feature_stripping::{admission,addressable_admission};
 let valid=|s:&str|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'));
 if !source.is_absolute()||!archive.is_absolute()||!valid(pin)||!valid(archive_pin){return Err("BF5 exact absolute input directories and SHA-256 pins required".into())}
 for p in [source,archive]{if !fs::symlink_metadata(p).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF5 invalid input directory".into())}}
 let source=source.canonicalize().map_err(|e|e.to_string())?;let archive=archive.canonicalize().map_err(|e|e.to_string())?;
 let bf4=admission::decode(&read_plain(&source.join("bf4-receipt.json"),8*1024*1024)?)?;
 if bf4.value["fingerprint"]!=pin||format!("{:x}",Sha256::digest(read_plain(&archive.join("ab2-receipt.json"),4*1024*1024)?))!=archive_pin{return Err("BF5 input receipt pin differs".into())}
 let mut parent=project.canonicalize().map_err(|e|e.to_string())?;for seg in ["build","bf5"]{parent.push(seg);match fs::create_dir(&parent){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())}if !fs::symlink_metadata(&parent).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF5 nonplain output".into())}}
 let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();let out=node_entry_path(&parent.canonicalize().map_err(|e|e.to_string())?)?.join(format!("binding-{}-{now}",std::process::id()));
 let run=RunDirectory::create()?;let stdout=run.0.join("bf5-result.json");let stderr=run.0.join("stderr.txt");
 let engine=trusted(&["COCOS_MANAGED_GAME_ENGINE"],true)?;let node=trusted(&["COCOS_MANAGED_GAME_NODE","COCOS_SEMANTIC_NODE"],false)?;
 let tool=engine.join("scripts/bundle-feature-stripping/bf5-binding-cli.mjs").canonicalize().map_err(|e|e.to_string())?;if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("BF5 invalid trusted host".into())}
 let mut child=Command::new(node).arg(node_entry_path(&tool)?).arg("--seal").arg(node_entry_path(&source)?).arg(pin).arg(node_entry_path(&archive)?).arg(archive_pin).arg(&out).current_dir(&run.0).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|e.to_string())?;
 let status=wait_controlled_checked(&mut child,None,Duration::from_secs(180),"BF5 native feature binding",||{if fs::metadata(&stdout).map_or(0,|m|m.len())>4*1024*1024+1||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("BF5 output quota".into())}Ok(())})?;
 if !status.success(){return Err(format!("BF5 blocked: {}",diagnostics(&stderr)))}
 let bytes=read_plain(&stdout,4*1024*1024+1)?;let r=addressable_admission::decode(bytes.strip_suffix(b"\n").unwrap_or(&bytes))?;
 if r.value["bf4ReceiptFingerprint"]!=pin||r.value["archiveReceiptSha256"]!=archive_pin||r.value["compiledAbiSha256"]!=bf4.value["compiledAbiSha256"]||read_plain(&out.join("bf5-receipt.json"),4*1024*1024)?!=canonical(&r.value)?{return Err("BF5 output identity mismatch".into())}
 for f in r.value["files"].as_array().ok_or("BF5 output inventory")?{let rel=f["path"].as_str().ok_or("BF5 path")?;let bytes=read_plain(&out.join(rel),4*1024*1024)?;if f["bytes"].as_u64()!=Some(bytes.len() as u64)||f["sha256"]!=format!("{:x}",Sha256::digest(bytes)){return Err("BF5 output byte pin mismatch".into())}}
 Ok((out,r))
}

/// Run a detached BF8 measured qualification on independently pinned Release
/// output folders. The existing Build Queue and saved policy are not changed.
pub fn qualify_bf8(project:&std::path::Path,inputs:[String;6],caps:serde_json::Value,samples:u32)->Result<(PathBuf,crate::domain::bundle_feature_stripping::qualification::Report),String>{
 use crate::domain::bundle_feature_stripping::qualification;
 use std::time::{SystemTime,UNIX_EPOCH};
 qualification::budget(&caps)?;
 if !(1..=5).contains(&samples){return Err("BF8 sample count 1–5".into())}
 for i in [0usize,2,4]{let p=std::path::Path::new(&inputs[i]);if !p.is_absolute()||!fs::symlink_metadata(p).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF8 requires absolute plain input folders".into())}let pin=&inputs[i+1];if pin.len()!=64||!pin.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("BF8 requires exact independent input SHA-256 pins".into())}}
 let mut parent=project.canonicalize().map_err(|e|e.to_string())?;
 for seg in ["build","bf8"]{parent.push(seg);match fs::create_dir(&parent){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())};if !fs::symlink_metadata(&parent).is_ok_and(|m|m.is_dir()&&plain_asset(&m)){return Err("BF8 invalid output parent".into())}}
 let stamp=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();let out=node_entry_path(&parent)?.join(format!("qualification-{}-{stamp}",std::process::id()));
 let engine=trusted(&["COCOS_MANAGED_GAME_ENGINE"],true)?;let node=trusted(&["COCOS_MANAGED_GAME_NODE","COCOS_SEMANTIC_NODE"],false)?;let chrome=trusted(&["COCOS_MANAGED_GAME_CHROME","COCOS_TEST_CHROME"],false)?;
 let tool=engine.join("scripts/bundle-feature-stripping/bf8-qualify.mjs").canonicalize().map_err(|e|e.to_string())?;
 if !tool.starts_with(&engine)||!fs::symlink_metadata(&tool).is_ok_and(|m|m.is_file()&&plain_asset(&m)){return Err("BF8 invalid trusted worker".into())}
 let run=RunDirectory::create()?;let budget_file=run.0.join("budget.json");let stdout=run.0.join("output.json");let stderr=run.0.join("stderr.txt");fs::write(&budget_file,canonical(&caps)?).map_err(|e|e.to_string())?;
 let mut cmd=Command::new(node);cmd.arg(node_entry_path(&tool)?);
 for (i,input) in inputs.iter().enumerate(){if i%2==0{cmd.arg(node_entry_path(&PathBuf::from(input))?);}else{cmd.arg(input);}}
 let mut child=cmd.arg(&out).arg(node_entry_path(&budget_file)?).arg(samples.to_string()).env("COCOS_TEST_CHROME",node_entry_path(&chrome)?).current_dir(&run.0).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("BF8 worker start: {e}"))?;
 let status=wait_controlled_checked(&mut child,None,Duration::from_secs(1200),"BF8 qualification",||{if fs::metadata(&stdout).map_or(0,|m|m.len())>8*1024*1024+1||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("BF8 output quota".into())}Ok(())})?;
 if !status.success()&&status.code()!=Some(2){return Err(format!("BF8 blocked: {}",diagnostics(&stderr)))}
 let raw=read_plain(&out.join("bf8-report.json"),8*1024*1024)?;let stdout_bytes=read_plain(&stdout,8*1024*1024+1)?;
 if stdout_bytes.strip_suffix(b"\n").unwrap_or(&stdout_bytes)!=raw{return Err("BF8 disk/stdout mismatch".into())}
 let pin=String::from_utf8(read_plain(&out.join("report-pin.txt"),128)?).map_err(|e|e.to_string())?;let r=qualification::decode(&raw,pin.trim())?;
 if r.passed!=status.success()||r.value["budget"]!=caps||r.value["sampleCount"]!=samples||r.value["sourcePin"]!=inputs[1]||r.value["residentPin"]!=inputs[3]||r.value["lazyPin"]!=inputs[5]{return Err("BF8 worker result does not match request".into())}
 let candidate=out.join("candidate").join("ab5-report.json");
 if r.passed{if format!("{:x}",Sha256::digest(read_plain(&candidate,8*1024*1024)?))!=inputs[5]{return Err("BF8 local candidate pin mismatch".into())}}else if out.join("candidate").exists(){return Err("BF8 blocked output contains candidate".into())}
 Ok((out,r))
}

#[cfg(test)]
mod bf8_native_tests{
 use super::*;
 #[test]#[ignore="requires actual BF8 evidence and configured Chromium"]
 fn actual_bf8_native_qualification_route(){
  let evidence=PathBuf::from(std::env::var_os("COCOS_BF8_EVIDENCE").expect("BF8 exact evidence folder"));
  let pins:serde_json::Value=serde_json::from_slice(&fs::read(evidence.join("inputs.json")).unwrap()).unwrap();
  let inputs=[evidence.join("loose").to_string_lossy().into_owned(),pins["sourcePin"].as_str().unwrap().to_owned(),evidence.join("resident").to_string_lossy().into_owned(),pins["residentPin"].as_str().unwrap().to_owned(),evidence.join("qualification/candidate").to_string_lossy().into_owned(),pins["lazyPin"].as_str().unwrap().to_owned()];
  let child=RunDirectory::create().unwrap();let (out,r)=qualify_bf8(&child.0,inputs,pins["budget"].clone(),1).unwrap();
  assert!(r.passed);assert_eq!(r.value["metrics"]["repeatRequests"],0);assert!(r.comparison().unwrap().len()>10);
  fs::copy(out.join("bf8-report.json"),evidence.join("bf8-editor-report.json")).unwrap();
 }
}

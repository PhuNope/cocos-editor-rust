//! AB5 trusted Node archive worker. Rust independently verifies all physical
//! archive bytes and outer identity; a staged candidate is never a release.
use crate::{application::{addressable_build::{Intent,Output},build::BuildControl,export_presets::slug},domain::content_addressables::{validate_catalog,validate_pins,archive::verify_archive},infrastructure::{asset_identity::plain_asset,fs_repos::FsAssetRepository,host_process::{RunDirectory,node_entry_path,wait_controlled_checked,diagnostics},web_compilation::read_plain}};
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
use super::{digest,plain_dir};
fn trusted(var:&str,dir:bool)->Result<PathBuf,String>{
 let p=PathBuf::from(std::env::var_os(var).ok_or_else(||format!("Configure trusted {var}"))?);
 let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
 if !p.is_absolute()||!plain_asset(&m)||(if dir{!m.is_dir()}else{!m.is_file()}){return Err(format!("AB5 invalid trusted {var}"))}
 p.canonicalize().map_err(|e|e.to_string())
}
fn command()->Result<Command,String>{command_for("ab5-build.mjs")}
fn command_for(tool:&str)->Result<Command,String>{
 if !matches!(tool,"ab5-build.mjs"|"ab6-pack.mjs"|"ab7-package.mjs"|"ab8-migrate.mjs"){return Err("Unsupported addressables worker".into())}
 let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?;let node=trusted("COCOS_MANAGED_GAME_NODE",false)?;
 let entry=engine.join("scripts/content-addressables").join(tool).canonicalize().map_err(|e|e.to_string())?;
 if !entry.starts_with(&engine)||!fs::symlink_metadata(&entry).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("AB5 invalid trusted Engine worker".into())}
 let mut cmd=Command::new(node);cmd.arg(node_entry_path(&entry)?).env_remove("NODE_OPTIONS").env_remove("NODE_PATH");Ok(cmd)
}
fn ordinary(p:&Path)->Result<PathBuf,String>{node_entry_path(&p.canonicalize().map_err(|e|e.to_string())?)}
fn invoke(args:&[&std::ffi::OsStr],control:&BuildControl)->Result<serde_json::Value,String>{invoke_for("ab5-build.mjs",args,control)}
fn invoke_for(tool:&str,args:&[&std::ffi::OsStr],control:&BuildControl)->Result<serde_json::Value,String>{
 control.checkpoint()?;let run=RunDirectory::create()?;let stdout=run.0.join("stdout.json");let stderr=run.0.join("stderr.txt");
 let mut child=command_for(tool)?.args(args).current_dir(&run.0).stdin(Stdio::null())
 .stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|e.to_string())?;
 let status=wait_controlled_checked(&mut child,Some(control),Duration::from_secs(if args.iter().any(|a|*a==std::ffi::OsStr::new("--bf6")){1200}else{180}),"AB5/BF6 archive worker",||{
 if fs::metadata(&stdout).map_or(0,|m|m.len())>4*1024*1024||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("AB5 subprocess output quota".into())}Ok(())})?;
 if !status.success(){return Err(format!("AB5 blocked: {}",diagnostics(&stderr)))}
 let raw=read_plain(&stdout,4*1024*1024)?;serde_json::from_slice(&raw).map_err(|e|format!("AB5 invalid worker response: {e}"))
}
fn directory(p:&Path)->Result<(),String>{let m=fs::symlink_metadata(p).map_err(|e|e.to_string())?;if !plain_asset(&m)||!m.is_dir(){return Err("AB5 linked or non-directory output".into())}Ok(())}
fn pin_valid(pin:&str)->bool{pin.len()==64&&pin.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
pub(crate) fn output_path(root:&Path,preset:&str,profile:&str,kind:&str)->Result<PathBuf,String>{
 if !slug(preset)||!slug(profile)||!matches!(kind,"content"|"player"){return Err("AB5 invalid output identity".into())}
 Ok(root.join("build/addressables").join(preset).join(profile).join(kind))
}
pub(super) fn prepare_parent(root:&Path,preset:&str,profile:&str,kind:&str)->Result<PathBuf,String>{
 let out=output_path(root,preset,profile,kind)?;directory(root)?;
 for p in [root.join("build"),root.join("build/addressables"),root.join("build/addressables").join(preset),root.join("build/addressables").join(preset).join(profile)]{plain_dir(&p)?;}
 Ok(out)
}
pub(super) fn recapture(repo:&FsAssetRepository,intent:&Intent,control:&BuildControl)->Result<(),String>{
 control.checkpoint()?;let (rev,req)=crate::infrastructure::addressables::capture(repo)?;
 if rev.as_deref()!=Some(&intent.saved_revision)||req!=intent.request{return Err("AB5 saved settings/assets changed after Analyze; previous build retained".into())}Ok(())
}
fn native_verify(root:&Path,pin:&str,result:&serde_json::Value,control:&BuildControl)->Result<Output,String>{
 directory(root)?;let raw=read_plain(&root.join("ab5-report.json"),4*1024*1024)?;let r:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
 if !pin_valid(pin)||digest(&raw)!=pin||result["reportSha256"]!=pin||result["report"]!=r||r["version"]!=1||r["status"]!="local-archive-build-candidate"{return Err("AB5 report binding mismatch".into())}
 let game=root.join("game");let content=if r["kind"]=="player"{directory(&game)?;game.join("content")}else if r["kind"]=="content"{root.join("content")}else{return Err("AB5 invalid output kind".into())};
 directory(&content)?;
 let receipt=read_plain(&content.join("ab2-receipt.json"),4*1024*1024)?;
 if r["archiveReceiptSha256"]!=digest(&receipt){return Err("AB5 AB2 receipt hash mismatch".into())}
 let cat_bytes=read_plain(&content.join("catalog.json"),4*1024*1024)?;let cat=validate_catalog(&cat_bytes)?;
 let pins=validate_pins(&read_plain(&content.join("pins.json"),4*1024*1024)?,&cat)?;
 if r["archives"]!=serde_json::to_value(&pins.archives).map_err(|e|e.to_string())?||r["profileId"].as_str().is_none()||r["packageId"]!=cat.package_id||r["packingMode"]!=cat.packing_mode||r["generation"]!=cat.generation{return Err("AB5 catalog/report mismatch".into())}
 for route in &cat.archives{control.checkpoint()?;let pin=pins.archives.iter().find(|p|p.id==route.id).ok_or("AB5 missing archive pin")?;
 let file=content.join(&route.alias);let m=fs::symlink_metadata(&file).map_err(|e|e.to_string())?;if !plain_asset(&m)||!m.is_file(){return Err("AB5 archive is not plain".into())}
 verify_archive(&mut fs::File::open(file).map_err(|e|e.to_string())?,route,pin,&cat)?;}
 Ok(Output{root:root.to_owned(),report_sha256:pin.to_owned(),report:r})
}
pub(super) fn verify(root:&Path,pin:&str,control:&BuildControl)->Result<Output,String>{
 if !pin_valid(pin){return Err("AB5 invalid report pin".into())}directory(root)?;
 let ordinary=ordinary(root)?;let v=invoke(&["verify".as_ref(),ordinary.as_os_str(),pin.as_ref()],control)?;native_verify(root,pin,&v,control)
}
pub(crate) fn inspect_existing(root:&Path,preset:&str,profile:&str,kind:&str)->Result<Output,String>{inspect_controlled(root,preset,profile,kind,&BuildControl::default())}
pub(super) fn inspect_controlled(root:&Path,preset:&str,profile:&str,kind:&str,control:&BuildControl)->Result<Output,String>{
 let out=output_path(root,preset,profile,kind)?;
 for p in [root.to_owned(),root.join("build"),root.join("build/addressables"),root.join("build/addressables").join(preset),root.join("build/addressables").join(preset).join(profile),out.clone()]{directory(&p)?;}
 let pin=digest(&read_plain(&out.join("ab5-report.json"),4*1024*1024)?);let result=verify(&out,&pin,control)?;
 if result.report["presetId"]!=preset||result.report["profileId"]!=profile||result.report["kind"]!=kind{return Err("AB5 previous package identity mismatch".into())}Ok(result)
}
pub(super) fn stage(project:&Path,source:&Path,source_pin:&str,stage:&Path,intent:&Intent,previous:&Path,control:&BuildControl)->Result<Output,String>{
 let run=RunDirectory::create()?;let req=run.0.join("request.json");fs::write(&req,crate::domain::content_addressables::planner::canonical(&intent.request)?).map_err(|e|e.to_string())?;
 let source=ordinary(source)?;let stage=ordinary(stage)?;let req=ordinary(&req)?;
 let mut args:Vec<&std::ffi::OsStr>=vec!["stage".as_ref(),source.as_os_str(),source_pin.as_ref(),req.as_os_str(),stage.as_os_str(),intent.action.cli().as_ref()];
 let prior;
 if let Some(pin)=&intent.previous_pin{prior=ordinary(previous)?;args.push(prior.as_os_str());args.push(pin.as_ref());}
 let profile=intent.request.config.profiles.iter().find(|p|p.id==intent.request.profile_id).ok_or("BF6 saved profile missing")?;
 let project_path;let ts_path;
 if profile.engine_features.is_some(){
    project_path=ordinary(project)?;
    let ts=PathBuf::from(std::env::var_os("COCOS_FEATURE_TYPESCRIPT").or_else(||std::env::var_os("COCOS_SEMANTIC_TYPESCRIPT")).ok_or("BF6 requires trusted TypeScript toolchain")?);
    if !ts.is_absolute(){return Err("BF6 absolute TypeScript toolchain required".into())}directory(&ts)?;ts_path=ordinary(&ts)?;
    args.extend(["--bf6".as_ref(),project_path.as_os_str(),ts_path.as_os_str(),intent.saved_revision.as_ref()]);
 }
 let r=invoke(&args,control)?;let pin=r["reportSha256"].as_str().ok_or("AB5 host omitted report pin")?;
 let v=native_verify(&stage,pin,&r,control)?;
 let profile=intent.request.config.profiles.iter().find(|p|p.id==intent.request.profile_id).ok_or("AB7 saved profile missing")?;
 if let Some(policy)=&profile.engine_features{
    let b=&v.report["bf6"];if b["policySha256"]!=crate::domain::content_addressables::planner::digest(policy)?||b["savedRevision"]!=intent.saved_revision||b["baseline"]!=serde_json::to_value(policy.baseline).map_err(|e|e.to_string())?||b["playerBuildQualified"]!=false||b["remoteExecutableAllowed"]!=false{return Err("BF6 exact saved policy/output mismatch; no fallback".into())}
 }else if !v.report["bf6"].is_null(){return Err("BF6 unexpected output policy".into())}
 let q=&v.report["qualification"];let totals=&q["totals"];
 if q["source"]["web"]!=serde_json::to_value(&profile.web).map_err(|e|e.to_string())?||q["budget"]["passed"]!=true||q["source"]["sourceReceiptSha256"]!=source_pin||totals["archiveBytes"]!=v.report["summary"]["archiveBytes"]{return Err("AB7 packed qualification does not match saved Web policy".into())}
 for (name,cap) in [("installedBytes",profile.web.max_installed_bytes),("archiveBytes",profile.web.max_archive_bytes),("bootArchiveBytes",profile.web.max_boot_archive_bytes)]{if cap.is_some_and(|v|totals[name].as_u64().is_none_or(|n|n>v)){return Err(format!("AB7 packed budget exceeded: {name}"))}}

 if v.report["sourceReceiptSha256"]!=source_pin||v.report["sourceFingerprint"]!=intent.request.source_fingerprint||v.report["profileId"]!=intent.request.profile_id||v.report["configFingerprint"]!=crate::domain::content_addressables::planner::digest(&intent.request.config)?||v.report["action"]!=intent.action.cli(){return Err("AB5 host report does not match saved intent".into())}
 Ok(v)
}
pub(crate) fn preview(output:&Output)->Result<(),String>{
 if !output.player()||!pin_valid(&output.report_sha256){return Err("AB5 select a verified packed player".into())}
 #[cfg(windows)]{use std::os::windows::process::CommandExt;
 let root=ordinary(&output.root)?;command()?.arg("preview").arg(root).arg(&output.report_sha256).creation_flags(0x00000010).spawn().map_err(|e|format!("AB5 launch: {e}"))?;Ok(())}
 #[cfg(not(windows))]{let _=output;Err("Packed Preview Editor launch is Windows-only; use trusted Node CLI".into())}
}

/// AB6 retained version, strictly new output. Same verified AB5 report SHA.
pub(crate) fn retain_version(project:&Path,output:&Output)->Result<Output,String>{
 let preset=output.report["presetId"].as_str().ok_or("AB6 preset missing")?;let profile=output.report["profileId"].as_str().ok_or("AB6 profile missing")?;
 if !slug(preset)||!slug(profile)||!pin_valid(&output.report_sha256){return Err("AB6 invalid version identity".into())}
 let generation=output.report["generation"].as_u64().ok_or("AB6 generation missing")?;
 directory(project)?;let build=project.join("build");plain_dir(&build)?;let ab=build.join("addressables");plain_dir(&ab)?;let versions=ab.join("versions");plain_dir(&versions)?;
 let preset_dir=versions.join(preset);plain_dir(&preset_dir)?;let parent=preset_dir.join(profile);plain_dir(&parent)?;
 let dest=parent.join(format!("g{generation}-{}",&output.report_sha256[..12]));let source=ordinary(&output.root)?;let parent=ordinary(&parent)?;let out=parent.join(dest.file_name().ok_or("AB6 invalid destination")?);
 let r=invoke_for("ab6-pack.mjs",&["retain".as_ref(),source.as_os_str(),output.report_sha256.as_ref(),out.as_os_str()],&BuildControl::default())?;
 if r["reportSha256"]!=output.report_sha256{return Err("AB6 retained report pin differs".into())}verify(&dest,&output.report_sha256,&BuildControl::default())
}
pub(crate) struct SignedUpdateRequest{pub base:PathBuf,pub base_pin:String,pub previous:PathBuf,pub previous_pin:String,pub candidate:PathBuf,pub candidate_pin:String,pub request:PathBuf,pub signing_key:PathBuf,pub name:String,pub ab2_candidates:bool}
pub(crate) fn sign_update(project:&Path,req:SignedUpdateRequest)->Result<(PathBuf,serde_json::Value),String>{
 if !slug(&req.name)||[&req.base_pin,&req.previous_pin,&req.candidate_pin].iter().any(|x|!pin_valid(x))||[&req.base,&req.previous,&req.candidate,&req.request,&req.signing_key].iter().any(|x|!x.is_absolute()){return Err("AB6 absolute paths, exact report pins and safe output name required".into())}
 directory(project)?;let build=project.join("build");plain_dir(&build)?;let ab=build.join("addressables");plain_dir(&ab)?;let parent=ab.join("signed-updates");plain_dir(&parent)?;
 let dest=ordinary(&parent)?.join(&req.name);
 let base=ordinary(&req.base)?;let prior=ordinary(&req.previous)?;let candidate=ordinary(&req.candidate)?;
 // Node signer reads user-owned file directly; no key bytes in Editor logs,
 // project settings or output. Keys must be local PEM Ed25519.
 let base_report_raw=read_plain(&req.base.join("ab5-report.json"),4*1024*1024)?;
 if digest(&base_report_raw)!=req.base_pin{return Err("BF7 installed base receipt changed".into())}
 let base_report:serde_json::Value=serde_json::from_slice(&base_report_raw).map_err(|e|e.to_string())?;
 if !base_report["bf6"].is_null()&&!base_report["bf6"]["bf7WitnessSha256"].as_str().is_some_and(pin_valid){return Err("BF7 NEW_APP_REQUIRED: rebuild BF6 player with installed BF7 update support".into())}
 let request=ordinary(&req.request)?;let key=ordinary(&req.signing_key)?;
 let verb=if req.ab2_candidates{"sign-content"}else{"sign-build"};let r=invoke_for("ab6-pack.mjs",&[verb.as_ref(),base.as_os_str(),req.base_pin.as_ref(),prior.as_os_str(),req.previous_pin.as_ref(),candidate.as_os_str(),req.candidate_pin.as_ref(),request.as_os_str(),key.as_os_str(),dest.as_os_str()],&BuildControl::default())?;
 if r["manifest"]["version"]!=1||r["envelope"]["algorithm"]!="Ed25519"||r["downloadBytes"].as_u64().is_none()||!fs::symlink_metadata(dest.join("signature.json")).is_ok_and(|m|plain_asset(&m)&&m.is_file()){return Err("AB6 missing signed update evidence".into())}
 let raw=read_plain(&dest.join("manifest.json"),4*1024*1024)?;let envelope=read_plain(&dest.join("signature.json"),4096)?;let m:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;let sig:serde_json::Value=serde_json::from_slice(&envelope).map_err(|e|e.to_string())?;
 if m!=r["manifest"]||sig!=r["envelope"]||sig["manifestSha256"]!=digest(&raw)||sig["manifestBytes"].as_u64()!=Some(raw.len() as u64){return Err("BF7 signed manifest readback mismatch".into())}
 crate::domain::bundle_feature_stripping::signed_admission::validate(&base_report,&m)?;
 Ok((dest,r))
}

/// AB7 local production publication, exact AB7 report pin, optional local PEM.
pub(crate) fn package_production(project:&Path,output:&Output,name:&str,key:Option<&Path>)->Result<(PathBuf,serde_json::Value),String>{
 if !slug(name)||!output.player()||output.report["qualification"]["source"]["fc8"].is_null(){return Err("AB7 requires measured clipped Release packed player and valid output name".into())}
 directory(project)?;let build=project.join("build");plain_dir(&build)?;let ab=build.join("addressables");plain_dir(&ab)?;let parent=ab.join("production");plain_dir(&parent)?;
 let target=parent.join(name);let source=ordinary(&output.root)?;let dest=ordinary(&parent)?.join(name);
 let mut args:Vec<&std::ffi::OsStr>=vec!["package".as_ref(),source.as_os_str(),output.report_sha256.as_ref(),dest.as_os_str()];
 let pem;if let Some(k)=key{if !k.is_absolute(){return Err("AB7 explicit absolute PEM path required".into())}pem=ordinary(k)?;args.push(pem.as_os_str());}
 let r=invoke_for("ab7-package.mjs",&args,&BuildControl::default())?;
 if r["manifest"]["buildReportSha256"]!=output.report_sha256||!r["manifestSha256"].as_str().is_some_and(pin_valid){return Err("AB7 production report pin mismatch".into())}
 Ok((target,r))
}

pub(crate) fn migrate_loose(project:&Path,source:&Path,source_pin:&str,name:&str,request:&crate::domain::content_addressables::planner::Request)->Result<(Output,serde_json::Value),String>{
 if !slug(name)||!pin_valid(source_pin)||!source.is_absolute(){return Err("AB8 requires absolute old loose export, exact receipt pin, new migration name".into())}
 directory(project)?;let build=project.join("build");plain_dir(&build)?;let ab=build.join("addressables");plain_dir(&ab)?;let parent=ab.join("migrations");plain_dir(&parent)?;
 let run=RunDirectory::create()?;let req=run.0.join("request.json");fs::write(&req,crate::domain::content_addressables::planner::canonical(request)?).map_err(|e|e.to_string())?;
 let source=ordinary(source)?;let request_path=ordinary(&req)?;let target=parent.join(name);let dest=ordinary(&parent)?.join(name);
 let r=invoke_for("ab8-migrate.mjs",&["migrate".as_ref(),source.as_os_str(),source_pin.as_ref(),request_path.as_os_str(),dest.as_os_str()],&BuildControl::default())?;
 let pin=r["buildReportSha256"].as_str().ok_or("AB8 build pin missing")?;
 let migrated=verify(&target.join("player"),pin,&BuildControl::default())?;
 if migrated.report["sourceReceiptSha256"]!=source_pin||migrated.report["configFingerprint"]!=crate::domain::content_addressables::planner::digest(&request.config)?||migrated.report["sourceFingerprint"]!=request.source_fingerprint||r["manifest"]["buildReportSha256"]!=pin{return Err("AB8 migration does not match captured intent".into())}
 Ok((migrated,r))
}

#[cfg(test)]
mod bf7_native_tests{
 use super::*;
 #[test]
 #[ignore="requires real BF7 built player, generated AB2 content and local test signing key"]
 fn actual_bf7_native_signer_route(){
    let root=PathBuf::from(std::env::var_os("COCOS_BF7_EVIDENCE").expect("actual BF7 fixture"));
    let info:serde_json::Value=serde_json::from_slice(&fs::read(root.join("bf7-info.json")).unwrap()).unwrap();
    let project=RunDirectory::create().unwrap();
    let request=SignedUpdateRequest{base:root.join("base"),base_pin:info["baseReportPin"].as_str().unwrap().into(),previous:root.join("base/game/content"),previous_pin:info["basePin"].as_str().unwrap().into(),candidate:root.join("generation-2"),candidate_pin:info["v2Pin"].as_str().unwrap().into(),request:PathBuf::from(std::env::var_os("COCOS_BF7_NATIVE_REQUEST").unwrap()),signing_key:PathBuf::from(std::env::var_os("COCOS_BF7_NATIVE_KEY").unwrap()),name:"bf7-native-signed".into(),ab2_candidates:true};
    let (out,r)=sign_update(&project.0,request).unwrap();let a=&r["manifest"]["featureAdmission"];assert_eq!(a["compiledAbiSha256"],info["compiledAbiSha256"]);assert_eq!(a["baseBindingSha256"],info["baseBindingSha256"]);assert_eq!(a["remoteExecutableAllowed"],false);assert!(out.join("signature.json").is_file());
    if let Some(path)=std::env::var_os("COCOS_BF7_NATIVE_REPORT"){fs::write(path,serde_json::to_vec_pretty(&r).unwrap()).unwrap();}
 }
}

//! FC5 data-only content patch: trusted Engine CLI, bounded report,
//! immutable signed object inventory and reversible same-filesystem publish.
use std::{collections::{BTreeMap,BTreeSet},fs,path::{Path,PathBuf},process::{Command,Stdio},time::{Duration,Instant}};
use serde_json::{Value as J,json};
use crate::{application::build::{BuildControl,BuildStage,BuildReport,NativeEventContentBuildOptions,NativeEventContentReport},infrastructure::{asset_identity::plain_asset,native_event_package::hash,host_process::{RunDirectory,wait_controlled_checked,diagnostics,node_entry_path}}};
use super::output::StagedOutput;
fn dir(root:&Path,relative:&str,create:bool)->Result<PathBuf,String>{
    let mut path=root.to_path_buf();for part in relative.split('/'){
        path.push(part);if create&&!path.exists(){fs::create_dir(&path).map_err(|e|e.to_string())?;}
        let m=fs::symlink_metadata(&path).map_err(|e|format!("FC5 directory: {e}"))?;
        if !m.is_dir()||!plain_asset(&m){return Err("FC5 plain directory required".into())}
    }path.canonicalize().map_err(|e|e.to_string())
}
fn read(path:&Path,max:u64)->Result<Vec<u8>,String>{
    let m=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !m.is_file()||!plain_asset(&m)||m.len()>max{return Err("FC5 invalid artifact".into())}
    let b=fs::read(path).map_err(|e|e.to_string())?;if b.len() as u64!=m.len(){return Err("FC5 artifact changed".into())}Ok(b)
}
fn hashed(path:&Path,max:u64)->Result<String,String>{Ok(hash(&read(path,max)?))}
fn trusted(name:&str,dir:bool)->Result<PathBuf,String>{
    let p=PathBuf::from(std::env::var_os(name).ok_or_else(||format!("Configure trusted {name}"))?);
    if !p.is_absolute(){return Err(format!("Invalid absolute host {name}"))}
    let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
    if !plain_asset(&m)||(if dir{!m.is_dir()}else{!m.is_file()}){return Err(format!("Invalid trusted {name}"))}
    p.canonicalize().map_err(|e|e.to_string())
}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn field<'a>(v:&'a J,k:&str)->Result<&'a str,String>{v[k].as_str().ok_or_else(||format!("FC5 missing {k}"))}
pub(super) fn publish(project:&Path,config:&NativeEventContentBuildOptions,control:&BuildControl)->Result<BuildReport,String>{
    let started=Instant::now();config.validate()?;if !config.feature_content{return Err("FC5 content-only request required".into())}
    control.advance(BuildStage::Enumerating)?;
    let root=project.canonicalize().map_err(|e|e.to_string())?;
    let base=dir(&root,&config.base,false)?;let candidate=dir(&root,&config.candidate,false)?;
    let engine=trusted("COCOS_MANAGED_GAME_ENGINE",true)?;
    let node=trusted("COCOS_SEMANTIC_NODE",false)?;
    if node!=trusted("COCOS_MANAGED_GAME_NODE",false)?{return Err("FC5 signing host differs from managed build Node".into())}
    let tool=engine.join("scripts/feature-clipping/fc5-content-cli.mjs").canonicalize().map_err(|e|e.to_string())?;
    if !tool.starts_with(&engine)||!plain_asset(&fs::symlink_metadata(&tool).map_err(|e|e.to_string())?){return Err("FC5 trusted Engine content tool missing".into())}
    let key=trusted("COCOS_FC5_SIGNING_KEY",false)?;
    if key.starts_with(&root)||key.starts_with(&engine){return Err("FC5 private key must be outside project and Engine checkout".into())}
    let receipt_a=hashed(&base.join("export-receipt.json"),2*1024*1024)?;let receipt_b=hashed(&candidate.join("export-receipt.json"),2*1024*1024)?;
    let output=dir(&root,"build/feature-content",true)?.join(&config.bundle_id);
    if output.starts_with(&base)||output.starts_with(&candidate)||base.starts_with(&output)||candidate.starts_with(&output){return Err("FC5 overlapping archive/output".into())}
    let tx=StagedOutput::begin(&output)?;
    if output.exists(){
        let m=fs::symlink_metadata(&output).map_err(|e|e.to_string())?;if !m.is_dir()||!plain_asset(&m){return Err("FC5 prior output is not plain".into())}
        if read(&output.join(".cocos-feature-content-output"),8)?!=b"FC5\n"{return Err("FC5 cannot replace unowned directory".into())}
        let old:J=serde_json::from_slice(&read(&output.join("manifest.json"),4*1024*1024)?).map_err(|e|e.to_string())?;
        if old["publisher"]!=config.publisher||old["channel"]!=config.channel||old["bundleId"]!=config.bundle_id||old["sequence"].as_u64().is_none_or(|n|n>=config.sequence){return Err("FC5 output sequence must increase without changing publisher/channel".into())}
    }
    let run=RunDirectory::create()?;let request=run.0.join("request.json");let stdout=run.0.join("result.json");let stderr=run.0.join("stderr.txt");
    fs::write(&request,serde_json::to_vec(&json!({"bundleId":config.bundle_id,"publisher":config.publisher,"channel":config.channel,"sequence":config.sequence,"roots":config.roots})).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let request=request.canonicalize().map_err(|e|e.to_string())?;let stage=tx.stage().canonicalize().map_err(|e|e.to_string())?;
    let mut child=Command::new(node).arg(node_entry_path(&tool)?).arg("build").arg(&base).arg(&candidate).arg(&stage).arg(&request).arg(key)
        .current_dir(&run.0).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null())
        .stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("FC5 content host: {e}"))?;
    let status=wait_controlled_checked(&mut child,Some(control),Duration::from_secs(180),"FC5 signed content",||{
        if fs::metadata(&stdout).map_or(0,|m|m.len())>64*1024||fs::metadata(&stderr).map_or(0,|m|m.len())>1024*1024{return Err("FC5 host report quota".into())}Ok(())
    })?;
    if !status.success(){return Err(format!("FC5 patch rejected: {}",diagnostics(&stderr)))}
    let result_bytes=read(&stdout,64*1024)?;
    if result_bytes.is_empty(){return Err(format!("FC5 signer returned empty stdout: {}",diagnostics(&stderr)))}
    let result:J=serde_json::from_slice(&result_bytes).map_err(|e|format!("FC5 invalid signer report: {e}"))?;
    let manifest_bytes=read(&stage.join("manifest.json"),4*1024*1024)?;let manifest:J=serde_json::from_slice(&manifest_bytes).map_err(|e|e.to_string())?;
    let signature:J=serde_json::from_slice(&read(&stage.join("signature.json"),4096)?).map_err(|e|e.to_string())?;
    let digest=hash(&manifest_bytes);let key_id=field(&result,"keyId")?.to_string();
    let base_installed=hashed(&base.join("fc5-installed.json"),4*1024*1024)?;
    let candidate_installed=hashed(&candidate.join("fc5-installed.json"),4*1024*1024)?;
    let base_engine=hashed(&base.join("engine/cc.js"),32*1024*1024)?;
    let candidate_metadata:J=serde_json::from_slice(&read(&candidate.join("fc5-installed.json"),4*1024*1024)?).map_err(|e|e.to_string())?;
    let mut roots=config.roots.clone();roots.sort();
    let assets=manifest["assets"].as_array().filter(|v|!v.is_empty()&&v.len()<=4096).map(Vec::len).ok_or("FC5 invalid resource aliases")?;
    if manifest["baseInstalledSha256"]!=base_installed||manifest["candidateInstalledSha256"]!=candidate_installed||manifest["baseEngineSha256"]!=base_engine
        ||manifest["candidateCacheKey"]!=candidate_metadata["cacheKey"]||manifest["roots"]!=json!(roots)||result["assets"]!=assets
        ||result["bundleId"]!=config.bundle_id||result["publisher"]!=config.publisher||result["channel"]!=config.channel||result["sequence"]!=config.sequence{
        return Err("FC5 signed patch does not bind exact archived player and selected roots".into())
    }
    if result["version"]!=1||result["abi"]!="cocos-fc5-resource-content-v1"||result["manifestSha256"]!=digest||result["baseReceiptSha256"]!=receipt_a||result["candidateReceiptSha256"]!=receipt_b
        ||manifest["abi"]!=result["abi"]||manifest["bundleId"]!=config.bundle_id||manifest["publisher"]!=config.publisher||manifest["channel"]!=config.channel||manifest["sequence"]!=config.sequence
        ||signature["manifestSha256"]!=digest||signature["manifestBytes"]!=manifest_bytes.len()||signature["version"]!=1||signature["algorithm"]!="Ed25519"||signature["keyId"]!=key_id||!sha(&key_id)
        ||signature["publisher"]!=config.publisher||signature["channel"]!=config.channel||signature["sequence"]!=config.sequence||signature["signature"].as_str().is_none_or(|s|s.len()!=88){return Err("FC5 signer/manifest receipt mismatch".into())}
    let mut expected=BTreeMap::new();let mut seen=BTreeSet::new();let mut total=0usize;let mut reused=0usize;
    let objects=manifest["objects"].as_array().ok_or("FC5 missing object inventory")?;if objects.len()>4096{return Err("FC5 object quota".into())}
    for item in objects{
        control.checkpoint()?;
        let h=field(item,"sha256")?;if !sha(h)||!seen.insert(h){return Err("FC5 duplicate/invalid object hash".into())}
        let n=item["bytes"].as_u64().filter(|v|*v<=16*1024*1024).ok_or("FC5 bytes invalid")?;
        if item["path"].is_null(){
            let bytes=read(&base.join("resources/shared").join(format!("{h}.bin")),n)?;
            if bytes.len() as u64!=n||hash(&bytes)!=h{return Err("FC5 reused base object mismatch".into())}
            reused=reused.checked_add(bytes.len()).ok_or("FC5 reuse overflow")?;continue
        }
        if field(item,"path")?!=format!("objects/{h}.bin"){return Err("FC5 object path mismatch".into())}
        let file=format!("{h}.bin");let b=read(&stage.join("objects").join(&file),n)?;
        if b.len() as u64!=n||hash(&b)!=h||expected.insert(file,()).is_some(){return Err("FC5 object hash/size/duplicate mismatch".into())}
        total=total.checked_add(b.len()).filter(|v|*v<=128*1024*1024).ok_or("FC5 download quota")?;
    }
    if manifest["totalDownloadBytes"]!=total||result["bytes"]!=total||result["objects"]!=expected.len()||manifest["reusedBytes"]!=reused||result["reusedBytes"]!=reused||total.checked_add(reused).is_none_or(|n|n>128*1024*1024){return Err("FC5 measured download inventory mismatch".into())}
    let entries=fs::read_dir(&stage).map_err(|e|e.to_string())?.map(|e|e.map(|x|x.file_name().to_string_lossy().into_owned()).map_err(|e|e.to_string())).collect::<Result<BTreeSet<_>,_>>()?;
    let mut allowed=BTreeSet::from(["manifest.json".to_owned(),"signature.json".to_owned()]);
    if !expected.is_empty(){allowed.insert("objects".into());let d=stage.join("objects");let meta=fs::symlink_metadata(&d).map_err(|e|e.to_string())?;if !meta.is_dir()||!plain_asset(&meta){return Err("FC5 invalid object directory".into())}
        let actual=fs::read_dir(d).map_err(|e|e.to_string())?.map(|e|e.map(|x|x.file_name().to_string_lossy().into_owned()).map_err(|e|e.to_string())).collect::<Result<BTreeSet<_>,_>>()?;
        if actual!=expected.keys().cloned().collect(){return Err("FC5 unexpected staged objects".into())}
    }if entries!=allowed{return Err("FC5 unexpected staged files".into())}
    if hashed(&base.join("export-receipt.json"),2*1024*1024)?!=receipt_a||hashed(&candidate.join("export-receipt.json"),2*1024*1024)?!=receipt_b{return Err("FC5 archive changed before publish".into())}
    fs::write(stage.join(".cocos-feature-content-output"),b"FC5\n").map_err(|e|e.to_string())?;
    control.advance(BuildStage::Publishing)?;tx.publish()?;
    Ok(BuildReport{out_dir:output.clone(),files_copied:expected.len()+2,millis:started.elapsed().as_millis(),
        event_content:Some(NativeEventContentReport{out_dir:output,manifest_sha256:digest,bundle_id:config.bundle_id.clone(),sequence:config.sequence,assets,bytes:total,key_id}),
        warnings:vec![format!("FC5 data-only: {total} download bytes, {} reused from installed base. Pin public key in trusted player host; no native or scene activation.",manifest["reusedBytes"])],..Default::default()})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    #[ignore="requires real FC5 compiler fixture and ephemeral trusted fixture key"]
    fn actual_fc5_signed_worker_and_rollback(){
        let fixture=PathBuf::from(std::env::var_os("COCOS_FC5_FIXTURE").unwrap());
        let run=RunDirectory::create().unwrap();let root=run.0.join("project");fs::create_dir_all(root.join("build")).unwrap();
        fn copy(a:&Path,b:&Path){fs::create_dir_all(b).unwrap();for e in fs::read_dir(a).unwrap(){let e=e.unwrap();if e.file_type().unwrap().is_dir(){copy(&e.path(),&b.join(e.file_name()))}else{fs::copy(e.path(),b.join(e.file_name())).unwrap();}}}
        copy(&fixture.join("base"),&root.join("build/base"));copy(&fixture.join("candidate"),&root.join("build/candidate"));
        let expected:J=serde_json::from_slice(&fs::read(fixture.join("patch/manifest.json")).unwrap()).unwrap();
        let roots=expected["roots"].as_array().unwrap().iter().map(|v|v.as_str().unwrap().to_owned()).collect();
        let config=NativeEventContentBuildOptions{base:"build/base".into(),candidate:"build/candidate".into(),bundle_id:"fc5-worker".into(),publisher:"fixture-game".into(),channel:"stable".into(),sequence:1,roots,feature_content:true};
        let first=publish(&root,&config,&BuildControl::default()).unwrap().event_content.unwrap();
        assert_eq!(first.assets,2);assert_eq!(first.bytes,expected["totalDownloadBytes"].as_u64().unwrap() as usize);
        let old=fs::read(first.out_dir.join("manifest.json")).unwrap();let sig=fs::read(first.out_dir.join("signature.json")).unwrap();
        assert_eq!(hash(&old),first.manifest_sha256);assert!(publish(&root,&config,&BuildControl::default()).is_err());
        let wrong=NativeEventContentBuildOptions{base:config.candidate.clone(),candidate:config.base.clone(),sequence:2,..config.clone()};
        let error=publish(&root,&wrong,&BuildControl::default()).unwrap_err();assert!(error.contains("NEW_APP_REQUIRED"),"{error}");
        assert_eq!(fs::read(first.out_dir.join("manifest.json")).unwrap(),old);
        assert_eq!(fs::read(first.out_dir.join("signature.json")).unwrap(),sig);
        let second=NativeEventContentBuildOptions{sequence:2,..config};
        let second=publish(&root,&second,&BuildControl::default()).unwrap().event_content.unwrap();assert_eq!(second.sequence,2);
        if let Some(path)=std::env::var_os("COCOS_FC5_WORKER_EVIDENCE"){fs::write(path,serde_json::to_vec(&second).unwrap()).unwrap();}
    }
}

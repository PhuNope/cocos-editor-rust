//! Trusted host signing and same-filesystem transactional EV6 publication.
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio},time::{Duration,Instant}};
use crate::{application::build::{BuildControl,BuildStage,BuildReport,NativeEventContentBuildOptions,NativeEventContentReport},infrastructure::{native_event_content::{assemble,ContentRequest},native_event_package::hash,host_process::{RunDirectory,wait_controlled_checked,diagnostics}}};
use super::output::StagedOutput;
fn plain_dir(root:&Path,rel:&str,create:bool)->Result<PathBuf,String>{
    let mut p=root.to_path_buf();
    for part in rel.split('/'){
        p.push(part);if create&&!p.exists(){fs::create_dir(&p).map_err(|e|e.to_string())?;}
        let m=fs::symlink_metadata(&p).map_err(|e|format!("{}: {e}",p.display()))?;
        if !m.is_dir()||m.file_type().is_symlink(){return Err("EV6 expected plain directory".into())}
        #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("EV6 reparse-point directory rejected".into())}}
    }Ok(p)
}
fn host_path(name:&str)->Result<PathBuf,String>{let p=PathBuf::from(std::env::var_os(name).ok_or_else(||format!("Set trusted host {name}"))?);if !p.is_absolute()||!p.is_file(){return Err(format!("{name} must point to an absolute existing host file"))}Ok(p)}
pub(super) fn publish(root:&Path,config:&NativeEventContentBuildOptions,control:&BuildControl)->Result<BuildReport,String>{
    let start=Instant::now();config.validate()?;control.advance(BuildStage::Enumerating)?;
    let base=plain_dir(root,&config.base,false)?;let candidate=plain_dir(root,&config.candidate,false)?;
    let request=||ContentRequest{base:&base,candidate:&candidate,roots:&config.roots,bundle_id:&config.bundle_id,publisher:&config.publisher,channel:&config.channel,sequence:config.sequence};
    let files=assemble(request())?;control.checkpoint()?;
    let out=plain_dir(root,"build/native-event-content",true)?.join(&config.bundle_id);
    let transaction=StagedOutput::begin(&out)?;
    if out.exists(){plain_dir(root,&format!("build/native-event-content/{}",config.bundle_id),false)?;
        let marker=out.join(".cocos-native-content-output");
        if fs::symlink_metadata(&marker).map_or(true,|m|!m.is_file()||m.file_type().is_symlink()||m.len()!=4)||fs::read(&marker).ok().as_deref()!=Some(b"EV6\n"){return Err("EV6 will not replace an unowned directory".into())}}
    for (path,bytes) in &files{control.checkpoint()?;let dest=transaction.stage().join(path);fs::create_dir_all(dest.parent().ok_or("Invalid staged path")?).map_err(|e|e.to_string())?;fs::write(dest,bytes).map_err(|e|e.to_string())?;}
    let manifest=&files["manifest.json"];let digest=hash(manifest);
    let node=host_path("COCOS_SEMANTIC_NODE")?;let tool=host_path("COCOS_EV6_SIGN_TOOL")?;let key=host_path("COCOS_EV6_SIGNING_KEY")?;
    let run=RunDirectory::create()?;let stdout=run.0.join("signature.json");let stderr=run.0.join("stderr.txt");
    let mut child=Command::new(node).arg(tool).arg("sign").arg(transaction.stage().join("manifest.json")).arg(&digest).arg(key).current_dir(&run.0).stdin(Stdio::null()).stdout(fs::File::create(&stdout).map_err(|e|e.to_string())?).stderr(fs::File::create(&stderr).map_err(|e|e.to_string())?).spawn().map_err(|e|format!("EV6 signer start: {e}"))?;
    let status=wait_controlled_checked(&mut child,Some(control),Duration::from_secs(60),"EV6 signer",||{if fs::metadata(&stdout).map_or(0,|m|m.len())>16384||fs::metadata(&stderr).map_or(0,|m|m.len())>65536{Err("EV6 signer output quota".into())}else{Ok(())}})?;
    if !status.success(){return Err(format!("EV6 signing failed: {}",diagnostics(&stderr)))}
    let sig=fs::read(&stdout).map_err(|e|e.to_string())?;let v:serde_json::Value=serde_json::from_slice(&sig).map_err(|e|e.to_string())?;
    let key_id=v["keyId"].as_str().filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))).ok_or("Invalid signer key ID")?;
    if v["manifestSha256"]!=digest||v["version"]!=1||v["algorithm"]!="Ed25519"||v["manifestBytes"]!=manifest.len()||v["publisher"]!=config.publisher||v["channel"]!=config.channel||v["sequence"]!=config.sequence||v["signature"].as_str().is_none_or(|s|s.len()!=88){return Err("EV6 signer receipt mismatch".into())}
    if assemble(request())?!=files{return Err("EV6 source package changed; retry".into())}
    fs::write(transaction.stage().join("signature.json"),sig).map_err(|e|e.to_string())?;
    fs::write(transaction.stage().join(".cocos-native-content-output"),b"EV6\n").map_err(|e|e.to_string())?;
    control.advance(BuildStage::Publishing)?;transaction.publish()?;
    let report=NativeEventContentReport{out_dir:out.clone(),manifest_sha256:digest,bundle_id:config.bundle_id.clone(),sequence:config.sequence,assets:files.len()-1,bytes:files.values().map(Vec::len).sum(),key_id:key_id.into()};
    Ok(BuildReport{out_dir:out,files_copied:files.len()+1,event_content:Some(report),millis:start.elapsed().as_millis(),warnings:vec!["Data only; publish manifest, signature and imports together. Pin public key in trusted player host, never ship private key.".into()],..Default::default()})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    #[ignore="requires Rust/Node generated EV6 fixture and ephemeral trusted host signing key"]
    fn signed_publish_and_rollback(){
        let fixture=PathBuf::from(std::env::var_os("COCOS_EV6_FIXTURE").unwrap());
        let run=RunDirectory::create().unwrap();let root=run.0.join("project");fs::create_dir_all(root.join("build")).unwrap();
        fn copy(a:&Path,b:&Path){fs::create_dir_all(b).unwrap();for e in fs::read_dir(a).unwrap(){let e=e.unwrap();if e.file_type().unwrap().is_dir(){copy(&e.path(),&b.join(e.file_name()))}else{fs::copy(e.path(),b.join(e.file_name())).unwrap();}}}
        copy(&fixture.join("ev5-package"),&root.join("build/base"));
        copy(&fixture.join("ev6-candidate"),&root.join("build/candidate"));
        let config=NativeEventContentBuildOptions{base:"build/base".into(),candidate:"build/candidate".into(),roots:vec!["3e6a0f06-1234-4abc-8abc-000000000001".into()],..Default::default()};
        let report=publish(&root,&config,&BuildControl::default()).unwrap().event_content.unwrap();
        let old=fs::read(report.out_dir.join("manifest.json")).unwrap();let sig=fs::read(report.out_dir.join("signature.json")).unwrap();
        assert_eq!(hash(&old),report.manifest_sha256);assert_eq!(report.assets,1);
        let mut bad=config.clone();bad.roots=vec!["00000000-0000-4000-8000-000000000000".into()];
        assert!(publish(&root,&bad,&BuildControl::default()).is_err());
        assert_eq!(fs::read(report.out_dir.join("manifest.json")).unwrap(),old);
        assert_eq!(fs::read(report.out_dir.join("signature.json")).unwrap(),sig);
        let unowned=root.join("build/native-event-content/unowned");fs::create_dir(&unowned).unwrap();fs::write(unowned.join("keep"),"user").unwrap();
        let bad=NativeEventContentBuildOptions{bundle_id:"unowned".into(),..config};
        assert!(publish(&root,&bad,&BuildControl::default()).is_err());assert_eq!(fs::read_to_string(unowned.join("keep")).unwrap(),"user");
    }
}

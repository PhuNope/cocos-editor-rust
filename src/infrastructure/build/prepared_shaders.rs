//! Artifact-only prepared bundle publication. Keep the ownership marker
//! outside the exact Engine bundle directory so verify-prepared can reopen it.
use std::{fs::{self,OpenOptions},io::{ErrorKind,Write},path::Path};
use crate::application::{build::{BuildControl,BuildStage},semantic_generation::valid_fingerprint,
    shader_compilation::{PreparedShaderCompiler,PreparedShaderArtifactReport},
    shader_discovery::PreparedShaderBatch};
use crate::infrastructure::{shader_discovery::digest,web_compilation::read_plain};
use super::output::StagedOutput;
const OWNER:&[u8]=b"cocos-prepared-shader-output-v1\n";
const MARKER:&str=".cocos-prepared-shader-output";
fn owned(dir:&Path)->Result<(),String>{
    match fs::symlink_metadata(dir){
        Err(e) if e.kind()==ErrorKind::NotFound=>return Ok(()),
        Ok(m) if m.file_type().is_dir()=>{},
        _=>return Err("Invalid prepared shader output directory".into()),
    }
    if read_plain(&dir.join(MARKER),OWNER.len() as u64).ok().as_deref()!=Some(OWNER){
        return Err("Refusing to replace unowned prepared shader output".into());
    }
    Ok(())
}
fn write_new(dir:&Path,name:&str,bytes:&[u8])->Result<(),String>{
    OpenOptions::new().write(true).create_new(true).open(dir.join(name))
        .and_then(|mut f|f.write_all(bytes)).map_err(|e|format!("Write prepared shader {name}: {e}"))
}
pub fn publish_prepared_shaders(project_root:&Path,compiler:&dyn PreparedShaderCompiler,
    input:&PreparedShaderBatch,control:&BuildControl)->Result<PreparedShaderArtifactReport,String>{
    control.checkpoint()?;
    if control.stage()!=BuildStage::Queued {return Err("Prepared shader publication requires fresh build control".into());}
    let root=std::path::absolute(project_root).map_err(|e|e.to_string())?;
    if !root.is_dir(){return Err("Project root must be a directory".into());}
    control.advance(BuildStage::Enumerating)?;
    let destination=root.join("build/prepared-shaders");
    let transaction=StagedOutput::begin(&destination)?;
    owned(&destination)?;
    control.advance(BuildStage::ShaderCompilation)?;
    let compilation=compiler.compile_prepared(input,control)?;
    control.advance(BuildStage::WritingArtifacts)?;
    let summary=&compilation.summary;
    if summary.compilation.build_qualified||summary.compilation.runtime_qualified
        ||summary.request_sha256!=input.summary.request_sha256||summary.preparation_sha256!=input.summary.preparation_sha256 {
        return Err("Invalid prepared shader artifact-only result".into());
    }
    for (name,id) in [("request.json",&summary.request_sha256),("preparation.json",&summary.preparation_sha256),
        ("prepared-bundle.json",&summary.bundle_sha256),("compiled/shader-artifacts.json",&summary.compilation.manifest_sha256)]{
        if compilation.files.get(name).is_none_or(|b|digest(b)!=*id){return Err("Prepared output metadata digest mismatch".into());}
    }
    if compilation.files.len()!=4+summary.compilation.artifact_count{return Err("Prepared output file count mismatch".into());}
    let bundle=transaction.stage().join("bundle");
    fs::create_dir(&bundle).map_err(|e|e.to_string())?;
    fs::create_dir(bundle.join("compiled")).map_err(|e|e.to_string())?;
    for (name,bytes) in &compilation.files {
        control.checkpoint()?;
        if !matches!(name.as_str(),"request.json"|"preparation.json"|"prepared-bundle.json"|"compiled/shader-artifacts.json") {
            let id=name.strip_prefix("compiled/").and_then(|n|n.strip_suffix(".spv"))
                .filter(|n|valid_fingerprint(n)).ok_or("Invalid prepared shader artifact filename")?;
            if digest(bytes)!=id{return Err("Prepared output binary digest mismatch".into());}
        }
        write_new(&bundle,name,bytes)?;
    }
    write_new(transaction.stage(),MARKER,OWNER)?;
    let report=PreparedShaderArtifactReport{out_dir:destination.clone(),bundle_dir:destination.join("bundle"),
        index:destination.join("bundle/prepared-bundle.json"),summary:compilation.summary};
    control.advance(BuildStage::Publishing)?;
    transaction.publish()?;
    Ok(report)
}

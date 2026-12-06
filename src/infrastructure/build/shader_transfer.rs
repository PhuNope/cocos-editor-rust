//! Verify the complete trusted delivery source, then probe only required
//! cache objects. The cache is read-only and need not be a delivery store.
use std::{fs, io::ErrorKind, path::Path};
use crate::application::{build::BuildControl, shader_transfer::{
    CacheState, ShaderTransferPlan, TransferScope, required_inventory, plan_transfer}};
use crate::infrastructure::{shader_artifacts::MAX_JSON, shader_discovery::digest, web_compilation::read_plain};
use super::shader_delivery::verify_shader_delivery;

fn probe(cache: Option<&Path>, id: &str, len: u64, control: &BuildControl) -> Result<CacheState,String> {
    control.checkpoint()?;
    let Some(cache)=cache else { return Ok(CacheState::Missing); };
    let path=cache.join(id);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind()==ErrorKind::NotFound => return Ok(CacheState::Missing),
        Err(e) => return Err(format!("Cannot inspect cache object {id}: {e}")),
        Ok(m) if !m.file_type().is_file() || m.len()!=len => return Ok(CacheState::Invalid),
        Ok(_) => {}
    }
    match read_plain(&path,len) {
        Ok(bytes) if bytes.len() as u64==len && digest(&bytes)==id => Ok(CacheState::Verified),
        // A concurrent modification or unreadable file is not proof of reuse.
        _ => Ok(CacheState::Invalid),
    }
}

pub fn plan_shader_transfer(source:&Path, manifest_sha:&str, scope:&TransferScope,
    cache:Option<&Path>, control:&BuildControl)->Result<ShaderTransferPlan,String>{
    control.checkpoint()?;
    scope.validate()?;
    if let Some(cache)=cache {
        if !cache.is_absolute() || !fs::symlink_metadata(cache).map_err(|e|format!("Cache directory: {e}"))?.file_type().is_dir() {
            return Err("Expected an existing absolute plain cache object directory".into());
        }
    }
    let manifest=verify_shader_delivery(source,manifest_sha,control)?;
    let inventory=required_inventory(&manifest,scope)?;
    let bytes=read_plain(&source.join("shader-delivery.json"),MAX_JSON)?;
    if digest(&bytes)!=manifest_sha{return Err("Delivery manifest changed during transfer planning".into());}
    let report=plan_transfer(&manifest,manifest_sha,scope,inventory,bytes.len() as u64,
        |id,len|probe(cache,id,len,control))?;
    control.checkpoint()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    #[test]
    fn cache_probe_checks_bytes_not_just_filename_and_size(){
        let run=RunDirectory::create().unwrap();
        let id=digest(b"shader");
        let control=BuildControl::default();
        assert_eq!(probe(Some(&run.0),&id,6,&control).unwrap(),CacheState::Missing);
        let file=run.0.join(&id);
        fs::write(&file,b"shader").unwrap();
        assert_eq!(probe(Some(&run.0),&id,6,&control).unwrap(),CacheState::Verified);
        fs::write(&file,b"broken").unwrap();
        assert_eq!(probe(Some(&run.0),&id,6,&control).unwrap(),CacheState::Invalid);
        assert_eq!(fs::read(&file).unwrap(),b"broken");
        fs::write(&file,b"x").unwrap();
        assert_eq!(probe(Some(&run.0),&id,6,&control).unwrap(),CacheState::Invalid);
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        assert_eq!(probe(Some(&run.0),&id,6,&control).unwrap(),CacheState::Invalid);
        #[cfg(unix)] {
            fs::remove_dir(&file).unwrap();
            let other=run.0.join("other");
            fs::write(&other,b"shader").unwrap();
            std::os::unix::fs::symlink(&other,&file).unwrap();
            assert_eq!(probe(Some(&run.0),&id,6,&control).unwrap(),CacheState::Invalid);
        }
        control.cancel();
        assert!(probe(Some(&run.0),&id,6,&control).is_err());
    }
}

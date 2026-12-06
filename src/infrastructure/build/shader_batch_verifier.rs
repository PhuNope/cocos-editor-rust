//! Offline integrity verification of an entire published shader build.
use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
use serde_json::Value;
use crate::application::{build::BuildControl,semantic_generation::valid_fingerprint,shader_batch::ShaderBatchIndex};
use crate::infrastructure::{shader_discovery::digest,shader_artifacts::MAX_JSON,
    prepared_shader_bundle::verify_published_bundle,web_compilation::read_plain};
use super::shader_batches::{OWNER,MARKER,MAX_GROUPS,MAX_BINARIES,MAX_LOGICAL,MAX_UNIQUE};

fn exact_entries(dir:&Path,files:&[&str],dirs:&[&str])->Result<(),String>{
    if !fs::symlink_metadata(dir).map_err(|e|e.to_string())?.file_type().is_dir(){
        return Err("Expected plain shader aggregate directory".into());
    }
    let mut expected:BTreeMap<&str,bool>=files.iter().map(|n|(*n,false)).chain(dirs.iter().map(|n|(*n,true))).collect();
    for entry in fs::read_dir(dir).map_err(|e|e.to_string())?{
        let e=entry.map_err(|e|e.to_string())?;
        let name=e.file_name().into_string().map_err(|_|"Invalid shader aggregate filename")?;
        let kind=e.file_type().map_err(|e|e.to_string())?;
        match expected.remove(name.as_str()){
            Some(true) if kind.is_dir()=>{},
            Some(false) if kind.is_file()=>{},
            _=>return Err("Unexpected shader aggregate entry".into()),
        }
    }
    if !expected.is_empty(){return Err("Missing shader aggregate entry".into());}
    Ok(())
}
/// The expected digest must come from a trusted build report or delivery
/// manifest, not from the same untrusted directory being verified.
pub fn verify_shader_batches(dir:&Path,expected_sha256:&str,control:&BuildControl)->Result<ShaderBatchIndex,String>{
    control.checkpoint()?;
    if !dir.is_absolute()||!valid_fingerprint(expected_sha256){return Err("Invalid shader aggregate verification input".into());}
    exact_entries(dir,&[MARKER,"discovery.json","shader-batches.json"],&["batches"])?;
    if read_plain(&dir.join(MARKER),OWNER.len() as u64)?!=OWNER{return Err("Invalid shader aggregate owner marker".into());}
    let bytes=read_plain(&dir.join("shader-batches.json"),MAX_JSON)?;
    if digest(&bytes)!=expected_sha256{return Err("Shader aggregate index SHA-256 mismatch".into());}
    let index:ShaderBatchIndex=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    if index.version!=1||index.status!="shader-batches-published"||index.target!="linux-vulkan"
        ||index.build_qualified||index.runtime_qualified||index.batches.is_empty()||index.batches.len()>MAX_GROUPS
        ||index.unique_binary_count>MAX_BINARIES||index.unique_binary_bytes>MAX_UNIQUE||index.logical_binary_bytes>MAX_LOGICAL
        ||[&index.toolchain_sha256,&index.catalog_sha256,&index.discovery_sha256,&index.discovery_fingerprint]
            .iter().any(|s|!valid_fingerprint(s)){
        return Err("Invalid shader aggregate identity or bounds".into());
    }
    let discovery=read_plain(&dir.join("discovery.json"),MAX_JSON)?;
    if digest(&discovery)!=index.discovery_sha256{return Err("Shader aggregate discovery SHA-256 mismatch".into());}
    let raw:Value=serde_json::from_slice(&discovery).map_err(|e|e.to_string())?;
    let d=&raw["discovery"];
    if raw["version"].as_u64()!=Some(1)||raw["catalogSha256"]!=index.catalog_sha256
        ||d["version"].as_u64()!=Some(1)||d["status"]!="variants-discovered"||d["buildQualified"].as_bool()!=Some(false)
        ||d["fingerprint"]!=index.discovery_fingerprint||d["request"]["toolchainSha256"]!=index.toolchain_sha256
        ||d["request"]["features"]["target"]!=index.target{
        return Err("Shader aggregate discovery identity mismatch".into());
    }
    let groups=d["groups"].as_array().ok_or("Missing aggregate discovery groups")?;
    if groups.len()!=index.batches.len()||d["counts"]["uniquePassVariants"].as_u64()!=Some(groups.len() as u64){
        return Err("Shader aggregate group count mismatch".into());
    }
    let mut map=BTreeMap::new();
    for group in groups{
        let key=group["key"].as_str().filter(|s|valid_fingerprint(s)).ok_or("Invalid discovered group key")?;
        if map.insert(key,group).is_some(){return Err("Duplicate discovered group".into());}
    }
    let mut keys=BTreeSet::new();
    let mut previous="";
    for entry in &index.batches{
        if entry.group_key.as_str()<=previous||!map.contains_key(entry.group_key.as_str())
            ||[&entry.group_key,&entry.bundle_sha256,&entry.request_sha256,&entry.preparation_sha256,&entry.manifest_sha256]
                .iter().any(|s|!valid_fingerprint(s))
            ||entry.stage_count==0||entry.stage_count>2048||entry.artifact_count==0||entry.artifact_count>2048
            ||entry.pipeline_count==0||entry.pipeline_count>1024||entry.binary_bytes>64*1024*1024{
            return Err("Invalid shader aggregate batch entry".into());
        }
        previous=&entry.group_key;keys.insert(previous);
    }
    let names:Vec<_>=keys.iter().copied().collect();
    let root=dir.join("batches");
    exact_entries(&root,&[],&names)?;
    let mut binaries=BTreeMap::new();
    let mut logical=0u64;
    let mut unique=0u64;
    let mut output_bytes=0u64;
    for entry in &index.batches{
        control.checkpoint()?;
        let batch=root.join(&entry.group_key);
        let group=map[entry.group_key.as_str()];
        logical=logical.checked_add(entry.binary_bytes).ok_or("Shader aggregate byte overflow")?;
        if logical>MAX_LOGICAL{return Err("Shader aggregate logical byte budget exceeded".into());}
        // Charge metadata plus binary bytes before expensive readback.
        for name in ["request.json","preparation.json","prepared-bundle.json","compiled/shader-artifacts.json"]{
            let m=fs::symlink_metadata(batch.join(name)).map_err(|e|e.to_string())?;
            if !m.file_type().is_file()||m.len()>MAX_JSON{return Err("Invalid aggregate batch metadata".into());}
            output_bytes=output_bytes.checked_add(m.len()).ok_or("Shader aggregate byte overflow")?;
        }
        if output_bytes.checked_add(logical).is_none_or(|n|n>MAX_LOGICAL){return Err("Shader aggregate output budget exceeded".into());}
        for (id,len) in verify_published_bundle(&batch,entry,&index,group,control)?{
            match binaries.insert(id,len){
                Some(old) if old!=len=>return Err("Conflicting shader aggregate binary size".into()),
                Some(_)=>{},
                None=>unique=unique.checked_add(len).ok_or("Shader aggregate unique byte overflow")?,
            }
            if binaries.len()>MAX_BINARIES||unique>MAX_UNIQUE{return Err("Shader aggregate unique binary budget exceeded".into());}
        }
    }
    if binaries.len()!=index.unique_binary_count||unique!=index.unique_binary_bytes||logical!=index.logical_binary_bytes{
        return Err("Shader aggregate binary accounting mismatch".into());
    }
    control.checkpoint()?;
    Ok(index)
}

//! Integrity boundary for prepared shader bundles. Engine verifies semantic
//! mapping and PSO hashes; Rust independently pins bytes, closure and identities.
use std::{collections::{BTreeMap,BTreeSet}, fs, path::Path};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use crate::application::{build::BuildControl, semantic_generation::valid_fingerprint,
    shader_discovery::PreparedShaderBatch, shader_compilation::{PreparedShaderCompilation,PreparedShaderCompileSummary,ShaderCompileSummary}};
use super::{shader_artifacts::{MAX_JSON,expected_request,verify_shader_compilation,verify_published_artifacts},
    shader_discovery::digest,web_compilation::read_plain};
const MAX_TOTAL:u64=64*1024*1024;

fn value(bytes:&[u8])->Result<Value,String>{
    serde_json::from_slice(bytes).map_err(|e|e.to_string())
}
fn hash_field(v:&Value,key:&str)->Result<String,String>{
    v[key].as_str().filter(|s|valid_fingerprint(s)).map(str::to_owned)
        .ok_or_else(||format!("Invalid prepared shader {key}"))
}
pub(super) fn decode_summary(mut wire:Value)->Result<PreparedShaderCompileSummary,String>{
    let bundle_sha256=hash_field(&wire,"bundleSha256")?;
    let request_sha256=hash_field(&wire,"requestSha256")?;
    let preparation_sha256=hash_field(&wire,"preparationSha256")?;
    let obj=wire.as_object_mut().ok_or("Expected prepared compiler result")?;
    for key in ["bundleSha256","requestSha256","preparationSha256"] {obj.remove(key);}
    let compilation:ShaderCompileSummary=serde_json::from_value(wire).map_err(|e|e.to_string())?;
    if !valid_fingerprint(&compilation.manifest_sha256) {return Err("Invalid compiled manifest digest".into());}
    Ok(PreparedShaderCompileSummary{bundle_sha256,request_sha256,preparation_sha256,compilation})
}
pub(super) fn verify_response(summary:&PreparedShaderCompileSummary,actual:Value)->Result<(),String>{
    let mut expected=serde_json::to_value(&summary.compilation).map_err(|e|e.to_string())?;
    let obj=expected.as_object_mut().ok_or("Expected shader summary")?;
    obj.remove("metrics");
    for (key,id) in [("bundleSha256",&summary.bundle_sha256),("requestSha256",&summary.request_sha256),
        ("preparationSha256",&summary.preparation_sha256)] {
        obj.insert(key.to_owned(),Value::String(id.clone()));
    }
    if actual!=expected {return Err("Prepared bundle verification response mismatch".into());}
    Ok(())
}
pub(super) fn validate_input(input:&PreparedShaderBatch,control:&BuildControl)->Result<(),String>{
    control.checkpoint()?;
    let s=&input.summary;
    if input.preparation_json.is_empty() || input.preparation_json.len() as u64>MAX_JSON
        || digest(&input.request_json)!=s.request_sha256 || digest(&input.preparation_json)!=s.preparation_sha256
        || s.build_qualified || s.runtime_qualified || s.target!="linux-vulkan" {
        return Err("Prepared input metadata identity mismatch".into());
    }
    let expected=expected_request(&input.request_json)?;
    let request=value(&input.request_json)?;
    let provenance=value(&input.preparation_json)?;
    if expected.toolchain!=s.toolchain_sha256 || provenance["version"].as_u64()!=Some(1)
        || hash_field(&provenance,"requestSha256")?!=s.request_sha256
        || hash_field(&provenance,"catalogSha256")?!=s.catalog_sha256
        || hash_field(&provenance,"discoveryFingerprint")?!=s.discovery_fingerprint
        || hash_field(&provenance,"groupKey")?!=s.group_key
        || hash_field(&provenance,"sourceFingerprint")?!=s.source_fingerprint {
        return Err("Prepared input provenance mismatch".into());
    }
    let entries=request["pipelineManifest"]["pipelines"].as_array().ok_or("Missing prepared pipelines")?;
    if entries.len()!=s.pipeline_count {return Err("Prepared pipeline count mismatch".into());}
    let mut sizes=BTreeMap::new();
    let artifacts=request["artifactManifest"]["artifacts"].as_array().ok_or("Missing prepared artifacts")?;
    if artifacts.is_empty()||artifacts.len()>4096 {return Err("Invalid prepared artifact count".into());}
    for artifact in artifacts {
        let id=hash_field(artifact,"sha256")?;
        let size=artifact["bytes"].as_u64().filter(|n|*n>0&&*n<=MAX_JSON).ok_or("Invalid prepared artifact size")?;
        if sizes.insert(id,Some(size)).is_some(){return Err("Duplicate prepared artifact".into());}
    }
    sizes.entry(hash_field(&request["effectDescriptor"],"sha256")?).or_insert(None);
    if sizes.len()!=input.sources.len() || sizes.len()!=s.source_count {return Err("Prepared input source closure mismatch".into());}
    let mut total=0u64;
    for (id,size) in sizes {
        control.checkpoint()?;
        let bytes=input.sources.get(&id).ok_or("Missing prepared source")?;
        let len=bytes.len() as u64;
        if len==0||len>MAX_JSON||size.is_some_and(|n|n!=len)||digest(bytes)!=id {
            return Err("Prepared input source size or SHA-256 mismatch".into());
        }
        total=total.checked_add(len).ok_or("Prepared source budget overflow")?;
        if total>MAX_TOTAL {return Err("Prepared source budget exceeded".into());}
    }
    if total!=s.source_bytes {return Err("Prepared source byte count mismatch".into());}
    Ok(())
}
#[derive(Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Index {
    version:u32,status:String,target:String,build_qualified:bool,runtime_qualified:bool,
    request_sha256:String,preparation_sha256:String,manifest_sha256:String,
}
fn exact_bundle_entries(dir:&Path)->Result<(),String>{
    if !fs::symlink_metadata(dir).map_err(|e|e.to_string())?.file_type().is_dir(){
        return Err("Expected plain prepared bundle directory".into());
    }
    let expected=BTreeSet::from(["request.json","preparation.json","prepared-bundle.json","compiled"]);
    let mut actual=BTreeSet::new();
    for entry in fs::read_dir(dir).map_err(|e|e.to_string())?{
        let entry=entry.map_err(|e|e.to_string())?;
        let name=entry.file_name().into_string().map_err(|_|"Invalid bundle filename")?;
        let kind=entry.file_type().map_err(|e|e.to_string())?;
        if !expected.contains(name.as_str())||if name=="compiled"{!kind.is_dir()}else{!kind.is_file()}{
            return Err("Unexpected prepared bundle entry".into());
        }
        actual.insert(name);
    }
    if actual.len()!=expected.len(){return Err("Incomplete prepared bundle".into());}
    Ok(())
}
pub(super) fn verify_bundle(dir:&Path,input:&PreparedShaderBatch,summary:PreparedShaderCompileSummary,
    control:&BuildControl)->Result<PreparedShaderCompilation,String>{
    control.checkpoint()?;
    exact_bundle_entries(dir)?;
    let index_bytes=read_plain(&dir.join("prepared-bundle.json"),MAX_JSON)?;
    if digest(&index_bytes)!=summary.bundle_sha256 {return Err("Prepared bundle index SHA-256 mismatch".into());}
    let index:Index=serde_json::from_slice(&index_bytes).map_err(|e|e.to_string())?;
    if index.version!=1||index.status!="prepared-shaders-published"||index.target!="linux-vulkan"
        ||index.build_qualified||index.runtime_qualified||index.request_sha256!=summary.request_sha256
        ||index.preparation_sha256!=summary.preparation_sha256||index.manifest_sha256!=summary.compilation.manifest_sha256
        ||summary.request_sha256!=input.summary.request_sha256||summary.preparation_sha256!=input.summary.preparation_sha256
        ||summary.compilation.toolchain_sha256!=input.summary.toolchain_sha256 {
        return Err("Prepared bundle index identity mismatch".into());
    }
    let request=read_plain(&dir.join("request.json"),MAX_JSON)?;
    let provenance=read_plain(&dir.join("preparation.json"),MAX_JSON)?;
    if request!=input.request_json||provenance!=input.preparation_json
        ||digest(&request)!=summary.request_sha256||digest(&provenance)!=summary.preparation_sha256 {
        return Err("Prepared bundle metadata snapshot mismatch".into());
    }
    let expected=expected_request(&request)?;
    let compiled=verify_shader_compilation(&dir.join("compiled"),&expected,summary.compilation.clone(),control)?;
    verify_dynamic_mapping(&request,&compiled.files)?;
    let mut files=BTreeMap::from([("request.json".to_owned(),request),("preparation.json".to_owned(),provenance),
        ("prepared-bundle.json".to_owned(),index_bytes)]);
    for (name,bytes) in compiled.files {files.insert(format!("compiled/{name}"),bytes);}
    control.checkpoint()?;
    Ok(PreparedShaderCompilation{summary,files})
}

fn verify_dynamic_mapping(request:&[u8],files:&BTreeMap<String,Vec<u8>>)->Result<(),String>{
    // Independently match each request pipeline to the compiled dynamic
    // flags; Engine verify-prepared checks the full draw recipe mapping.
    let request_value=value(request)?;
    let entries=request_value["pipelineManifest"]["pipelines"].as_array().ok_or("Missing request pipelines")?;
    let flags=|p:&Value|->Result<u64,String>{
        match p.get("dynamicStates"){None=>Ok(0),Some(v)=>v.as_u64().filter(|n|*n<=50&&(*n&!50)==0)
            .ok_or_else(||"Invalid dynamic pipeline flags".into())}
    };
    let mut requested=BTreeMap::new();
    for entry in entries {
        let p=&entry["pipeline"];
        let id=p["id"].as_str().ok_or("Missing request pipeline id")?;
        requested.insert(id,flags(p)?);
    }
    let manifest=value(files.get("shader-artifacts.json").ok_or("Missing compiled manifest")?)?;
    for pipeline in manifest["pipelines"].as_array().ok_or("Missing compiled pipelines")? {
        let actual=flags(&pipeline["descriptor"])?;
        for consumer in pipeline["consumers"].as_array().ok_or("Missing compiled consumers")? {
            let id=consumer["id"].as_str().ok_or("Missing compiled consumer id")?;
            if requested.remove(id)!=Some(actual) {return Err("Compiled dynamic state mapping mismatch".into());}
        }
    }
    if !requested.is_empty(){return Err("Incomplete prepared dynamic mapping".into());}
    Ok(())
}

/// Reopen exact pinned bytes without source snapshots or compiler process.
pub(super) fn verify_published_bundle(dir:&Path,entry:&crate::application::shader_batch::ShaderBatchEntry,
    aggregate:&crate::application::shader_batch::ShaderBatchIndex,group:&Value,control:&BuildControl)
    ->Result<BTreeMap<String,u64>,String>{
    let files=read_published_bundle(dir,entry,aggregate,group,control)?;
    let mut result=BTreeMap::new();
    for (name,bytes) in files {
        if let Some(id)=name.strip_prefix("compiled/").and_then(|n|n.strip_suffix(".spv")) {
            result.insert(id.to_owned(),bytes.len() as u64);
        }
    }
    Ok(result)
}

/// Read exactly the same verified files used by offline verification, retaining
/// the snapshots for a new independent staged publication.
pub(super) fn read_published_bundle(dir:&Path,entry:&crate::application::shader_batch::ShaderBatchEntry,
    aggregate:&crate::application::shader_batch::ShaderBatchIndex,group:&Value,control:&BuildControl)
    ->Result<BTreeMap<String,Vec<u8>>,String>{
    control.checkpoint()?;
    exact_bundle_entries(dir)?;
    let index_bytes=read_plain(&dir.join("prepared-bundle.json"),MAX_JSON)?;
    if digest(&index_bytes)!=entry.bundle_sha256{return Err("Published bundle index SHA-256 mismatch".into());}
    let index:Index=serde_json::from_slice(&index_bytes).map_err(|e|e.to_string())?;
    if index.version!=1||index.status!="prepared-shaders-published"||index.target!=aggregate.target
        ||index.build_qualified||index.runtime_qualified||index.request_sha256!=entry.request_sha256
        ||index.preparation_sha256!=entry.preparation_sha256||index.manifest_sha256!=entry.manifest_sha256{
        return Err("Published bundle index identity mismatch".into());
    }
    let request=read_plain(&dir.join("request.json"),MAX_JSON)?;
    let provenance=read_plain(&dir.join("preparation.json"),MAX_JSON)?;
    if digest(&request)!=entry.request_sha256||digest(&provenance)!=entry.preparation_sha256{
        return Err("Published bundle metadata SHA-256 mismatch".into());
    }
    let expected=expected_request(&request)?;
    let req=value(&request)?;
    let prov=value(&provenance)?;
    if expected.toolchain!=aggregate.toolchain_sha256||prov["version"].as_u64()!=Some(1)
        ||prov["requestSha256"]!=entry.request_sha256||prov["catalogSha256"]!=aggregate.catalog_sha256
        ||prov["discoveryFingerprint"]!=aggregate.discovery_fingerprint||prov["groupKey"]!=entry.group_key
        ||!valid_fingerprint(prov["sourceFingerprint"].as_str().unwrap_or(""))
        ||req["effectDescriptor"]["package"]!=group["owner"]{
        return Err("Published batch provenance identity mismatch".into());
    }
    verify_group_mapping(&req,&prov,group)?;
    let files=verify_published_artifacts(&dir.join("compiled"),&expected,entry,control)?;
    verify_dynamic_mapping(&request,&files)?;
    let mut result=BTreeMap::from([("request.json".to_owned(),request),
        ("preparation.json".to_owned(),provenance),("prepared-bundle.json".to_owned(),index_bytes)]);
    for (name,bytes) in files {
        result.insert(format!("compiled/{name}"),bytes);
    }
    control.checkpoint()?;
    Ok(result)
}
/// Rebind only the wrapper metadata; the compiled manifest and binaries
/// are immutable. Call only with snapshots from read_published_bundle and
/// a fresh prepared input. Engine verify-prepared must accept the staged
/// result before publication.
pub(super) fn rebind_provenance(files:&mut BTreeMap<String,Vec<u8>>,
    old:&crate::application::shader_batch::ShaderBatchEntry,input:&PreparedShaderBatch,control:&BuildControl)
    ->Result<Option<crate::application::shader_batch::ShaderBatchEntry>,String>{
    validate_input(input,control)?;
    if old.request_sha256!=input.summary.request_sha256 {return Ok(None);}
    if files.get("request.json")!=Some(&input.request_json){
        return Err("Reused request digest matched but bytes differ".into());
    }
    let previous=value(files.get("preparation.json").ok_or("Missing prior provenance")?)?;
    if previous["sourceFingerprint"].as_str()!=Some(input.summary.source_fingerprint.as_str()){
        return Ok(None);
    }
    let raw=files.get("prepared-bundle.json").ok_or("Missing prior bundle index")?;
    if digest(raw)!=old.bundle_sha256{return Err("Prior bundle index mismatch".into());}
    let mut index:Index=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
    if index.request_sha256!=old.request_sha256||index.preparation_sha256!=old.preparation_sha256
        ||index.manifest_sha256!=old.manifest_sha256{return Err("Prior bundle receipt mismatch".into());}
    index.preparation_sha256=input.summary.preparation_sha256.clone();
    let bytes=serde_json::to_vec(&index).map_err(|e|e.to_string())?;
    let mut entry=old.clone();
    entry.group_key=input.summary.group_key.clone();
    entry.preparation_sha256=index.preparation_sha256;
    entry.bundle_sha256=digest(&bytes);
    files.insert("preparation.json".into(),input.preparation_json.clone());
    files.insert("prepared-bundle.json".into(),bytes);
    control.checkpoint()?;
    Ok(Some(entry))
}
fn consumer_identity(v:&Value)->Result<(String,String,String),String>{
    let token=|k:&str|v[k].as_str().filter(|s|!s.is_empty()&&s.len()<=256).map(str::to_owned)
        .ok_or("Invalid published consumer identity".to_owned());
    let kind=token("kind")?;
    if !matches!(kind.as_str(),"material"|"retained"){return Err("Invalid published consumer kind".into());}
    Ok((kind,token("package")?,token("id")?))
}
fn verify_group_mapping(req:&Value,prov:&Value,group:&Value)->Result<(),String>{
    let mode=prov["mode"].as_str().ok_or("Missing preparation mode")?;
    if !matches!(mode,"reflected"|"material"|"ui-mask"|"dynamic-material"|"dynamic-ui-mask"){
        return Err("Invalid published preparation mode".into());
    }
    let masked=matches!(mode,"ui-mask"|"dynamic-ui-mask");
    let dynamic=matches!(mode,"dynamic-material"|"dynamic-ui-mask");
    let pipelines=req["pipelineManifest"]["pipelines"].as_array().ok_or("Missing published pipelines")?;
    let mut ids=BTreeSet::new();
    for p in pipelines{
        if p["technique"]!=group["technique"]||p["pass"]!=group["pass"]{
            return Err("Published batch pass mismatch".into());
        }
        ids.insert(p["pipeline"]["id"].as_str().ok_or("Missing pipeline identity")?);
    }
    let expected=group["consumers"].as_array().ok_or("Missing discovered consumers")?
        .iter().map(consumer_identity).collect::<Result<BTreeSet<_>,_>>()?;
    let variants=prov["variants"].as_array().ok_or("Missing published variants")?;
    let mut seen=BTreeSet::new();
    let mut used=BTreeSet::new();
    let mut mapped=BTreeSet::new();
    for v in variants{
        let id=v["pipelineId"].as_str().ok_or("Missing published pipeline ID")?;
        if !ids.contains(id)||!mapped.insert(id){return Err("Invalid published variant mapping".into());}
        let consumers=v["consumers"].as_array().filter(|c|!c.is_empty()).ok_or("Missing published consumers")?;
        for c in consumers{
            let identity=consumer_identity(c)?;
            let obj=c.as_object().ok_or("Invalid published consumer")?;
            if obj.len()!=3+usize::from(masked)+usize::from(dynamic)||obj.contains_key("drawState")!=dynamic
                ||obj.contains_key("mask")!=masked||dynamic&&!c["drawState"].is_object(){
                return Err("Invalid published consumer fields".into());
            }
            let (stage,depth)=if masked{
                let stage=c["mask"]["stage"].as_str().ok_or("Missing mask stage")?;
                let depth=c["mask"]["depth"].as_u64().ok_or("Missing mask depth")?;
                if !matches!(stage,"disabled"|"clear"|"clear-inverted"|"enter"|"enter-inverted"|"enabled")
                    ||if stage=="disabled"{depth!=0}else{!(1..=8).contains(&depth)}{
                    return Err("Invalid published mask stage".into());
                }
                (stage.to_owned(),depth)
            }else{(String::new(),0)};
            if !expected.contains(&identity)||used.len()>=16384||!used.insert((identity.clone(),stage,depth)){
                return Err("Invalid or duplicate published consumer use".into());
            }
            seen.insert(identity);
        }
    }
    if mapped!=ids||seen!=expected||seen.is_empty(){return Err("Incomplete published consumer coverage".into());}
    Ok(())
}

//! One staged transaction for all discovered shader groups. Keep exact
//! Engine bundles independently verifiable; hard-link identical binaries
//! only inside this private staging directory, never to previous builds/cache.
use std::{collections::BTreeMap,fs::{self,OpenOptions},io::{ErrorKind,Write},path::{Path,PathBuf}};
use serde_json::Value;
use crate::application::{
    build::{BuildControl,BuildStage},semantic_generation::valid_fingerprint,
    shader_batch::{ShaderBatchEntry,ShaderBatchIndex,ShaderBatchReport,ShaderGroupPolicy},
    shader_catalog::ShaderCatalogSnapshot,
    shader_compilation::PreparedShaderCompiler,
    shader_discovery::{ShaderDiscoveryService,ShaderPreparationService,ShaderPreparationSelection},
};
use crate::infrastructure::{shader_catalog::with_shader_catalog_input,shader_discovery::digest,
    shader_artifacts::MAX_JSON,prepared_shader_bundle::{verify_bundle,read_published_bundle,rebind_provenance},web_compilation::read_plain};
use super::output::StagedOutput;
pub(super) const OWNER:&[u8]=b"cocos-shader-batches-v1\n";
pub(super) const MARKER:&str=".cocos-shader-batches";
pub(super) const MAX_GROUPS:usize=256;
pub(super) const MAX_LOGICAL:u64=512*1024*1024;
pub(super) const MAX_UNIQUE:u64=256*1024*1024;
pub(super) const MAX_BINARIES:usize=8192;

fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    OpenOptions::new().write(true).create_new(true).open(path)
        .and_then(|mut f|f.write_all(bytes)).map_err(|e|format!("Write shader batch {}: {e}",path.display()))
}
fn owned(path:&Path)->Result<(),String>{
    match fs::symlink_metadata(path){
        Err(e) if e.kind()==ErrorKind::NotFound=>Ok(()),
        Ok(m) if m.file_type().is_dir()&&read_plain(&path.join(MARKER),OWNER.len() as u64).ok().as_deref()==Some(OWNER)=>Ok(()),
        _=>Err("Refusing to replace unowned shader batch output".into()),
    }
}
fn checked_add(total:&mut u64,n:u64,limit:u64)->Result<(),String>{
    *total=total.checked_add(n).ok_or("Shader batch byte count overflow")?;
    if *total>limit{return Err("Shader batch byte budget exceeded".into());}
    Ok(())
}
#[derive(Default)]
struct BinaryPool{
    entries:BTreeMap<String,(PathBuf,u64)>,
    unique_bytes:u64,
    logical_bytes:u64,
    output_bytes:u64,
    links:usize,
    copies:usize,
}
impl BinaryPool{
    fn stage(&mut self,dir:&Path,files:&BTreeMap<String,Vec<u8>>,control:&BuildControl)->Result<(),String>{
        fs::create_dir(dir).map_err(|e|e.to_string())?;
        fs::create_dir(dir.join("compiled")).map_err(|e|e.to_string())?;
        for (name,bytes) in files{
            control.checkpoint()?;
            let len=bytes.len() as u64;
            checked_add(&mut self.output_bytes,len,MAX_LOGICAL)?;
            let path=dir.join(name);
            if matches!(name.as_str(),"request.json"|"preparation.json"|"prepared-bundle.json"|"compiled/shader-artifacts.json"){
                if len==0||len>MAX_JSON{return Err("Invalid shader batch metadata size".into());}
                write_new(&path,bytes)?;
                continue;
            }
            let id=name.strip_prefix("compiled/").and_then(|n|n.strip_suffix(".spv"))
                .filter(|n|valid_fingerprint(n)).ok_or("Invalid shader batch file name")?;
            if len<20||len>MAX_JSON||len%4!=0||bytes.get(..4)!=Some(&[3,2,35,7])||digest(bytes)!=id{
                return Err("Invalid shader batch binary".into());
            }
            checked_add(&mut self.logical_bytes,len,MAX_LOGICAL)?;
            if let Some((existing,size))=self.entries.get(id){
                if *size!=len||read_plain(existing,len)?!=*bytes{return Err("Conflicting shared shader binary".into());}
                // Same filesystem staging normally supports hard links.
                // Copy fallback preserves portability and exact bundle format.
                match fs::hard_link(existing,&path){
                    Ok(())=>self.links+=1,
                    Err(_)=>{write_new(&path,bytes)?;self.copies+=1;}
                }
            }else{
                if self.entries.len()>=MAX_BINARIES{return Err("Shader batch binary count limit exceeded".into());}
                checked_add(&mut self.unique_bytes,len,MAX_UNIQUE)?;
                write_new(&path,bytes)?;
                self.entries.insert(id.to_owned(),(path,len));
            }
        }
        Ok(())
    }
}
pub fn publish_shader_batches(project_root:&Path,snapshot:&ShaderCatalogSnapshot,
    discovery:&dyn ShaderDiscoveryService,preparation:&dyn ShaderPreparationService,
    compiler:&dyn PreparedShaderCompiler,policy:&dyn ShaderGroupPolicy,control:&BuildControl)->Result<ShaderBatchReport,String>{
    publish_shader_batches_incremental(project_root,snapshot,discovery,preparation,compiler,policy,None,control)
}

/// A receipt is supplied by the trusted caller, never derived from the previous
/// output itself. Without one this is the existing full compile path.
pub fn publish_shader_batches_incremental(project_root:&Path,snapshot:&ShaderCatalogSnapshot,
    discovery:&dyn ShaderDiscoveryService,preparation:&dyn ShaderPreparationService,
    compiler:&dyn PreparedShaderCompiler,policy:&dyn ShaderGroupPolicy,
    previous_index_sha256:Option<&str>,control:&BuildControl)->Result<ShaderBatchReport,String>{
    control.checkpoint()?;
    if control.stage()!=BuildStage::Queued{return Err("Shader batch build requires fresh build control".into());}
    let root=std::path::absolute(project_root).map_err(|e|e.to_string())?;
    if !root.is_dir(){return Err("Project root must be a directory".into());}
    control.advance(BuildStage::Enumerating)?;
    let destination=root.join("build/shader-batches");
    let transaction=StagedOutput::begin(&destination)?;
    owned(&destination)?;
    let previous=previous_index_sha256.map(|sha|
        super::shader_batch_verifier::verify_shader_batches(&destination,sha,control)
            .map_err(|e|format!("Previous shader batch receipt rejected; use a full compile to rebuild: {e}")))
        .transpose()?;
    // Reopen and pin the old discovery used for old consumer mapping. The
    // new discovery cannot validate the previous provenance after catalog edits.
    let previous_discovery=previous.as_ref().map(|old| -> Result<Value,String> {
        let bytes=read_plain(&destination.join("discovery.json"),MAX_JSON)?;
        if digest(&bytes)!=old.discovery_sha256{return Err("Previous discovery receipt mismatch".into());}
        serde_json::from_slice(&bytes).map_err(|e|e.to_string())
    }).transpose()?;
    let report=with_shader_catalog_input(snapshot,control,|input|{
        let discovered=discovery.discover(input,control)?;
        let summary=&discovered.summary;
        if summary.build_qualified||summary.target!="linux-vulkan"||summary.catalog_sha256!=snapshot.catalog_sha256
            ||!valid_fingerprint(&summary.toolchain_sha256)||!valid_fingerprint(&summary.discovery_fingerprint)
            ||discovered.report_json.len() as u64>MAX_JSON||digest(&discovered.report_json)!=summary.discovery_sha256{
            return Err("Invalid shader batch discovery identity".into());
        }
        let raw:Value=serde_json::from_slice(&discovered.report_json).map_err(|e|e.to_string())?;
        let groups=raw["discovery"]["groups"].as_array().ok_or("Missing shader groups")?;
        if groups.is_empty()||groups.len()>MAX_GROUPS||groups.len()!=summary.counts.unique_pass_variants{
            return Err("Shader batch group count limit or mismatch".into());
        }
        // Resolve every renderer policy before compiling anything. Sort by
        // group key so input order cannot alter deterministic index bytes.
        let mut selections=BTreeMap::new();
        for group in groups{
            control.checkpoint()?;
            let key=group["key"].as_str().filter(|s|valid_fingerprint(s)).ok_or("Invalid shader group key")?;
            if selections.contains_key(key){return Err("Duplicate shader group key".into());}
            selections.insert(key.to_owned(),policy.resolve(group)?);
        }
        let stage=transaction.stage();
        fs::create_dir(stage.join("batches")).map_err(|e|e.to_string())?;
        write_new(&stage.join("discovery.json"),&discovered.report_json)?;
        let mut pool=BinaryPool::default();
        let mut entries=Vec::with_capacity(selections.len());
        let (mut hits,mut misses,mut reused,mut rebound)=(0usize,0usize,0usize,0usize);
        let total=selections.len();
        control.set_shader_group_progress(0,total);
        control.advance(BuildStage::ShaderCompilation)?;
        for (key,mode) in selections{
            control.checkpoint()?;
            let selection=ShaderPreparationSelection{version:1,catalog_sha256:summary.catalog_sha256.clone(),
                discovery_fingerprint:summary.discovery_fingerprint.clone(),group_key:key.clone(),mode};
            let batch=preparation.prepare(input,&selection,control).map_err(|e|format!("Prepare group {key}: {e}"))?;
            let s=&batch.summary;
            if s.group_key!=key||s.catalog_sha256!=summary.catalog_sha256||s.discovery_fingerprint!=summary.discovery_fingerprint
                ||s.toolchain_sha256!=summary.toolchain_sha256||s.target!=summary.target||s.build_qualified||s.runtime_qualified{
                return Err("Shader batch preparation identity mismatch".into());
            }
            let dir=stage.join("batches").join(&key);
            if let Some(old)=previous.as_ref().filter(|old|old.target==summary.target
                &&old.toolchain_sha256==summary.toolchain_sha256){
                if let Some(entry)=old.batches.iter().find(|e|e.group_key==key&&e.request_sha256==s.request_sha256){
                    let exact=old.catalog_sha256==summary.catalog_sha256
                        &&old.discovery_fingerprint==summary.discovery_fingerprint
                        &&old.discovery_sha256==summary.discovery_sha256
                        &&entry.preparation_sha256==s.preparation_sha256;
                    if exact||compiler.supports_provenance_rebind(){
                        let old_groups=previous_discovery.as_ref().and_then(|v|v["discovery"]["groups"].as_array())
                            .ok_or("Missing previous discovery groups")?;
                        let group=old_groups.iter().find(|g|g["key"].as_str()==Some(key.as_str())).ok_or("Missing prior group")?;
                        let source=destination.join("batches").join(&key);
                        let mut files=read_published_bundle(&source,entry,old,group,control)?;
                        if files.get("request.json")!=Some(&batch.request_json){
                            return Err("Reused shader request does not match fresh bytes".into());
                        }
                        let selected=if exact {
                            if files.get("preparation.json")!=Some(&batch.preparation_json){
                                return Err("Reused shader provenance does not match fresh bytes".into());
                            }
                            Some(entry.clone())
                        }else{
                            rebind_provenance(&mut files,entry,&batch,control)?
                        };
                        if let Some(selected)=selected {
                            pool.stage(&dir,&files,control)?;
                            if !exact {
                                compiler.verify_rebound_bundle(&dir,&selected,control)
                                    .map_err(|e|format!("Verify rebound group {key}: {e}"))?;
                                rebound+=1;
                            }
                            entries.push(selected);
                            reused+=1;
                            control.set_shader_group_progress(entries.len(),total);
                            continue;
                        }
                    }
                }
            }
            let compiled=compiler.compile_prepared(&batch,control).map_err(|e|format!("Compile group {key}: {e}"))?;
            let c=&compiled.summary.compilation;
            if c.build_qualified||c.runtime_qualified||c.toolchain_sha256!=summary.toolchain_sha256||c.target!=summary.target{
                return Err("Shader batch compilation identity mismatch".into());
            }
            pool.stage(&dir,&compiled.files,control)?;
            // Re-read staged bytes through existing independent verifier,
            // including exact files, manifest closure and dynamic flag mapping.
            let verified=verify_bundle(&dir,&batch,compiled.summary.clone(),control)?;
            let c=&verified.summary.compilation;
            hits=hits.checked_add(c.metrics.cache_hits).ok_or("Shader cache counter overflow")?;
            misses=misses.checked_add(c.metrics.cache_misses).ok_or("Shader cache counter overflow")?;
            entries.push(ShaderBatchEntry{group_key:key,bundle_sha256:verified.summary.bundle_sha256,
                request_sha256:verified.summary.request_sha256,preparation_sha256:verified.summary.preparation_sha256,
                manifest_sha256:c.manifest_sha256.clone(),stage_count:c.stage_count,pipeline_count:c.pipeline_count,
                artifact_count:c.artifact_count,binary_bytes:c.binary_bytes});
            control.set_shader_group_progress(entries.len(),total);
        }
        control.advance(BuildStage::WritingArtifacts)?;
        let index=ShaderBatchIndex{version:1,status:"shader-batches-published".into(),target:summary.target.clone(),
            toolchain_sha256:summary.toolchain_sha256.clone(),catalog_sha256:summary.catalog_sha256.clone(),
            discovery_sha256:summary.discovery_sha256.clone(),discovery_fingerprint:summary.discovery_fingerprint.clone(),
            build_qualified:false,runtime_qualified:false,batches:entries,unique_binary_count:pool.entries.len(),
            unique_binary_bytes:pool.unique_bytes,logical_binary_bytes:pool.logical_bytes};
        let bytes=serde_json::to_vec(&index).map_err(|e|e.to_string())?;
        if bytes.len() as u64>MAX_JSON{return Err("Shader batch index budget exceeded".into());}
        write_new(&stage.join(MARKER),OWNER)?;
        write_new(&stage.join("shader-batches.json"),&bytes)?;
        super::shader_batch_verifier::verify_shader_batches(stage,&digest(&bytes),control)?;
        control.checkpoint()?;
        Ok(ShaderBatchReport{out_dir:destination.clone(),index_sha256:digest(&bytes),index,
            cache_hits:hits,cache_misses:misses,reused_groups:reused,rebound_groups:rebound,hard_linked_files:pool.links,copied_duplicate_files:pool.copies})
    })?;
    control.advance(BuildStage::Publishing)?;
    transaction.publish()?;
    Ok(report)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    use crate::application::shader_compilation::{PreparedShaderCompilation,PreparedShaderCompileSummary,ShaderCompileSummary,ShaderCompileMetrics};
    #[test]
    fn same_binary_is_deduplicated_without_changing_bundle_bytes(){
        let run=RunDirectory::create().unwrap();
        let mut binary=vec![0u8;20];binary[..4].copy_from_slice(&[3,2,35,7]);
        let id=digest(&binary);
        let summary=PreparedShaderCompileSummary{bundle_sha256:"a".repeat(64),request_sha256:"b".repeat(64),preparation_sha256:"c".repeat(64),
            compilation:ShaderCompileSummary{manifest_sha256:"d".repeat(64),target:"linux-vulkan".into(),binary_format:"spirv-vulkan1.1".into(),
                build_qualified:false,runtime_qualified:false,toolchain_sha256:"e".repeat(64),pipeline_fingerprint:"f".repeat(64),
                stage_count:1,artifact_count:1,pipeline_count:1,binary_bytes:20,metrics:ShaderCompileMetrics{
                    cache_hits:0,cache_misses:1,unique_stages:1,unique_binaries:1,binary_bytes:20,stage_processing_ms:0.0}}};
        let name=format!("compiled/{id}.spv");
        let c=PreparedShaderCompilation{summary,files:BTreeMap::from([(name.clone(),binary.clone())])};
        let mut pool=BinaryPool::default();
        let control=BuildControl::default();
        pool.stage(&run.0.join("a"),&c.files,&control).unwrap();
        pool.stage(&run.0.join("b"),&c.files,&control).unwrap();
        assert_eq!(pool.entries.len(),1);assert_eq!(pool.unique_bytes,20);assert_eq!(pool.logical_bytes,40);
        assert_eq!(pool.links+pool.copies,1);
        assert_eq!(fs::read(run.0.join("b").join(&name)).unwrap(),binary);
        let mut corrupt=c;corrupt.files.get_mut(&name).unwrap()[19]^=1;
        assert!(pool.stage(&run.0.join("c"),&corrupt.files,&control).is_err());
        assert!(control.cancel());assert!(pool.stage(&run.0.join("d"),&corrupt.files,&control).is_err());
    }
}

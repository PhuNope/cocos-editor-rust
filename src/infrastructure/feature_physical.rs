//! FC3 detached physical receipt verification. Engine owns compiler mapping;
//! Rust independently binds the staged artifact inventory to the saved FC2 key.
use crate::{domain::feature_profiles::{hash,Snapshot},infrastructure::game_runtime_artifacts::VerifiedGameArtifacts};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct FileRecord{path:String,bytes:u64,sha256:String}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
struct Receipt{
    version:u32,status:String,build_qualified:bool,scope:String,profile_id:String,cache_key:String,profile_sha256:String,
    discovery_fingerprint:String,catalog_fingerprint:String,plan_fingerprint:String,mode:String,features:Vec<String>,requested:Vec<String>,
    engine_file:FileRecord,typed_files:Vec<FileRecord>,public_exports:Vec<String>,excluded_exports:Vec<String>,
    strict_consumer_diagnostics:usize,source_declaration_files:usize,typescript_version:String,compress:bool,
    flags:serde_json::Value,fingerprint:String,
}
pub(crate) fn verify(artifacts:&VerifiedGameArtifacts,snapshot:&Snapshot)->Result<(),String>{
    let bytes=artifacts.asset("fc3-receipt.json").ok_or("FC3 physical receipt missing; no fallback")?;
    if bytes.len()>1024*1024{return Err("FC3 receipt exceeds quota".into())}
    let raw=std::str::from_utf8(bytes).map_err(|_|"FC3 receipt invalid UTF-8")?;
    let r:Receipt=serde_json::from_str(raw).map_err(|e|format!("FC3 physical receipt: {e}"))?;
    let suffix=format!(",\"fingerprint\":\"{}\"}}",r.fingerprint);
    let body=raw.strip_suffix(&suffix).ok_or("FC3 receipt is noncanonical")?;
    if hash(format!("{body}}}"))!=r.fingerprint{return Err("FC3 receipt fingerprint mismatch".into())}
    let s=&snapshot.receipt;
    let plan=s.plan.as_ref().ok_or("FC3 missing plan")?;
    let requested:Vec<String>=serde_json::from_value(plan["included"].clone()).map_err(|_|"FC3 invalid included plan")?;
    let debug=s.profile.mode=="debug";
    if r.version!=1||r.status!="compiled-selected-webgl2"||r.build_qualified||r.scope!="managed-camera-webgl2"||
        r.profile_id!=s.profile.id||r.cache_key!=s.cache_key||r.profile_sha256!=s.profile_sha256||
        r.discovery_fingerprint!=s.discovery.fingerprint||r.catalog_fingerprint!=s.catalog_fingerprint||
        Some(r.plan_fingerprint.as_str())!=plan["fingerprint"].as_str()||r.requested!=requested||r.mode!=s.profile.mode||
        r.compress==debug||r.flags!=serde_json::json!({"DEBUG":debug})||r.typescript_version!="5.8.3"||
        r.features.is_empty()||r.features.len()>128||!r.features.iter().any(|x|x=="gfx-webgl2")||
        r.features.windows(2).any(|x|x[0]>=x[1])||r.strict_consumer_diagnostics!=0||
        r.source_declaration_files==0||r.source_declaration_files>4096||
        r.public_exports.is_empty()||r.public_exports.len()>20000||r.public_exports.windows(2).any(|x|x[0]>=x[1])||
        r.excluded_exports.iter().any(|n|r.public_exports.contains(n))||
        !["Node","Component","Camera","SceneAsset","SerializableEvent"].iter().all(|n|r.public_exports.iter().any(|x|x.as_str()==*n)){
        return Err("FC3 receipt does not match exact selected profile or declaration oracle".into())
    }
    let verify=|f:&FileRecord|->Result<(),String>{
        let b=artifacts.asset(&f.path).ok_or("FC3 artifact missing")?;
        if b.is_empty()||b.len() as u64!=f.bytes||hash(b)!=f.sha256{return Err(format!("FC3 bytes mismatch: {}",f.path))}
        Ok(())
    };
    if r.engine_file.path!="engine/cc.js"||r.typed_files.len()!=3||
        !["types/cc.d.ts","types/engine-types.json","types/unpack.mjs"].iter().all(|p|r.typed_files.iter().any(|f|f.path==*p)){
        return Err("FC3 selected output inventory differs".into())
    }
    verify(&r.engine_file)?;for item in &r.typed_files{verify(item)?}Ok(())
}

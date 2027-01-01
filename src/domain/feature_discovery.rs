//! FC1b detached advisory report; no build/publication capability is granted.
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};
pub const MAX_REPORT_BYTES:usize=4*1024*1024;
pub const TARGETS:&[&str]=&["web-webgl2","web-webgpu","android-gles3","android-vulkan","ios-metal","windows-vulkan","macos-metal","linux-vulkan"];
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {pub path:String,pub bytes:u64,pub sha256:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Witness {pub feature:String,pub source:String,pub location:String,pub kind:String,pub sha256:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {pub code:String,pub source:String,pub location:String,pub detail:String,pub reviewable:bool,#[serde(default)]pub reviewed:bool}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {pub source:String,pub location:String,pub id:String,pub target:Option<String>}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Module {pub source:String,pub location:String,pub target:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Report {
    pub version:u32,pub status:String,pub complete:bool,pub build_qualified:bool,pub target:String,pub typescript:String,pub mapping_sha256:String,pub catalog_sha256:String,
    pub files:Vec<Input>,pub directories:Vec<String>,pub excluded:Vec<String>,pub witnesses:Vec<Witness>,pub references:Vec<Reference>,pub modules:Vec<Module>,
    pub issues:Vec<Issue>,pub required:Vec<String>,pub preserve:Vec<String>,pub plan:Option<serde_json::Value>,pub conflict:Option<String>,pub limitations:Vec<String>,pub fingerprint:String,
}
#[derive(Clone,Debug)]
pub struct Snapshot{pub report:Report,pub raw:String}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn feature(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')}
fn bounded(s:&str,n:usize)->bool{!s.is_empty()&&s.chars().count()<=n&&!s.chars().any(char::is_control)}
fn relative(s:&str)->bool{bounded(s,512)&&!s.contains(['\\',':'])&&s.split('/').all(|c|!c.is_empty()&&c!="."&&c!="..")}
fn unique<'a>(items:impl Iterator<Item=&'a str>)->bool {let mut seen=BTreeSet::new();items.into_iter().all(|s|seen.insert(s))}
fn list(v:&[String])->bool{v.len()<=128&&unique(v.iter().map(String::as_str))&&v.iter().all(|s|feature(s))}
pub fn parse(raw:&str,target:&str)->Result<Snapshot,String>{
    if raw.len()>MAX_REPORT_BYTES+2||!TARGETS.contains(&target){return Err("FC1b report bounds or target invalid".into())}
    let raw=raw.trim_end_matches(['\r','\n']);
    let r:Report=serde_json::from_str(raw).map_err(|e|format!("FC1b report: {e}"))?;
    if r.version!=1||r.status!="project-roots-advisory"||r.complete||r.build_qualified||r.target!=target||r.typescript!="5.8.3"||!sha(&r.mapping_sha256)||!sha(&r.catalog_sha256)||!sha(&r.fingerprint){return Err("FC1b report is not the expected advisory v1 contract".into())}
    // Engine CLI emits compact JSON in canonical insertion order, fingerprint
    // last. Do not reserialize via a different language's object-key order.
    let ending=format!(",\"fingerprint\":\"{}\"}}",r.fingerprint);
    let prefix=raw.strip_suffix(&ending).ok_or("FC1b missing canonical fingerprint suffix")?;
    let digest=format!("{:x}",Sha256::digest(format!("{prefix}}}").as_bytes()));
    if digest!=r.fingerprint{return Err("FC1b report fingerprint mismatch".into())}
    let mut manifest=BTreeMap::new();let mut bytes=0u64;
    if r.files.len()>4096||r.directories.len()>4096||r.excluded.len()>4096||!unique(r.files.iter().map(|x|x.path.to_ascii_lowercase()).collect::<Vec<_>>().iter().map(String::as_str))||!r.files.iter().all(|f|{
        bytes=bytes.saturating_add(f.bytes);relative(&f.path)&&sha(&f.sha256)&&f.bytes<=32*1024*1024&&manifest.insert(f.path.as_str(),f.sha256.as_str()).is_none()
    })||bytes>256*1024*1024{return Err("FC1b invalid file inventory".into())}
    if !r.directories.iter().chain(&r.excluded).all(|p|relative(p)&&p.starts_with("assets/")&&!manifest.contains_key(p.as_str()))||!unique(r.directories.iter().map(String::as_str))||!unique(r.excluded.iter().map(String::as_str)){return Err("FC1b invalid directory inventory".into())}
    if r.witnesses.len()+r.references.len()+r.modules.len()+r.issues.len()>12000||!list(&r.required)||!list(&r.preserve){return Err("FC1b evidence quota".into())}
    if !r.witnesses.iter().all(|w|feature(&w.feature)&&manifest.get(w.source.as_str())==Some(&w.sha256.as_str())&&bounded(&w.location,1000)&&bounded(&w.kind,64))
       ||!r.references.iter().all(|v|manifest.contains_key(v.source.as_str())&&bounded(&v.location,1000)&&bounded(&v.id,128)&&v.target.as_ref().is_none_or(|p|manifest.contains_key(p.as_str())||r.directories.contains(p)))
       ||!r.modules.iter().all(|v|manifest.contains_key(v.source.as_str())&&manifest.contains_key(v.target.as_str())&&bounded(&v.location,1000))
       ||!r.issues.iter().all(|i|relative(&i.source)&&bounded(&i.location,1000)&&bounded(&i.code,128)&&i.detail.chars().count()<=512&&(!i.reviewed||i.reviewable))
       ||r.limitations.is_empty()||r.limitations.len()>16||!r.limitations.iter().all(|l|bounded(l,512)){return Err("FC1b invalid evidence row".into())}
    let required:BTreeSet<_>=r.witnesses.iter().filter(|w|w.kind!="preserve").map(|w|w.feature.as_str()).collect();
    if required!=r.required.iter().map(String::as_str).collect(){return Err("FC1b required roots differ from witnesses".into())}
    match (&r.plan,&r.conflict){
        (Some(p),None) if p["status"]=="planning-only"&&p["buildQualified"]==false&&p["target"]==target&&p["catalogSha256"]==r.catalog_sha256&&p["inputs"]["required"]==serde_json::json!(r.required)&&p["inputs"]["preserve"]==serde_json::json!(r.preserve)=>{},
        (None,Some(c)) if bounded(c,2048)=>{},
        _=>return Err("FC1b invalid advisory plan/conflict".into())
    }
    Ok(Snapshot{report:r,raw:raw.into()})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn rejects_forged_authority_and_fingerprint(){
        let prefix=r#"{"version":1,"status":"project-roots-advisory","complete":false,"buildQualified":false,"target":"web-webgl2","typescript":"5.8.3","mappingSha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","catalogSha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","files":[],"directories":[],"excluded":[],"witnesses":[],"references":[],"modules":[],"issues":[],"required":[],"preserve":[],"plan":{"status":"planning-only","buildQualified":false,"target":"web-webgl2","catalogSha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","inputs":{"required":[],"preserve":[]}},"conflict":null,"limitations":["Advisory only"]"#;
        let seal=|p:&str|format!("{p},\"fingerprint\":\"{:x}\"}}",Sha256::digest(format!("{p}}}").as_bytes()));
        let raw=seal(prefix);assert!(parse(&raw,"web-webgl2").is_ok());
        assert!(parse(&raw.replace("Advisory only","Modified"),"web-webgl2").is_err());
        assert!(parse(&seal(&prefix.replace("\"complete\":false","\"complete\":true")),"web-webgl2").is_err());
        assert!(parse(&raw,"web-webgpu").is_err());
    }
}

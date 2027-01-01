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
pub struct Issue {pub code:String,pub source:String,pub location:String,pub detail:String,pub reviewable:bool,#[serde(default)]pub reviewed:bool,#[serde(default)]pub resolved:bool}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {pub source:String,pub location:String,pub id:String,pub target:Option<String>}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Module {pub source:String,pub location:String,pub target:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticSymbol {pub source:String,pub location:String,pub symbol:String,pub features:Vec<String>}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticClass {pub id:String,pub source:String,pub location:String,pub interfaces:Vec<String>,#[serde(rename="baseClassIds")]pub base_class_ids:Vec<String>,#[serde(rename="abstract")]pub is_abstract:bool}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SemanticEdge {pub source:String,pub location:String,pub specifier:String,pub type_only:bool,pub types:Option<String>,pub runtime:Option<String>}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct GenericRoot {pub source:String,pub location:String,#[serde(rename="type")]pub type_name:String,pub targets:Vec<String>,pub class_ids:Vec<String>}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Converter {pub id:String,#[serde(rename="classId")]pub class_id:String,pub source:String,pub location:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct PersistedInterfaceId {pub key:String,pub id:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Package {pub source:String,pub name:String,pub version:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct StandardLibrary {pub name:String,pub sha256:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Semantic {
    pub profile:String,pub issues:Vec<Issue>,pub symbols:Vec<SemanticSymbol>,pub classes:Vec<SemanticClass>,pub edges:Vec<SemanticEdge>,
    pub generic:Vec<GenericRoot>,pub converters:Vec<Converter>,pub interface_ids:Vec<PersistedInterfaceId>,pub packages:Vec<Package>,pub declarations:Vec<String>,pub engine_declarations:Vec<String>,pub standard_libraries:Vec<StandardLibrary>,
}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Root {pub file:String,pub kind:String,pub source:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureEdge {pub source:String,pub target:String,pub kind:String,pub location:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reached {pub file:String,pub root:String,pub via:Option<String>,pub kind:String}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Closure {
    pub status:String,pub roots:Vec<Root>,pub edges:Vec<ClosureEdge>,pub reachable:Vec<Reached>,pub not_reached:Vec<String>,
    pub candidate_required:Vec<String>,pub candidate_plan:Option<serde_json::Value>,pub candidate_conflict:Option<String>,pub open_findings:usize,
}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Report {
    pub version:u32,pub status:String,pub complete:bool,pub build_qualified:bool,pub target:String,pub typescript:String,pub mapping_sha256:String,pub catalog_sha256:String,
    pub files:Vec<Input>,pub directories:Vec<String>,pub excluded:Vec<String>,pub witnesses:Vec<Witness>,pub references:Vec<Reference>,pub modules:Vec<Module>,
    pub issues:Vec<Issue>,pub required:Vec<String>,pub preserve:Vec<String>,pub plan:Option<serde_json::Value>,pub conflict:Option<String>,pub limitations:Vec<String>,pub fingerprint:String,#[serde(default)]pub semantic:Option<Semantic>,#[serde(default)]pub closure:Option<Closure>,
}
#[derive(Clone,Debug)]
pub struct Snapshot{pub report:Report,pub raw:String}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn interface_id(s:&str)->bool{s.strip_prefix("if_").is_some_and(|u|u.len()==36&&u.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')}))}
fn feature(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')}
fn bounded(s:&str,n:usize)->bool{!s.is_empty()&&s.chars().count()<=n&&!s.chars().any(char::is_control)}
fn relative(s:&str)->bool{bounded(s,512)&&!s.contains(['\\',':'])&&s.split('/').all(|c|!c.is_empty()&&c!="."&&c!="..")}
fn unique<'a>(items:impl Iterator<Item=&'a str>)->bool {let mut seen=BTreeSet::new();items.into_iter().all(|s|seen.insert(s))}
fn list(v:&[String])->bool{v.len()<=128&&unique(v.iter().map(String::as_str))&&v.iter().all(|s|feature(s))}
fn valid_issue(i:&Issue)->bool{relative(&i.source)&&bounded(&i.location,1000)&&bounded(&i.code,128)&&i.detail.chars().count()<=512&&(!i.reviewed||i.reviewable)}
pub fn parse(raw:&str,target:&str)->Result<Snapshot,String>{
    if raw.len()>MAX_REPORT_BYTES+2||!TARGETS.contains(&target){return Err("FC1b report bounds or target invalid".into())}
    let raw=raw.trim_end_matches(['\r','\n']);
    let r:Report=serde_json::from_str(raw).map_err(|e|format!("FC1b report: {e}"))?;
    if !(r.version==1&&r.semantic.is_none()&&r.closure.is_none()||r.version==2&&r.semantic.is_some()&&r.closure.is_some())||r.status!="project-roots-advisory"||r.complete||r.build_qualified||r.target!=target||r.typescript!="5.8.3"||!sha(&r.mapping_sha256)||!sha(&r.catalog_sha256)||!sha(&r.fingerprint){return Err("FC1b report is not the expected advisory v1 contract".into())}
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
       ||!r.issues.iter().all(valid_issue)
       ||r.limitations.is_empty()||r.limitations.len()>16||!r.limitations.iter().all(|l|bounded(l,512)){return Err("FC1b invalid evidence row".into())}
    let required:BTreeSet<_>=r.witnesses.iter().filter(|w|w.kind!="preserve").map(|w|w.feature.as_str()).collect();
    if required!=r.required.iter().map(String::as_str).collect(){return Err("FC1b required roots differ from witnesses".into())}
    match (&r.plan,&r.conflict){
        (Some(p),None) if p["status"]=="planning-only"&&p["buildQualified"]==false&&p["target"]==target&&p["catalogSha256"]==r.catalog_sha256&&p["inputs"]["required"]==serde_json::json!(r.required)&&p["inputs"]["preserve"]==serde_json::json!(r.preserve)=>{},
        (None,Some(c)) if bounded(c,2048)=>{},
        _=>return Err("FC1b invalid advisory plan/conflict".into())
    }
    if let (Some(s),Some(c))=(&r.semantic,&r.closure){
        let has=|p:&str|manifest.contains_key(p);
        if s.profile!="captured-typescript-web-discovery-v1"||s.symbols.len()>8192||s.edges.len()>8192||s.classes.len()>4096||s.generic.len()>4096||s.packages.len()>4096||s.issues.len()>4096||
            !s.symbols.iter().all(|x|has(&x.source)&&bounded(&x.location,1000)&&bounded(&x.symbol,128)&&list(&x.features))||
            !s.classes.iter().all(|x|has(&x.source)&&bounded(&x.location,1000)&&bounded(&x.id,128)&&x.interfaces.len()<=256&&x.interfaces.iter().all(|v|bounded(v,700))&&x.base_class_ids.len()<=256&&x.base_class_ids.iter().all(|v|bounded(v,128)))||
            !s.edges.iter().all(|x|has(&x.source)&&bounded(&x.location,1000)&&bounded(&x.specifier,512)&&x.types.as_deref().is_none_or(has)&&x.runtime.as_deref().is_none_or(has)&&(!x.type_only||x.runtime.is_none()))||
            !s.generic.iter().all(|x|has(&x.source)&&bounded(&x.location,1000)&&bounded(&x.type_name,700)&&!x.targets.is_empty()&&x.targets.len()<=4096&&x.targets.iter().all(|v|has(v))&&x.class_ids.len()<=4096&&x.class_ids.iter().all(|v|bounded(v,128)))||
            !s.packages.iter().all(|x|has(&x.source)&&bounded(&x.name,512)&&bounded(&x.version,128))||
            !s.declarations.iter().chain(&s.engine_declarations).all(|p|has(p))||
            !s.standard_libraries.iter().all(|l|bounded(&l.name,128)&&sha(&l.sha256))||!s.issues.iter().all(valid_issue){return Err("FC1 malformed semantic evidence".into())}
        if !matches!(c.status.as_str(),"review-required"|"captured-closure-checked")||c.roots.len()>8192||c.edges.len()>24000||c.reachable.len()>4096||c.not_reached.len()>4096||
            !c.roots.iter().all(|x|has(&x.file)&&relative(&x.source)&&bounded(&x.kind,128))||
            !c.edges.iter().all(|x|has(&x.source)&&has(&x.target)&&bounded(&x.kind,128)&&bounded(&x.location,1000))||
            !unique(c.reachable.iter().map(|x|x.file.as_str()))||!unique(c.not_reached.iter().map(String::as_str))||!list(&c.candidate_required){return Err("FC1 malformed candidate closure".into())}
        let roots:BTreeSet<_>=c.roots.iter().map(|x|x.file.as_str()).collect();
        let edges:BTreeSet<_>=c.edges.iter().map(|x|(x.source.as_str(),x.target.as_str())).collect();
        let reached:BTreeMap<_,_>=c.reachable.iter().map(|x|(x.file.as_str(),x)).collect();
        if !roots.iter().all(|p|reached.contains_key(p))||!c.reachable.iter().all(|x|has(&x.file)&&roots.contains(x.root.as_str())&&bounded(&x.kind,128)&&match &x.via{
            None=>x.file==x.root,
            Some(p)=>reached.get(p.as_str()).is_some_and(|parent|parent.root==x.root)&&edges.contains(&(p.as_str(),x.file.as_str()))
        })||!c.not_reached.iter().all(|p|has(p)&&!reached.contains_key(p.as_str()))||c.open_findings!=r.issues.iter().filter(|i|!i.reviewed&&!i.resolved).count(){return Err("FC1 inconsistent closure evidence".into())}
        let mut verified=BTreeSet::new();
        for row in &c.reachable {
            let mut chain=BTreeSet::new();let mut current=row;
            loop {
                if verified.contains(current.file.as_str()){break;}
                if !chain.insert(current.file.as_str()){return Err("FC1 cyclic reachability proof".into());}
                let Some(parent)=current.via.as_deref()else{break;};
                current=reached[parent];
            }
            verified.extend(chain);
        }
        let candidate:BTreeSet<_>=r.witnesses.iter().filter(|w|w.kind!="preserve"&&(reached.contains_key(w.source.as_str())||w.source.starts_with("settings/"))).map(|w|w.feature.as_str()).collect();
        if candidate!=c.candidate_required.iter().map(String::as_str).collect(){return Err("FC1 candidate roots differ from reachable witnesses".into())}
        match (&c.candidate_plan,&c.candidate_conflict){
            (Some(p),None) if p["status"]=="planning-only"&&p["buildQualified"]==false&&p["target"]==target&&p["catalogSha256"]==r.catalog_sha256&&p["inputs"]["required"]==serde_json::json!(c.candidate_required)&&p["inputs"]["preserve"]==serde_json::json!(r.preserve)=>{},
            (None,Some(e)) if bounded(e,2048)=>{},_=>return Err("FC1 invalid candidate plan".into())
        }
        if c.status=="captured-closure-checked"&&(c.open_findings>0||r.conflict.is_some()||c.candidate_conflict.is_some()){return Err("FC1 closure status overclaims evidence".into())}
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

//! BF2 detached source plan. Source ABI is not installed executable ABI.
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};
use crate::domain::content_addressables::planner::digest;
use super::{embedded,hash_ok,path_ok};
#[derive(Clone,Debug)]
pub struct Report{pub value:Value}
fn arr<'a>(v:&'a Value,key:&str)->Result<&'a Vec<Value>,String>{v[key].as_array().ok_or_else(||format!("BF2 missing {key}"))}
fn string<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{v[k].as_str().ok_or_else(||format!("BF2 string {k}"))}
fn ids<'a>(v:&'a Value,k:&str)->Result<Vec<&'a str>,String>{let mut seen=BTreeSet::new();arr(v,k)?.iter().map(|x|{let s=x.as_str().ok_or("BF2 ID")?;if !seen.insert(s){return Err("BF2 duplicate ID".into())}Ok(s)}).collect()}
fn sealed(v:&Value,key:&str)->Result<(),String>{let mut body=v.clone();let fp=body.as_object_mut().and_then(|m|m.remove(key)).ok_or("BF2 missing seal")?;if fp!=digest(&body)?{return Err(format!("BF2 invalid {key}"))}Ok(())}
fn chunk_id_ok(id:&str)->bool{id=="boot"||id.strip_prefix("chunk-").is_some_and(|h|h.len()==20&&h.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f')))}
fn no_admission(v:&Value)->bool{v["buildQualified"]==false&&v["lazyEnabled"]==false}
pub fn decode(raw:&[u8])->Result<Report,String>{
 if raw.len()>8*1024*1024+1{return Err("BF2 report quota".into())}
 let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;sealed(&v,"fingerprint")?;
 let cap=embedded().map_err(str::to_owned)?;let pins=&v["pins"];
 if v["version"]!=1||v["target"]!="web-webgl2"||!no_admission(&v)||v["stripAllowed"]!=false||pins["bf0Fingerprint"]!=cap.fingerprint||pins["bf0SourceSha256"]!=cap.source_sha256||!pins["bf1Fingerprint"].as_str().is_some_and(hash_ok){return Err("BF2 invalid advisory scope".into())}
 for k in ["savedRevision","sourceFingerprint","configFingerprint","presetFingerprint","fc1Fingerprint","projectSettingsSha256"]{if !pins[k].as_str().is_some_and(hash_ok){return Err(format!("BF2 invalid {k}"))}}
 let reg=&v["registry"];if reg["artifactSha256"]!=Value::Null||reg["sha256"]!=digest(&reg["sources"])?||arr(reg,"sources")?.is_empty(){return Err("BF2 registry source seal".into())}
 let mut registry_paths=BTreeSet::new();for s in arr(reg,"sources")?{let p=string(s,"path")?;if !path_ok(p)||!registry_paths.insert(p)||!string(s,"sha256").is_ok_and(hash_ok){return Err("BF2 invalid registry source".into())}}
 let known=cap.compiler.iter().filter(|x|x.status!=super::Capability::Unsupported).map(|x|x.id.as_str()).collect::<BTreeSet<_>>();
 let modes=arr(&v,"modes")?;if modes.len()!=3{return Err("BF2 expected three modes".into())}
 let mut blocked=false;
 for (m,mode) in modes.iter().zip(["full-engine","project-clipped","bundle-lazy"]){
  let size=&m["sizes"];
  if m["mode"]!=mode||!no_admission(m)||m["optInRequired"]!=(mode=="bundle-lazy")||!size["compiledStartupBytes"].is_null()||!size["compiledTotalBytes"].is_null(){return Err("BF2 mode admission".into())}
  if m["status"]=="blocked"{blocked=true;if !arr(m,"chunks")?.is_empty()||!arr(m,"featureOwners")?.is_empty()||!m["abi"].is_null()||!m["manifestSha256"].is_null()||arr(m,"blockers")?.is_empty(){return Err("BF2 invalid blocked mode".into())}continue}
  if m["status"]!="source-plan-only"{return Err("BF2 mode status".into())}sealed(m,"manifestSha256")?;
  let abi=&m["abi"];let mut body=abi.clone();let a=body.as_object_mut().ok_or("BF2 ABI")?;
  let pin=a.remove("sourceAbiSha256").ok_or("BF2 source ABI missing")?;
  for k in ["registryArtifactSha256","declarationsSha256","installedAbiSha256"]{if a.remove(k)!=Some(Value::Null){return Err("BF2 executable ABI forbidden".into())}}
  if pin!=digest(&body)?||abi["registrySourceSha256"]!=reg["sha256"]||abi["sourceGraphSha256"]!=cap.source_sha256||abi["mode"]!=mode{return Err("BF2 source ABI seal".into())}
  let mut rows=BTreeMap::new();let mut seen=BTreeSet::new();let mut owner=BTreeMap::new();let mut total=0u64;
  for c in arr(m,"chunks")?{
   let id=string(c,"id")?;if !chunk_id_ok(id)||rows.insert(id,c).is_some()||!c["compiledBytes"].is_null()||!c["executableSha256"].is_null()||c["placement"]!=if id=="boot"{"resident"}else{"deferred-candidate"}{return Err("BF2 invalid chunk".into())}
   let mut bytes=0u64;for f in arr(c,"sources")?{let p=string(f,"path")?;if !path_ok(p)||!string(f,"sha256").is_ok_and(hash_ok)||!seen.insert(p){return Err("BF2 duplicate/invalid source".into())}bytes=bytes.checked_add(f["bytes"].as_u64().ok_or("BF2 source bytes")?).ok_or("BF2 size overflow")?;}
   if c["sourceBytes"].as_u64()!=Some(bytes){return Err("BF2 source byte mismatch".into())}total=total.checked_add(bytes).ok_or("BF2 total overflow")?;
   for f in ids(c,"features")?{if !known.contains(f)||owner.insert(f,id).is_some(){return Err("BF2 duplicate or unsupported feature".into())}}
   let seal=digest(&serde_json::json!({"abi":pin,"id":id,"sources":c["sources"],"dependencies":c["dependencies"],"features":c["features"]}))?;
   if c["sourcePlanSha256"]!=seal||c["path"]!=format!("engine/features/{id}-{}.mjs",&seal[..24]){return Err("BF2 chunk path seal".into())}
  }
  let order=ids(m,"initializationOrder")?;if order.first()!=Some(&"boot")||order.len()!=rows.len(){return Err("BF2 invalid initialization order".into())}
  let ranks=order.iter().enumerate().map(|(i,k)|(*k,i)).collect::<BTreeMap<_,_>>();
  for (id,c) in &rows{let i=ranks.get(id).ok_or("BF2 chunk not in order")?;for dep in ids(c,"dependencies")?{if ranks.get(dep).is_none_or(|d|d>=i){return Err("BF2 cycle or missing dependency".into())}}}
  let boot=rows.get("boot").ok_or("BF2 boot missing")?["sourceBytes"].as_u64().ok_or("BF2 boot bytes")?;
  if size["startupSourceBytes"].as_u64()!=Some(boot)||size["totalSourceBytes"].as_u64()!=Some(total)||size["deferredSourceBytes"].as_u64()!=total.checked_sub(boot)||mode!="bundle-lazy"&&boot!=total{return Err("BF2 size accounting".into())}
  let selected=ids(abi,"selectedFeatures")?.into_iter().collect::<BTreeSet<_>>();
  if selected!=owner.keys().copied().collect()||ids(abi,"chunkIds")?.into_iter().collect::<BTreeSet<_>>()!=rows.keys().copied().collect(){return Err("BF2 feature ownership mismatch".into())}
  let mut abi_owners=BTreeMap::new();for f in arr(abi,"ownership")?{if abi_owners.insert(string(f,"id")?,string(f,"chunkId")?).is_some(){return Err("BF2 duplicate ABI owner".into())}}if abi_owners!=owner{return Err("BF2 ABI owner mismatch".into())}
  let mut features=BTreeSet::new();
  for f in arr(m,"featureOwners")?{let id=string(f,"id")?;let cid=string(f,"chunkId")?;if !features.insert(id)||owner.get(id)!=Some(&cid){return Err("BF2 feature owner mismatch".into())}for p in ids(f,"entrySources")?{if !arr(rows[cid],"sources")?.iter().any(|s|s["path"]==p){return Err("BF2 feature entry outside owner".into())}}}
  if features!=selected{return Err("BF2 missing feature owner".into())}
  let mut bundles=BTreeSet::new();for b in arr(m,"bundles")?{if !bundles.insert(string(b,"id")?){return Err("BF2 duplicate bundle".into())}let cs=ids(b,"chunks")?.into_iter().collect::<BTreeSet<_>>();if !cs.contains("boot"){return Err("BF2 missing boot route".into())}
   let mut bytes=0u64;for id in &cs{let c=rows.get(id).ok_or("BF2 unknown chunk")?;if ids(c,"dependencies")?.iter().any(|d|!cs.contains(d)){return Err("BF2 bundle dependency missing".into())}bytes=bytes.checked_add(c["sourceBytes"].as_u64().unwrap()).ok_or("BF2 scope size overflow")?;}
   for f in ids(b,"requestedFeatures")?{if owner.get(f).is_none_or(|id|!cs.contains(id)){return Err("BF2 bundle feature not owned".into())}for (id,c) in &rows{if ids(c,"requestedBy")?.contains(&f)&&!cs.contains(id){return Err("BF2 bundle source requester missing".into())}}}
   if b["sourceBytes"].as_u64()!=Some(bytes){return Err("BF2 bundle accounting".into())}
  }
  if !bundles.contains("startup"){return Err("BF2 startup scope missing".into())}
 }
 if v["status"]!=if blocked{"review-required"}else{"split-source-advisory"}{return Err("BF2 report status".into())}
 Ok(Report{value:v})
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn rejects_non_advisory(){assert!(decode(b"{}").is_err());}
 #[test]fn actual_split_report_readback(){
  let Some(path)=std::env::var_os("COCOS_BF2_REPORT")else{return};let r=decode(&std::fs::read(path).unwrap()).unwrap();assert_eq!(r.value["status"],"split-source-advisory");
  let m=&r.value["modes"][2];assert!(m["sizes"]["startupSourceBytes"].as_u64().unwrap()<m["sizes"]["totalSourceBytes"].as_u64().unwrap());
  let mut v=r.value;v["modes"][2]["chunks"][0]["executableSha256"]=Value::String("a".repeat(64));v.as_object_mut().unwrap().remove("fingerprint");let pin=digest(&v).unwrap();v["fingerprint"]=Value::String(pin);assert!(decode(&serde_json::to_vec(&v).unwrap()).is_err());
 }
}

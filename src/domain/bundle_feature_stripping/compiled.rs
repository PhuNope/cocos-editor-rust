//! BF3 compiled-engine receipt. Not a qualified player or runtime admission.
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};
use crate::domain::content_addressables::planner::digest;
use super::{embedded,hash_ok,path_ok};
#[derive(Clone,Debug)]
pub struct Report{pub value:Value}
fn arr<'a>(v:&'a Value,k:&str)->Result<&'a Vec<Value>,String>{v[k].as_array().ok_or_else(||format!("BF3 missing {k}"))}
fn str_at<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{v[k].as_str().ok_or_else(||format!("BF3 invalid {k}"))}
fn paths<'a>(v:&'a Value,k:&str)->Result<BTreeSet<&'a str>,String>{let mut s=BTreeSet::new();for x in arr(v,k)?{let p=x.as_str().ok_or("BF3 path")?;if !path_ok(p)||!s.insert(p){return Err("BF3 duplicate/unsafe path".into())}}Ok(s)}
fn seal(v:&Value,key:&str)->Result<(),String>{let mut b=v.clone();let fp=b.as_object_mut().and_then(|m|m.remove(key)).ok_or("BF3 missing seal")?;if fp!=digest(&b)?{return Err(format!("BF3 {key} mismatch"))}Ok(())}
pub fn decode(raw:&[u8])->Result<Report,String>{
 if raw.len()>8*1024*1024{return Err("BF3 report quota".into())}
 let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;seal(&v,"fingerprint")?;
 let cap=embedded().map_err(str::to_owned)?;let p=&v["pins"];
 if v["version"]!=1||v["target"]!="web-webgl2"||v["status"]!="compiled-webgl2-split"||v["compilerQualified"]!=true||v["buildQualified"]!=false||v["runtimeQualified"]!=false||v["lazyEnabled"]!=false||v["stripAllowed"]!=false||p["bf0Fingerprint"]!=cap.fingerprint||p["bf0SourceSha256"]!=cap.source_sha256{return Err("BF3 compiled advisory identity".into())}
 for k in ["savedRevision","sourceFingerprint","configFingerprint","presetFingerprint","fc1Fingerprint","projectSettingsSha256","bf1Fingerprint","bf2Fingerprint"]{if !p[k].as_str().is_some_and(hash_ok){return Err(format!("BF3 invalid {k}"))}}
 let abi=&v["abi"];let mut b=abi.clone();let obj=b.as_object_mut().ok_or("BF3 ABI shape")?;let hash=obj.remove("compiledAbiSha256").ok_or("BF3 compiled ABI hash")?;
 if obj.remove("runtimeRegistryArtifactSha256")!=Some(Value::Null)||obj.remove("installedRuntimeAbiSha256")!=Some(Value::Null)||hash!=digest(&b)?||!abi["sourceAbiSha256"].as_str().is_some_and(hash_ok)||!abi["registrySourceSha256"].as_str().is_some_and(hash_ok)||abi["compiler"]["ccbuild"]!="2.3.16"||abi["compiler"]["typescript"]!="5.8.3"||abi["compiler"]["platform"]!="HTML5"||abi["compiler"]["format"]!="esm"||abi["compiler"]["ccbuildCompress"]!=false||(abi["compiler"]["release"]==true&&(abi["compiler"]["minifier"]["version"]!="5.36.0"||abi["compiler"]["minifier"]["mangle"]!=false))||abi["legacyImportGuards"]!=v["legacyImportGuards"]{return Err("BF3 ABI mismatch/runtime admission".into())}
 let mut files=BTreeMap::new();let mut total=0u64;
 for f in arr(&v,"files")?{let path=str_at(f,"path")?;let bytes=f["bytes"].as_u64().ok_or("BF3 file bytes")?;if !path_ok(path)||path=="bf3-manifest.json"||!str_at(f,"sha256").is_ok_and(hash_ok)||bytes==0||bytes>32*1024*1024||files.insert(path,f).is_some(){return Err("BF3 invalid file row".into())}total=total.checked_add(bytes).ok_or("BF3 file quota")?;}
 if total>128*1024*1024||files.len()>1024{return Err("BF3 package quota".into())}
 let mut exe=BTreeMap::new();for f in arr(&v,"executableFiles")?{let path=str_at(f,"path")?;let row=files.get(path).ok_or("BF3 missing executable")?;if !path.starts_with("engine/")||!(path.ends_with(".js")||path.ends_with(".mjs"))||f["sha256"]!=row["sha256"]||f["bytes"]!=row["bytes"]||exe.insert(path,f).is_some(){return Err("BF3 executable pin mismatch".into())}}
 let mut abi_files=BTreeMap::new();for f in arr(abi,"executableFiles")?{let path=str_at(f,"path")?;if abi_files.insert(path,str_at(f,"sha256")?).is_some()||exe.get(path).is_none_or(|r|r["sha256"]!=f["sha256"]){return Err("BF3 ABI executable pin".into())}}
 if abi_files.len()!=exe.len(){return Err("BF3 missing ABI executable".into())}
 for f in arr(abi,"types")?{if files.get(str_at(f,"path")?).is_none_or(|r|*r!=f){return Err("BF3 declaration pin".into())}}
 let startup=paths(&v,"startupFiles")?;let potential=paths(&v,"startupPotentialFiles")?;let all=exe.keys().copied().collect::<BTreeSet<_>>();
 if !startup.is_subset(&potential)||!potential.is_subset(&all)||startup.is_empty(){return Err("BF3 startup closure".into())}
 for (k,scope) in [("startup",startup.clone()),("startupPotential",potential.clone()),("total",all.clone()),("deferred",all.difference(&potential).copied().collect())]{
  for measure in ["bytes","gzipBytes","brotliBytes"]{let mut n=0u64;for path in &scope{n=n.checked_add(exe[path][measure].as_u64().ok_or("BF3 measurement")?).ok_or("BF3 measurement overflow")?;}if v["measurements"][k][measure].as_u64()!=Some(n){return Err("BF3 size measurement mismatch".into())}}
 }
 for (path,f) in &exe{for dep in paths(f,"static")?.union(&paths(f,"dynamic")?){if !all.contains(dep)||potential.contains(path)&&!potential.contains(dep){return Err("BF3 unsealed dependency/boot coupling".into())}}}
 let mut chunks=BTreeSet::new();let mut boot=false;for c in arr(&v,"chunks")?{let id=str_at(c,"id")?;let entry=str_at(c,"entry")?;let scoped=paths(c,"files")?;if !chunks.insert(id)||!scoped.contains(entry)||!scoped.is_subset(&all){return Err("BF3 chunk closure".into())}if id=="boot"{boot=true;if !potential.contains(entry){return Err("BF3 missing boot".into())}}else if potential.contains(entry){return Err("BF3 deferred entry coupled to boot".into())}}
 if !boot||v["typeValidation"]["boot"]!=0||v["typeValidation"]["installed"]!=0{return Err("BF3 declaration validation".into())}
 Ok(Report{value:v})
}
#[cfg(test)]mod tests{use super::*;#[test]fn rejects_runtime_claim(){assert!(decode(b"{}").is_err())}
#[test]fn actual_bf3_receipt(){let Some(path)=std::env::var_os("COCOS_BF3_REPORT")else{return};let r=decode(&std::fs::read(path).unwrap()).unwrap();assert!(r.value["measurements"]["startup"]["bytes"].as_u64().unwrap()<r.value["measurements"]["total"]["bytes"].as_u64().unwrap());assert_eq!(r.value["runtimeQualified"],false);let mut v=r.value;v["runtimeQualified"]=Value::Bool(true);v.as_object_mut().unwrap().remove("fingerprint");let fp=digest(&v).unwrap();v["fingerprint"]=Value::String(fp);assert!(decode(&serde_json::to_vec(&v).unwrap()).is_err());}}

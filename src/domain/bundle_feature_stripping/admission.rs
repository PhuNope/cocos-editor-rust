//! BF4 installed admission receipt. Runtime qualification is scope-specific.
use serde_json::Value;
use std::collections::BTreeSet;
use crate::domain::content_addressables::planner::digest;
use super::{hash_ok,path_ok};
#[derive(Clone,Debug)]pub struct Report{pub value:Value}
pub fn decode(raw:&[u8])->Result<Report,String>{
 if raw.len()>8*1024*1024{return Err("BF4 receipt quota".into())}let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;let mut b=v.clone();let fp=b.as_object_mut().and_then(|o|o.remove("fingerprint")).ok_or("BF4 receipt pin")?;
 let qualified=v["status"]=="runtime-feature-admission-qualified-fixture";
 if fp!=digest(&b)?||v["version"]!=1||v["target"]!="web-webgl2"||(!qualified&&v["status"]!="installed-admission-sealed")||v["runtimeQualified"]!=qualified||v["nativeQualified"]!=false||v["playerBuildQualified"]!=false{return Err("BF4 scope/receipt mismatch".into())}
 for k in ["bf3Fingerprint","compiledAbiSha256","admissionSha256"]{if !v[k].as_str().is_some_and(hash_ok){return Err(format!("BF4 invalid pin {k}"))}}
 let rows=v["files"].as_array().ok_or("BF4 files")?;let mut seen=BTreeSet::new();let mut total=0u64;
 for f in rows{let p=f["path"].as_str().ok_or("BF4 path")?;let n=f["bytes"].as_u64().ok_or("BF4 size")?;if !path_ok(p)||!seen.insert(p)||!f["sha256"].as_str().is_some_and(hash_ok)||n==0||n>32*1024*1024{return Err("BF4 invalid output row".into())}total=total.checked_add(n).ok_or("BF4 size quota")?;}
 if rows.len()>1024||total>128*1024*1024||!seen.contains("bf4-admission.json")||!seen.contains("bf4-runtime.mjs")||!seen.iter().any(|p|p.starts_with("engine/"))||qualified&&(!seen.contains("bf4-browser.json")||!seen.contains("bf4-browser.png")){return Err("BF4 file inventory".into())}
 if rows.iter().find(|f|f["path"]=="bf4-admission.json").is_none_or(|f|f["sha256"]!=v["admissionSha256"]){return Err("BF4 admission file mismatch".into())}
 let cases=v["cases"].as_array().ok_or("BF4 cases")?;
 if qualified{if v["browser"].as_str().is_none_or(str::is_empty)||v["bootRequests"].as_u64().is_none_or(|n|n==0)||cases.len()<8{return Err("BF4 fixture evidence missing".into())}}
 else if !cases.is_empty()||!v["browser"].is_null()||!v["bootRequests"].is_null(){return Err("BF4 sealed-only runtime claim".into())}
 Ok(Report{value:v})
}
#[cfg(test)]mod tests{use super::*;#[test]fn invalid_receipt(){assert!(decode(b"{}").is_err());}#[test]fn actual_bf4_receipt(){let Some(p)=std::env::var_os("COCOS_BF4_RECEIPT")else{return};let r=decode(&std::fs::read(p).unwrap()).unwrap();assert_eq!(r.value["runtimeQualified"],true);assert_eq!(r.value["playerBuildQualified"],false);}}

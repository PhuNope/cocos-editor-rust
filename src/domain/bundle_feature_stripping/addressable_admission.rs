//! BF5 detached binding receipt. Only actual fixture can qualify runtime.
use serde_json::Value;
use std::collections::BTreeSet;
use super::{hash_ok,path_ok};
use crate::domain::content_addressables::planner::digest;
#[derive(Clone,Debug)]pub struct Report{pub value:Value}
pub fn decode(raw:&[u8])->Result<Report,String>{
 if raw.len()>4*1024*1024{return Err("BF5 receipt quota".into())}
 let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;let mut b=v.clone();let fp=b.as_object_mut().and_then(|o|o.remove("fingerprint")).ok_or("BF5 fingerprint")?;
 if fp!=digest(&b)?||v["version"]!=1||v["status"]!="installed-addressables-feature-binding-sealed"||v["target"]!="web-webgl2"||v["runtimeQualified"]!=false||v["playerBuildQualified"]!=false||v["nativeQualified"]!=false{return Err("BF5 receipt scope/pin mismatch".into())}
 for k in ["bindingSha256","bf4ReceiptFingerprint","archiveReceiptSha256","compiledAbiSha256"]{if !v[k].as_str().is_some_and(hash_ok){return Err(format!("BF5 invalid pin {k}"))}}
 if !v["bundles"].as_u64().is_some_and(|n|n>0&&n<=128)||!v["assets"].as_u64().is_some_and(|n|n<=8192){return Err("BF5 route quota".into())}
 let rows=v["files"].as_array().ok_or("BF5 files")?;let mut names=BTreeSet::new();let mut total=0u64;
 for f in rows{let name=f["path"].as_str().ok_or("BF5 path")?;let bytes=f["bytes"].as_u64().ok_or("BF5 bytes")?;if !path_ok(name)||!names.insert(name)||bytes==0||bytes>4*1024*1024||!f["sha256"].as_str().is_some_and(hash_ok){return Err("BF5 invalid file".into())}total=total.checked_add(bytes).ok_or("BF5 bytes")?;}
 if rows.len()>32||total>16*1024*1024||!names.contains("bf5-binding.json")||!names.contains("bundle-feature-stripping/bf5-addressables.mjs")||!names.contains("content-addressables/ab4-resource-package.mjs"){return Err("BF5 inventory".into())}
 Ok(Report{value:v})
}
#[cfg(test)]mod tests{use super::*;#[test]fn invalid_receipt(){assert!(decode(b"{}").is_err());}#[test]fn actual_bf5_receipt(){if let Ok(path)=std::env::var("COCOS_BF5_RECEIPT"){let r=decode(&std::fs::read(path).unwrap()).unwrap();assert_eq!(r.value["assets"],6);assert_eq!(r.value["bundles"],4);}}}

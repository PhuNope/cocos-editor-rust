//! BF7 signed update admission readback; cryptographic signature and archive
//! validation are performed by the trusted host and player, not this DTO.
use serde_json::Value;
use std::collections::BTreeSet;
use super::hash_ok;
pub fn validate(base:&Value,manifest:&Value)->Result<(),String>{
 let b=&base["bf6"];let a=&manifest["featureAdmission"];
 if b.is_null(){return if a.is_null(){Ok(())}else{Err("BF7 unexpected signed feature admission".into())}}
 if !b["bf7WitnessSha256"].as_str().is_some_and(hash_ok)||a["version"]!=1||a["remoteExecutableAllowed"]!=false||a["compiledAbiSha256"]!=b["compiledAbiSha256"]||a["admissionSha256"]!=b["admissionSha256"]||a["baseBindingSha256"]!=b["bindingSha256"]||!a["nextBindingSha256"].as_str().is_some_and(hash_ok){return Err("BF7 NEW_APP_REQUIRED: installed ABI or binding differs".into())}
 let rows=a["required"].as_array().ok_or("BF7 required bundle routes")?;let mut seen=BTreeSet::new();
 if rows.is_empty()||rows.len()>128{return Err("BF7 route quota".into())}
 for r in rows{
    let id=r["bundleId"].as_str().ok_or("BF7 bundle identity")?;if !(id.len()<=40&&id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)&&id.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'-'))||!seen.insert(id){return Err("BF7 duplicate/unknown bundle".into())}
    let mut fs=BTreeSet::new();for f in r["features"].as_array().ok_or("BF7 feature list")?{let f=f.as_str().ok_or("BF7 feature identity")?;if f.is_empty()||f.len()>64||!f.bytes().all(|v|v.is_ascii_lowercase()||v.is_ascii_digit()||v==b'-')||!fs.insert(f){return Err("BF7 invalid/duplicate feature".into())}}
    let mut chunks=BTreeSet::new();for c in r["chunks"].as_array().ok_or("BF7 chunk list")?{let c=c.as_str().ok_or("BF7 chunk identity")?;if !(c=="boot"||c.strip_prefix("chunk-").is_some_and(|h|h.len()==20&&h.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))))||!chunks.insert(c){return Err("BF7 invalid/duplicate chunk".into())}}
    if fs.len()>64||chunks.len()>128||!chunks.contains("boot"){return Err("BF7 feature/chunk quota".into())}
 }
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;use serde_json::json;
 #[test]fn rejects_uninstalled_or_executable(){let pin="a".repeat(64);let base=json!({"bf6":{"bf7WitnessSha256":pin,"compiledAbiSha256":pin,"admissionSha256":pin,"bindingSha256":pin}});let m=json!({"featureAdmission":{"version":1,"remoteExecutableAllowed":false,"compiledAbiSha256":pin,"admissionSha256":pin,"baseBindingSha256":pin,"nextBindingSha256":pin,"required":[{"bundleId":"main","features":["base"],"chunks":["boot"]}]}});assert!(validate(&base,&m).is_ok());let mut bad=m.clone();bad["featureAdmission"]["compiledAbiSha256"]=json!("0".repeat(64));assert!(validate(&base,&bad).is_err());bad=m.clone();bad["featureAdmission"]["remoteExecutableAllowed"]=json!(true);assert!(validate(&base,&bad).is_err());assert!(validate(&json!({}),&m).is_err());}
 #[test]fn actual_signed_receipt(){if let (Ok(base),Ok(report))=(std::env::var("COCOS_BF7_BASE_REPORT"),std::env::var("COCOS_BF7_SIGNED_MANIFEST")){let b:Value=serde_json::from_slice(&std::fs::read(base).unwrap()).unwrap();let m:Value=serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();validate(&b,&m).unwrap();}}
}

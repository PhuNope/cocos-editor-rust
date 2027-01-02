//! BF1 checked, detached report; never an executable build admission.
use serde_json::Value;
use std::collections::BTreeSet;
use super::{embedded,hash_ok};
use crate::domain::content_addressables::planner::digest;
#[derive(Clone,Debug)]
pub struct Report{pub value:Value}
fn arr<'a>(v:&'a Value,key:&str)->Result<&'a Vec<Value>,String>{v[key].as_array().ok_or_else(||format!("BF1 missing {key}"))}
fn ids<'a>(v:&'a Value,key:&str)->Result<BTreeSet<&'a str>,String>{
 let mut s=BTreeSet::new();for row in arr(v,key)?{let id=row.as_str().ok_or("BF1 nonstring ID")?;if !s.insert(id){return Err("BF1 duplicate ID".into())}}Ok(s)
}
pub fn decode(raw:&[u8])->Result<Report,String>{
 if raw.len()>8*1024*1024+1{return Err("BF1 report quota".into())}
 let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
 let mut body=v.clone();let fp=body.as_object_mut().and_then(|o|o.remove("fingerprint")).ok_or("BF1 missing fingerprint")?;
 if fp!=digest(&body)?||v["version"]!=1||v["target"]!="web-webgl2"||v["buildQualified"]!=false||v["stripAllowed"]!=false||v["lazyEnabled"]!=false{return Err("BF1 invalid advisory identity".into())}
 let inv=embedded().map_err(str::to_owned)?;let p=&v["pins"];
 if p["bf0Fingerprint"]!=inv.fingerprint||p["bf0SourceSha256"]!=inv.source_sha256{return Err("BF1 BF0 pin mismatch".into())}
 for k in ["savedRevision","sourceFingerprint","configFingerprint","presetFingerprint","fc1Fingerprint","projectSettingsSha256"]{if !p[k].as_str().is_some_and(hash_ok){return Err(format!("BF1 invalid {k}"))}}
 if !p["presetId"].as_str().is_some_and(|s|!s.is_empty())||!v["profile"]["id"].as_str().is_some_and(|s|!s.is_empty()){return Err("BF1 missing scope".into())}
 let checked=v["layoutStatus"]=="checked";
 if !checked&&v["layoutStatus"]!="blocked"{return Err("BF1 layout status".into())}
 for k in ["layoutFingerprint","logicalFingerprint"]{if checked&&!p[k].as_str().is_some_and(hash_ok)||!checked&&!p[k].is_null(){return Err("BF1 layout pin mismatch".into())}}
 let logical=inv.logical.iter().map(|f|f.id.as_str()).collect::<BTreeSet<_>>();
 let compiler=inv.compiler.iter().map(|f|f.id.as_str()).collect::<BTreeSet<_>>();
 let mut groups=BTreeSet::new();let mut unknown=arr(&v,"globalUnknown")?.len();let mut conflicts=arr(&v,"globalConflicts")?.len();
 if v["startup"]["id"]!="startup"{return Err("BF1 startup row missing".into())}
 for g in std::iter::once(&v["startup"]).chain(arr(&v,"bundles")?){
  let id=g["id"].as_str().ok_or("BF1 group ID")?;if !groups.insert(id){return Err("BF1 duplicate scope".into())}
  let u=arr(g,"unknown")?.len();let c=arr(g,"conflicts")?.len();unknown+=u;conflicts+=c;
  let required=ids(g,"requiredFeatures")?;let direct=ids(g,"directFeatures")?;let transitive=ids(g,"transitiveFeatures")?;
  if !required.is_subset(&logical)||!direct.is_disjoint(&transitive)||direct.union(&transitive).copied().collect::<BTreeSet<_>>()!=required||g["status"]!=if u>0{"unknown"}else if c>0{"conflict"}else{"checked"}{return Err("BF1 invalid scope closure".into())}
  let mut features=BTreeSet::new();for f in arr(g,"features")?{let i=f["id"].as_str().ok_or("BF1 feature ID")?;if !features.insert(i)||f["direct"].as_bool()!=Some(direct.contains(i))||arr(f,"reasonSamples")?.is_empty(){return Err("BF1 invalid feature evidence".into())}}
  if features!=required{return Err("BF1 missing feature evidence".into())}
  let mut units=BTreeSet::new();for f in arr(g,"compilerDemand")?{let i=f["id"].as_str().ok_or("BF1 compiler ID")?;if !compiler.contains(i)||!units.insert(i)||arr(f,"reasonSamples")?.is_empty(){return Err("BF1 invalid compiler evidence".into())}}
  if id!="startup"&&(!g["compiledBytes"].is_null()||!g["physicalFeatureBytes"].is_null()){return Err("BF1 cannot report compiled size".into())}
 }
 let complete=checked&&unknown==0&&conflicts==0;
 if v["unknownCount"].as_u64()!=Some(unknown as u64)||v["conflictCount"].as_u64()!=Some(conflicts as u64)||v["discoveryComplete"].as_bool()!=Some(complete)||v["status"]!=if complete{"bundle-discovery-advisory"}else{"review-required"}||!ids(&v,"installedRequired")?.is_subset(&logical){return Err("BF1 inconsistent report findings".into())}
 Ok(Report{value:v})
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn rejects_unqualified_or_forged_report(){assert!(decode(b"{}").is_err());assert!(decode(b"{\"buildQualified\":true}").is_err());}
 #[test]fn actual_bf1_report_readback(){
  let Some(path)=std::env::var_os("COCOS_BF1_REPORT")else{return};let raw=std::fs::read(path).unwrap();
  let r=decode(&raw).unwrap();assert_eq!(r.value["layoutStatus"],"checked");assert_eq!(r.value["stripAllowed"],false);
  let mut v=r.value;v["stripAllowed"]=Value::Bool(true);v.as_object_mut().unwrap().remove("fingerprint");let fp=digest(&v).unwrap();v["fingerprint"]=Value::String(fp);assert!(decode(&serde_json::to_vec(&v).unwrap()).is_err());
 }
}

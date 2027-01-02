//! BF8 detached local WebGL2 qualification readback. No device certification.
use serde_json::{Value,json};
use std::collections::BTreeMap;
use crate::domain::content_addressables::planner::{canonical,digest};
const KEYS:&[&str]=&["bootRequests","bootBytes","bootEngineRequests","bootEngineBytes","bootArchiveRequests","bootArchiveBytes","lateRequests","lateBytes","lateEngineRequests","lateEngineBytes","lateArchiveRequests","lateArchiveBytes","repeatRequests","repeatBytes","firstPlayableMs","lateLoadMs","repeatLoadMs","jsHeapBytes","installedBytes","bootEngineRegressionBytes","bootRegressionBytes","firstPlayableRegressionMs"];
fn sha(v:&Value)->bool{v.as_str().is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))}
fn num(v:&Value)->Result<u64,String>{v.as_u64().ok_or_else(||"BF8 invalid numeric metric".into())}
pub fn budget(data:&Value)->Result<(),String>{let m=data.as_object().ok_or("BF8 budget object required")?;if m.iter().any(|(k,v)|!KEYS.contains(&k.as_str())||v.as_u64().is_none_or(|n|n>9_007_199_254_740_991)){return Err("BF8 invalid budget metric or cap".into())}Ok(())}
fn trace(v:&Value)->Result<[u64;6],String>{
 let rows=v.as_array().filter(|x|x.len()<=4096).ok_or("BF8 trace quota")?;let mut out=[0u64;6];
 for r in rows{let path=r["path"].as_str().filter(|s|s.len()<=240&&!s.contains("..")&&!s.contains('\\')).ok_or("BF8 invalid trace path")?;
  let bytes=num(&r["bytes"])?;if bytes>256*1024*1024{return Err("BF8 trace bytes quota".into())}
  let method=r["method"].as_str().ok_or("BF8 trace method")?;let status=num(&r["status"])?;
  if method=="HEAD"||(method=="GET"&&path=="favicon.ico"&&status==404){continue}
  if method!="GET"||!matches!(status,200|206){return Err("BF8 unexpected failed request".into())}
  out[0]+=1;out[1]+=bytes;if path.starts_with("engine/")&&(path.ends_with(".js")||path.ends_with(".mjs")){out[2]+=1;out[3]+=bytes}if path.ends_with(".data"){out[4]+=1;out[5]+=bytes}
 }Ok(out)
}
#[derive(Clone,Debug)] pub struct Report{pub value:Value,pub passed:bool}
impl Report{
 /// Maxima for the side-by-side Settings table. Raw samples have already
 /// been checked by decode; FC3 has no Addressables late-load API.
 pub fn comparison(&self)->Result<Vec<(String,Vec<Value>)>,String>{
  let names=["fc3","resident","lazy"];let mut rows=vec![];
  for (label,phase,index) in [("Boot HTTP requests","boot",0),("Boot payload bytes","boot",1),("Boot Engine requests","boot",2),("Boot Engine bytes","boot",3),("Boot archive requests","boot",4),("Boot archive bytes","boot",5),("Late HTTP requests","late",0),("Late payload bytes","late",1),("Late Engine requests","late",2),("Late Engine bytes","late",3),("Repeat HTTP requests","repeat",0),("Repeat payload bytes","repeat",1)]{
   let mut cells=vec![];for name in names{if name=="fc3"&&phase!="boot"{cells.push(Value::Null);continue}let mut peak=0;for sample in self.value[name].as_array().ok_or("BF8 samples")?{peak=peak.max(trace(&sample[phase])?[index]);}cells.push(json!(peak));}rows.push((label.into(),cells));
  }
  for (label,key) in [("First playable frame (ms)","firstPlayableMs"),("Late bundle load (ms)","lateLoadMs"),("Repeat load (ms)","repeatLoadMs"),("Renderer JS heap (bytes)","jsHeapBytes")]{let mut cells=vec![];for name in names{let samples=self.value[name].as_array().ok_or("BF8 samples")?;let mut peak=Some(0u64);for s in samples{peak=peak.zip(s[key].as_u64()).map(|(a,b)|a.max(b));}cells.push(json!(peak));}rows.push((label.into(),cells));}
  Ok(rows)
 }
}
pub fn decode(raw:&[u8],pin:&str)->Result<Report,String>{
 if raw.len()>8*1024*1024{return Err("BF8 report quota".into())}
 let v:Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;if canonical(&v)?!=raw{return Err("BF8 report canonical bytes mismatch".into())}
 let mut body=v.clone();let fingerprint=body.as_object_mut().and_then(|o|o.remove("fingerprint")).ok_or("BF8 report fingerprint missing")?;
 if fingerprint!=pin||!sha(&fingerprint)||digest(&body)?!=pin{return Err("BF8 report fingerprint mismatch".into())}
 if v["version"]!=1||v["target"]!="web-webgl2"||v["measurement"]["deviceQualified"]!=false||v["measurement"]["productionQualified"]!=false||!v["measurement"]["gpuBytes"].is_null()||v["browser"].as_str().is_none_or(|s|!s.contains("Chrome/"))||["sourcePin","residentPin","lazyPin","sceneSha256"].iter().any(|k|!sha(&v[*k]))||v["residentPin"]==v["lazyPin"]{return Err("BF8 invalid report header".into())}
 let count=num(&v["sampleCount"])? as usize;if !(1..=5).contains(&count){return Err("BF8 invalid sample count".into())}
 let mut frame=None;let mut scene=None;let mut resident_peak=[0;6];let mut lazy_boot=[0;6];let mut lazy_late=[0;6];let mut lazy_repeat=[0;6];let mut metrics:BTreeMap<String,Value>=BTreeMap::new();let mut resident_frame=0;let mut first=0;let mut late=0;let mut repeat=0;let mut heap=Some(0u64);
 for key in ["fc3","resident","lazy"]{
  let rows=v[key].as_array().filter(|a|a.len()==count).ok_or("BF8 missing sample")?;
  for sample in rows{if !sha(&sample["frameSha256"])||sample["scene"].as_str().is_none_or(|s|s.is_empty()||s.len()>256)||sample["webgl2"]!=true{return Err("BF8 actual frame/scene proof".into())}
   if frame.as_ref().is_some_and(|x|x!=&sample["frameSha256"])||scene.as_ref().is_some_and(|x|x!=&sample["scene"]){return Err("BF8 same-scene frame mismatch".into())}
   frame=Some(sample["frameSha256"].clone());scene=Some(sample["scene"].clone());let boot=trace(&sample["boot"])?;let f=num(&sample["firstPlayableMs"])?;
   if !sample["jsHeapBytes"].is_null(){num(&sample["jsHeapBytes"])?;}
   if key=="fc3"{if ["late","repeat","lateLoadMs","repeatLoadMs","retained"].iter().any(|k|!sample[*k].is_null()){return Err("BF8 FC3 late bundles unavailable".into())}continue}
   if sample["retained"]!=true{return Err("BF8 lease proof missing".into())}
   let l=trace(&sample["late"])?;let r=trace(&sample["repeat"])?;let lm=num(&sample["lateLoadMs"])?;let rm=num(&sample["repeatLoadMs"])?;
   if key=="resident"{for i in 0..6{resident_peak[i]=resident_peak[i].max(boot[i]);}resident_frame=resident_frame.max(f);}
   else{for i in 0..6{lazy_boot[i]=lazy_boot[i].max(boot[i]);lazy_late[i]=lazy_late[i].max(l[i]);lazy_repeat[i]=lazy_repeat[i].max(r[i]);}first=first.max(f);late=late.max(lm);repeat=repeat.max(rm);heap=heap.zip(sample["jsHeapBytes"].as_u64()).map(|(a,b)|a.max(b));}
  }
 }
 for (prefix,group) in [("boot",lazy_boot),("late",lazy_late)]{for (i,key) in ["Requests","Bytes","EngineRequests","EngineBytes","ArchiveRequests","ArchiveBytes"].iter().enumerate(){metrics.insert(format!("{prefix}{key}"),json!(group[i]));}}
 for (k,n) in [("repeatRequests",lazy_repeat[0]),("repeatBytes",lazy_repeat[1]),("firstPlayableMs",first),("lateLoadMs",late),("repeatLoadMs",repeat),("installedBytes",num(&v["installedBytes"])?),("bootEngineRegressionBytes",lazy_boot[3].saturating_sub(resident_peak[3])),("bootRegressionBytes",lazy_boot[1].saturating_sub(resident_peak[1])),("firstPlayableRegressionMs",first.saturating_sub(resident_frame))]{metrics.insert(k.into(),json!(n));}
 metrics.insert("jsHeapBytes".into(),json!(heap));
 if v["metrics"]!=json!(metrics){return Err("BF8 measured metrics mismatch".into())}
 budget(&v["budget"])?;
 let violations=v["budget"].as_object().unwrap().iter().filter_map(|(k,max)|{let actual=&metrics[k];if actual.as_u64().is_none_or(|n|n>max.as_u64().unwrap()){Some(json!({"metric":k,"actual":actual,"max":max}))}else{None}}).collect::<Vec<_>>();
 let passed=violations.is_empty();
 if v["result"]!=json!({"passed":passed,"violations":violations})||v["status"]!=if passed{"local-webgl2-qualified"}else{"budget-blocked"}{return Err("BF8 false budget claim".into())}
 Ok(Report{value:v,passed})
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn strict_caps_and_report(){assert!(budget(&json!({"bootRequests":0,"jsHeapBytes":5})).is_ok());assert!(budget(&json!({"gpuBytes":5})).is_err());assert!(budget(&json!({"bootBytes":-1})).is_err());assert!(decode(b"{}",&"0".repeat(64)).is_err());}
 #[test]fn measured_trace(){assert_eq!(trace(&json!([{"path":"engine/a.js","method":"GET","status":200,"bytes":10},{"path":"content/x.data","method":"GET","status":206,"bytes":5}])).unwrap(),[2,15,1,10,1,5]);assert!(trace(&json!([{"path":"engine/a.js","method":"GET","status":404,"bytes":0}])).is_err());}
 #[test]fn actual_bf8_report(){if let Ok(p)=std::env::var("COCOS_BF8_REPORT"){let bytes=std::fs::read(p).unwrap();let v:Value=serde_json::from_slice(&bytes).unwrap();let r=decode(&bytes,v["fingerprint"].as_str().unwrap()).unwrap();assert!(r.passed);assert_eq!(r.value["metrics"]["repeatRequests"],0);let mut bad=v.clone();bad["metrics"]["bootRequests"]=json!(0);assert!(decode(&canonical(&bad).unwrap(),v["fingerprint"].as_str().unwrap()).is_err());}}
}

//! EV5 reference audit: read persisted event values only, including nested
//! managed graph table, arrays, records and maps. Never execute a callable.
use crate::domain::semantic::managed_authoring::{GraphDraft,SLOT};
use serde_json::Value as J;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Usage{pub owner:String,pub field:String,pub listener:String,pub method:String,pub enabled:bool}
fn walk_wire(v:&J,path:&str,owner:&str,method:&str,out:&mut Vec<Usage>,depth:usize){
    if depth>64||out.len()>=10_000{return}
    if v["t"]=="event"{
        if let Ok(d)=serde_json::from_value::<super::serializable_event::Document>(v["v"].clone()){
            for row in d.bindings{if row.method.id==method{out.push(Usage{owner:owner.into(),field:path.into(),listener:row.listener_id,method:row.method.id,enabled:row.enabled});}}
        }return
    }
    match v{J::Array(a)=>for (i,x) in a.iter().enumerate(){walk_wire(x,&format!("{path}[{i}]"),owner,method,out,depth+1)},J::Object(m)=>for (k,x) in m{walk_wire(x,&format!("{path}.{k}"),owner,method,out,depth+1)},_=>()}
}
pub fn draft_usage(raw:&str,owner:&str,method:&str)->Result<Vec<Usage>,String>{
    let d=GraphDraft::parse_unbound(raw)?;
    let doc=serde_json::to_value(d.document).map_err(|e|e.to_string())?;
    let mut out=Vec::new();walk_wire(&doc,"graph",&format!("{owner} · {}",d.host),method,&mut out,0);Ok(out)
}
pub fn authored_usage(raw:&str,asset:&str,method:&str)->Result<Vec<Usage>,String>{
    if raw.len()>16*1024*1024{return Err("EV5 authored usage input too large".into())}
    let root:J=serde_json::from_str(raw).map_err(|e|e.to_string())?;
    fn traverse(v:&J,path:&str,asset:&str,method:&str,out:&mut Vec<Usage>,depth:usize)->Result<(),String>{
        if depth>64||out.len()>=10_000{return Err("EV5 usage quota exceeded".into())}
        match v{J::Object(m)=>{
            if let Some(slot)=m.get(SLOT){
                let Some(raw)=slot.get("v").and_then(J::as_str).filter(|_|slot["t"]=="string")else{return Err(format!("Invalid managed owner at {path}"))};
                out.extend(draft_usage(raw,&format!("{asset} {path}"),method)?);
            }
            for (k,x) in m{if k!=SLOT{traverse(x,&format!("{path}.{k}"),asset,method,out,depth+1)?;}}
        },J::Array(a)=>for (i,x) in a.iter().enumerate(){traverse(x,&format!("{path}[{i}]"),asset,method,out,depth+1)?;},_=>()};Ok(())
    }
    let mut out=Vec::new();traverse(&root,"$",asset,method,&mut out,0)?;Ok(out)
}
#[cfg(test)]
#[test]
fn exact_method_usage_in_nested_record_and_shared_table(){
 use serde_json::json;
 let raw=serde_json::to_string(&json!({"version":1,"host":"C","source":"assets/c.ts","next_id":2,"document":{"serialization_version":1,"props":{"record":{"t":"record","v":[{"key":"a","value":{"t":"event","v":{"declaration":{"version":1,"eventId":"e","parameters":[]},"bindings":[{"listenerId":"x","enabled":false,"target":{"kind":"static","id":"C"},"method":{"id":"m","declaringTypeId":"C","signatureId":"s","parameters":[]},"arguments":[]}]}}}]}},"managed_objects":{}}})).unwrap();
 let asset=json!({"props":{(SLOT):{"t":"string","v":raw}}});
 let rows=authored_usage(&asset.to_string(),"db://assets/a.asset","m").unwrap();
 assert_eq!(rows.len(),1);assert!(!rows[0].enabled);assert!(rows[0].field.contains("record"));
 assert!(authored_usage(&asset.to_string(),"a","not-m").unwrap().is_empty());
}

//! EV8 fail-closed admission, not a runtime adapter. The retired identifiers
//! are recognized only to give a useful offline migration diagnostic.
use std::collections::BTreeMap;
use serde_json::Value as J;
use crate::domain::{Scene,Value,semantic::managed_authoring::SLOT};
use super::{event_migration,legacy_offline};
const MESSAGE:&str="EV8 retired authored callback; run Project Health → EV7 offline migration and rebuild";
pub fn retired_type(s:&str)->bool{
    matches!(s,"cc.ClickEvent"|"cc.EventHandler"|"Component.EventHandler"|"EventHandler"|"cc.SerializedSignalBinding"|"cocos.SerializedSignalBinding.v1")
}
fn retired_field(host:&str,field:&str)->bool{
    event_migration::is_legacy_field(host,field)||matches!(host,"cc.Button"|"cc.Toggle")&&field==legacy_offline::PROPERTY
}
fn fail(path:&str)->String{format!("{MESSAGE}: {path}")}
fn walk_value(v:&Value,depth:usize)->Result<(),String>{
    if depth>64{return Err("EV8 property depth limit".into())}
    match v{
        Value::Object{type_id,fields}=>{
            if retired_type(type_id){return Err(fail(type_id))}
            for x in fields.values(){walk_value(x,depth+1)?;}
        },
        Value::Array(a)=>for x in a{walk_value(x,depth+1)?},
        _=>()
    }Ok(())
}
pub fn reject_props(host:&str,props:&BTreeMap<String,Value>)->Result<(),String>{
    if retired_type(host){return Err(fail(host))}
    for(k,v)in props{
        if retired_field(host,k){return Err(fail(&format!("{host}.{k}")))}
        walk_value(v,0)?;
        if k==SLOT{if let Some(raw)=v.as_str(){if let Ok(doc)=serde_json::from_str::<J>(raw){reject_json(&doc)?;}}}
    }Ok(())
}
pub fn reject_scene(scene:&Scene)->Result<(),String>{
    for n in scene.nodes(){for c in &n.components{reject_props(&c.type_id,&c.props).map_err(|e|format!("Node {} component {}: {e}",n.id.0,c.id.0))?;}}Ok(())
}
pub fn reject_json(root:&J)->Result<(),String>{
    let mut pending=vec![(root,0usize)];let mut envelopes=0usize;let mut count=0usize;
    while let Some((v,depth))=pending.pop(){
        count+=1;if count>2_000_000||depth>128{return Err("EV8 authored data admission budget".into())}
        match v{
            J::Object(o)=>{
                // Native object table, Editor Component, typed Value::Object,
                // and sparse prefab component override.
                for key in ["__type__","type_id","type"]{
                    if let Some(host)=v[key].as_str(){
                        if key=="type"&&!o.contains_key("props"){continue}
                        if retired_type(host){return Err(fail(host))}
                        if key!="type"||o.contains_key("props"){
                            for name in o.keys(){if retired_field(host,name){return Err(fail(&format!("{host}.{name}")))}}
                            if let Some(p)=v["props"].as_object(){for name in p.keys(){if retired_field(host,name){return Err(fail(&format!("{host}.{name}")))}}}
                        }
                    }
                }
                for(k,x)in o{
                    if k==SLOT||k=="_managedGraphDocument"{
                        let raw=if k==SLOT{x["v"].as_str()}else{x.as_str()};
                        if let Some(s)=raw{if let Ok(doc)=serde_json::from_str::<J>(s){envelopes+=1;reject_managed_json(&doc)?;}}
                    }
                    if x.is_object()||x.is_array(){pending.push((x,depth+1));}
                }
            },
            J::Array(a)=>for x in a{if x.is_object()||x.is_array(){pending.push((x,depth+1));}},
            _=>()
        }
        if pending.len()>2_000_000||envelopes>4096{return Err("EV8 authored data admission budget".into())}
    }
    Ok(())
}
fn reject_managed_json(root:&J)->Result<(),String>{
    let mut pending=vec![(root,0usize)];let mut count=0usize;
    while let Some((v,depth))=pending.pop(){count+=1;if count>100_000||depth>64{return Err("EV8 managed document admission budget".into())}
        match v{J::Object(o)=>{for key in ["__type__","type_id"]{if v[key].as_str().is_some_and(retired_type){return Err(fail(v[key].as_str().unwrap()))}}
            for x in o.values(){if x.is_object()||x.is_array(){pending.push((x,depth+1));}}},
            J::Array(a)=>for x in a{if x.is_object()||x.is_array(){pending.push((x,depth+1));}},_=>()}
    }Ok(())
}
pub fn reject_payload(bytes:&[u8])->Result<(),String>{
    match serde_json::from_slice::<J>(bytes){
        Ok(doc)=>reject_json(&doc),
        Err(_) if bytes.windows(13).any(|w|w==b"cc.ClickEvent")||bytes.windows(b"cc.SerializedSignalBinding".len()).any(|w|w==b"cc.SerializedSignalBinding")=>Err(fail("malformed legacy payload")),
        Err(_)=>Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;use serde_json::json;
    #[test]fn rejects_old_types_and_empty_fields_but_leaves_unrelated_node_events(){
        for v in [json!([{"__type__":"cc.ClickEvent"}]),json!({"__type__":"cc.Button","clickEvents":[]}),json!({"type_id":"cc.Toggle","props":{"serializedClickSignals":{"t":"array","v":[]}}}),json!({"type":"cc.EditBox","props":{"textChanged":[]}})]{assert!(reject_json(&v).is_err());}
        assert!(reject_json(&json!({"__type__":"Game.Unrelated","clickEvents":[],"name":"cc.ClickEvent","type":"EventHandler"})).is_ok());
        assert!(reject_json(&json!({"__type__":"cc.Button","_managedGraphDocument":"{\"props\":{\"note\":{\"t\":\"string\",\"v\":\"cc.ClickEvent\"}}}"})).is_ok());
    }
}

//! EV2 compiler catalogue. Detached data only: no callable execution or reflection.
use super::serializable_event::{self as ev, Argument, Document, Method, ScalarType, TargetKind};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};

const MAX_CATALOG_BYTES:usize=8*1024*1024;
const MAX_TYPES:usize=4096;
const MAX_METHODS:usize=4096;
const MAX_ALIASES:usize=16384;
const MAX_CONVERTERS:usize=256;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum ClassKind{Component,Scriptable,Plain}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Class{
    pub id:String,pub kind:ClassKind,pub file:String,pub name:String,pub base_ids:Vec<String>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Exposure{Public,Explicit}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Access{Public,Protected,Private}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Member{Method,Setter}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum ReturnType{Void,Boolean,Number,String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Callable{
    pub method:Method,pub kind:TargetKind,pub aliases:Vec<String>,pub file:String,pub class_name:String,
    pub name:String,pub member:Member,pub access:Access,pub exposure:Exposure,pub return_type:ReturnType,
    pub parameter_names:Vec<String>,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Converter{
    pub id:String,pub from:ScalarType,pub to:ScalarType,pub declaring_type_id:String,pub file:String,
    pub class_name:String,pub name:String,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct EventDeclaration{
    pub declaring_type_id:String,pub file:String,pub name:String,pub parameter_names:Vec<String>,pub declaration:ev::Declaration,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire{
    pub version:u32,pub typescript:String,pub types:Vec<Class>,pub methods:Vec<Callable>,pub converters:Vec<Converter>,#[serde(default)] pub events:Vec<EventDeclaration>,
}
#[derive(Clone,Debug)]
pub struct CallableCatalog{
    wire:Wire,types:BTreeMap<String,usize>,methods:BTreeMap<String,usize>,aliases:BTreeMap<String,usize>,
    converters:BTreeMap<String,(ScalarType,ScalarType)>,
}
fn stable(s:&str)->Result<(),String>{if ev::id(s){Ok(())}else{Err("Invalid stable callable identity".into())}}
fn label(s:&str)->bool{!s.is_empty()&&s.len()<=512&&!s.chars().any(char::is_control)}
fn source(s:&str)->bool{s.starts_with("assets/")&&s.ends_with(".ts")&&!s.ends_with(".d.ts")&&s.len()<=1024
    &&!s.contains(['\\',':','\0'])&&s.split('/').all(|p|!matches!(p,""|"."|".."|"editor"|"node_modules"))}
impl CallableCatalog{
    pub fn parse(bytes:&[u8])->Result<Self,String>{
        if bytes.len()>MAX_CATALOG_BYTES{return Err("Callable catalog exceeds 8 MiB".into())}
        Self::new(serde_json::from_slice(bytes).map_err(|e|e.to_string())?)
    }
    pub fn new(wire:Wire)->Result<Self,String>{
        if wire.version!=1||wire.typescript!="5.8.3"||wire.types.len()>MAX_TYPES||wire.methods.len()>MAX_METHODS||wire.converters.len()>MAX_CONVERTERS||wire.events.len()>MAX_METHODS{
            return Err("Unsupported callable catalog version or quota".into())
        }
        let mut types=BTreeMap::new();let mut methods=BTreeMap::new();let mut aliases=BTreeMap::new();
        let mut converters=BTreeMap::from([("ev2:bool-to-string".into(),(ScalarType::Boolean,ScalarType::String)),("ev2:number-to-string".into(),(ScalarType::Number,ScalarType::String))]);
        for (i,c) in wire.types.iter().enumerate(){
            stable(&c.id)?;
            if (!source(&c.file)&&!super::event_authoring::native_type(c))||!label(&c.name)||types.insert(c.id.clone(),i).is_some()||c.base_ids.len()>MAX_TYPES{return Err("Invalid or duplicate callable type".into())}
        }
        // Compiler supplies transitive base IDs. Each must exist, be unique,
        // same category, and never form a self/reciprocal cycle.
        for c in &wire.types{
            let mut seen=BTreeSet::new();
            for id in &c.base_ids{
                let b=&wire.types[*types.get(id).ok_or("Unknown callable base type")?];
                if id==&c.id||!seen.insert(id)||b.kind!=c.kind||b.base_ids.contains(&c.id)||!b.base_ids.iter().all(|x|c.base_ids.contains(x)){
                    return Err("Invalid callable base closure".into())
                }
            }
        }
        for(i,m)in wire.methods.iter().enumerate(){
            stable(&m.method.id)?;stable(&m.method.signature_id)?;ev::parameters(&m.method.parameters)?;
            let c=&wire.types[*types.get(&m.method.declaring_type_id).ok_or("Unknown declaring callable type")?];
            let kind=match m.kind{TargetKind::Static=>true,TargetKind::Component=>c.kind==ClassKind::Component,TargetKind::Scriptable=>c.kind==ClassKind::Scriptable};
            if !kind||(m.file==super::event_authoring::BUILTIN_SOURCE&&!super::event_authoring::native_callable(m))||m.file!=c.file||m.class_name!=c.name||!label(&m.name)||m.parameter_names.len()!=m.method.parameters.len()||m.parameter_names.iter().any(|n|!label(n))
                ||m.aliases.len()>32||matches!(m.exposure,Exposure::Public)&&(m.access!=Access::Public||m.member!=Member::Method||m.return_type!=ReturnType::Void)
                ||m.member==Member::Setter&&(m.method.parameters.len()!=1||m.return_type!=ReturnType::Void)
                ||methods.insert(m.method.id.clone(),i).is_some(){return Err("Invalid or duplicate callable method".into())}
        }
        for(i,m)in wire.methods.iter().enumerate(){
            for alias in &m.aliases{
                stable(alias)?;
                if methods.contains_key(alias)||aliases.insert(alias.clone(),i).is_some()||aliases.len()>MAX_ALIASES{return Err("Duplicate or ambiguous callable alias".into())}
            }
        }
        for c in &wire.converters{
            stable(&c.id)?;
            let owner=&wire.types[*types.get(&c.declaring_type_id).ok_or("Unknown converter declaring type")?];
            if c.file==super::event_authoring::BUILTIN_SOURCE||c.file!=owner.file||c.class_name!=owner.name||!label(&c.name)||converters.insert(c.id.clone(),(c.from,c.to)).is_some(){return Err("Duplicate or malformed converter".into())}
        }
        let mut event_ids=BTreeSet::new();
        for e in &wire.events{
            stable(&e.declaration.event_id)?;ev::parameters(&e.declaration.parameters)?;
            let c=&wire.types[*types.get(&e.declaring_type_id).ok_or("Unknown event declaring type")?];
            if e.declaration.version!=1||e.file!=c.file||!label(&e.name)||e.parameter_names.len()!=e.declaration.parameters.len()
                ||e.parameter_names.iter().any(|n|!label(n))||!event_ids.insert(&e.declaration.event_id){return Err("Invalid or duplicate event declaration".into())}
        }
        Ok(Self{wire,types,methods,aliases,converters})
    }
    pub fn wire(&self)->&Wire{&self.wire}
    pub fn method(&self,id:&str)->Option<&Callable>{self.methods.get(id).map(|i|&self.wire.methods[*i])}
    /// Explicit repair suggestion only. Never make a stale listener executable.
    pub fn repair_alias(&self,id:&str)->Option<&Callable>{self.aliases.get(id).map(|i|&self.wire.methods[*i])}
    pub fn candidates(&self,type_id:&str,kind:TargetKind)->Vec<&Callable>{
        let Some(idx)=self.types.get(type_id)else{return vec![]};
        let t=&self.wire.types[*idx];
        self.wire.methods.iter().filter(|m|m.kind==kind&&(m.method.declaring_type_id==type_id||
            kind!=TargetKind::Static&&t.base_ids.contains(&m.method.declaring_type_id))).collect()
    }
    pub fn converter_candidates(&self,from:ScalarType,to:ScalarType)->Vec<&str>{
        self.converters.iter().filter(|(_,p)|**p==(from,to)).map(|(id,_)|id.as_str()).collect()
    }
    /// Type/signature and conversion compatibility checked separately from
    /// native target existence. EV3 owns exact scene/SO asset identity.
    pub fn validate_document(&self,input:&Document)->Result<Document,String>{
        let doc=input.checked()?;
        for row in &doc.bindings{
            let method=self.method(&row.method.id).ok_or_else(||format!("Listener {}: unknown callable {}; explicit repair required",row.listener_id,row.method.id))?;
            if method.method!=row.method||method.kind!=row.target.kind{return Err(format!("Listener {}: callable signature or target kind changed ({})",row.listener_id,row.method.id))}
            for arg in &row.arguments{
                if let Argument::Converted{parameter_id,event_parameter_id,converter_id}=arg{
                    let from=doc.declaration.parameters.iter().find(|p|p.id==*event_parameter_id).ok_or("Missing event parameter")?;
                    let to=row.method.parameters.iter().find(|p|p.id==*parameter_id).ok_or("Missing method parameter")?;
                    if self.converters.get(converter_id)!=Some(&(from.scalar_type,to.scalar_type)){return Err(format!("Listener {}: unknown or incompatible converter {}",row.listener_id,converter_id))}
                }
            }
        }
        Ok(doc)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    fn base()->serde_json::Value{
        json!({"version":1,"typescript":"5.8.3","types":[
            {"id":"Game.Actor","kind":"component","file":"assets/game.ts","name":"Actor","baseIds":[]},
            {"id":"Game.Derived","kind":"component","file":"assets/game.ts","name":"Derived","baseIds":["Game.Actor"]}],
            "methods":[{"method":{"id":"m","declaringTypeId":"Game.Actor","signatureId":"sig","parameters":[{"id":"p","type":"string"}]},"kind":"component","aliases":["old"],"file":"assets/game.ts","className":"Actor","name":"Set","member":"method","access":"public","exposure":"public","returnType":"void","parameterNames":["s"]}],
            "converters":[{"id":"Game.Format","from":"number","to":"string","declaringTypeId":"Game.Actor","file":"assets/game.ts","className":"Actor","name":"Format"}]})
    }
    fn doc()->serde_json::Value{
        json!({"declaration":{"version":1,"eventId":"event","parameters":[{"id":"x","type":"number"}]},"bindings":[{"listenerId":"a","enabled":true,"target":{"kind":"component","id":"scene/component"},"method":{"id":"m","declaringTypeId":"Game.Actor","signatureId":"sig","parameters":[{"id":"p","type":"string"}]},"arguments":[{"parameterId":"p","source":"converted","eventParameterId":"x","converterId":"Game.Format"}]}]})
    }
    #[test]fn checked_candidates_and_explicit_conversion(){
        let c=CallableCatalog::parse(&serde_json::to_vec(&base()).unwrap()).unwrap();
        assert_eq!(c.candidates("Game.Derived",TargetKind::Component).len(),1);
        assert!(c.candidates("Game.Derived",TargetKind::Static).is_empty());assert_eq!(c.repair_alias("old").unwrap().method.id,"m");assert!(c.method("old").is_none());
        let d=Document::parse(&serde_json::to_vec(&doc()).unwrap()).unwrap();assert!(c.validate_document(&d).is_ok());
        assert_eq!(c.converter_candidates(ScalarType::Number,ScalarType::String),vec!["Game.Format","ev2:number-to-string"]);
        for (path,v) in [("/bindings/0/method/id",json!("old")),("/bindings/0/method/signatureId",json!("bad")),("/bindings/0/arguments/0/converterId",json!("ev2:bool-to-string")),("/bindings/0/target/kind",json!("scriptable"))]{
            let mut x=doc();*x.pointer_mut(path).unwrap()=v;
            let d=Document::parse(&serde_json::to_vec(&x).unwrap()).unwrap();assert!(c.validate_document(&d).is_err(),"{path}");
        }
    }
    #[test]fn malformed_catalog_rejected(){
        for(path,v)in [("/types/1/baseIds",json!(["Game.Derived"])),("/types/0/file",json!("../outside.ts")),("/methods/0/aliases",json!(["m"])),("/methods/0/access",json!("private")),("/methods/0/kind",json!("scriptable")),("/converters/0/id",json!("ev2:number-to-string"))]{
            let mut raw=base();*raw.pointer_mut(path).unwrap()=v;
            assert!(CallableCatalog::parse(&serde_json::to_vec(&raw).unwrap()).is_err(),"{path}");
        }
        assert!(CallableCatalog::parse(&vec![0;MAX_CATALOG_BYTES+1]).is_err());
    }
    #[test]
    #[ignore = "requires exact generated COCOS_EV2_CATALOG"]
    fn generated_fixture_catalog_exact_contract(){
        // CI supplies actual TypeChecker output (separate from hand-authored unit fixture).
        let path=std::env::var_os("COCOS_EV2_CATALOG").expect("missing generated EV2 catalog");
        let c=crate::infrastructure::callable_metadata::load_callable_catalog(std::path::Path::new(&path)).unwrap();
        assert!(c.wire().methods.iter().any(|m|m.access==Access::Private&&m.exposure==Exposure::Explicit));
        assert!(c.wire().converters.iter().any(|m|m.id=="EV2.Format"));
        assert_eq!(c.wire().events[0].parameter_names,["amount","critical"]);
    }
}

//! S4 editor-only owner graph authoring. Runtime hydration and prefab remap
//! are intentionally separate S5/S6 gates.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
use super::{SemanticIndex,SemanticSchema as S,LiteralKey};
use super::managed_document::{ManagedDocument,WireValue as W,WireObject,MapEntry,RecordEntry,ExternalRef,ExternalRefKind,OwnerScope,CheckedDocument};
use crate::domain::Value;

/// Reserved property of an existing Component or ScriptableObject. The
/// tagged String stores exact raw JSON so an unknown future/missing-type
/// graph can still be opened and recovered without rewriting its bytes.
pub const SLOT:&str="__editor_managed_document_v1";
pub const MAX_OWNER_BYTES:usize=256*1024;
const MAX_ID:u64=9_007_199_254_740_990;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphDraft{pub version:u32,pub host:String,pub source:String,pub next_id:u64,pub document:ManagedDocument}
impl GraphDraft{
    pub fn parse(raw:&str,host:&str,source:&str)->Result<Self,String>{
        let g=Self::parse_unbound(raw)?;
        if g.host!=host||g.source!=source{return Err("Managed owner identity/version/counter mismatch; preserve raw data".into())}
        Ok(g)
    }
    pub fn parse_unbound(raw:&str)->Result<Self,String>{
        if raw.len()>MAX_OWNER_BYTES{return Err("Managed owner exceeds 256 KiB".into())}
        let g:Self=serde_json::from_str(raw).map_err(|e|e.to_string())?;
        if g.version!=1||g.document.serialization_version!=1||!g.counter_valid(){return Err("Managed owner identity/version/counter mismatch; preserve raw data".into())}
        Ok(g)
    }
    fn counter_valid(&self)->bool{self.next_id>0&&self.next_id<=MAX_ID&&self.document.managed_objects.keys().all(|id|id.strip_prefix('r').and_then(|n|n.parse::<u64>().ok()).is_some_and(|n|n>0&&n<self.next_id&&format!("r{n}")==*id))}
    /// Explicit script move with the same declared host class, never infer a
    /// class rename from filenames. The old envelope remains in Undo.
    pub fn rebind_source(&mut self,index:&SemanticIndex,new_source:&str,scope:OwnerScope)->Result<(),String>{
        let c=index.class(&self.host).ok_or("Missing declared host class")?;
        if !index.binding_ready()||c.file!=new_source||c.is_abstract||match scope{OwnerScope::Scene=>c.category!=super::ClassCategory::Component,OwnerScope::Asset=>c.category!=super::ClassCategory::Scriptable}{return Err("Fresh host metadata does not match the moved script".into())}
        if !self.counter_valid(){return Err("Invalid owner counter".into())}
        self.source=new_source.into();Ok(())
    }
    pub fn checked(&self,index:&SemanticIndex,scope:OwnerScope)->Result<(String,CheckedDocument),String>{
        if self.version!=1||!self.counter_valid(){return Err("Invalid owner graph schema or monotonic ID counter".into())}
        let class=index.class(&self.host).ok_or("Host class missing from semantic metadata")?;
        if class.file!=self.source{return Err("Host script identity changed".into())}
        let checked=self.document.check(index,&self.host,scope)?;
        let mut exact=self.clone();exact.document=checked.document.clone();
        let raw=serde_json::to_string(&exact).map_err(|e|e.to_string())?;
        if raw.len()>MAX_OWNER_BYTES{return Err("Managed owner exceeds 256 KiB".into())}
        Ok((raw,checked))
    }
    pub fn initialize(index:&SemanticIndex,host:&str,source:&str,scope:OwnerScope,legacy:&BTreeMap<String,Value>)->Result<Self,String>{
        let c=index.class(host).ok_or("Host class missing from semantic metadata")?;
        if !index.binding_ready()||c.file!=source||c.is_abstract||match scope{OwnerScope::Scene=>c.category!=super::ClassCategory::Component,OwnerScope::Asset=>c.category!=super::ClassCategory::Scriptable}{return Err("Host class/source/scope mismatch".into())}
        if c.fields.iter().any(|f|f.name==SLOT){return Err("Script uses reserved editor managed graph slot".into())}
        if !c.fields.iter().any(|f|advanced(&f.schema,index,0)){return Err("No SerializeReference/Record/Map schema in this host; use ordinary Inspector".into())}
        let mut document=ManagedDocument{serialization_version:1,props:BTreeMap::new(),managed_objects:BTreeMap::new()};
        if c.fields.len()>512{return Err("Host field authoring budget exceeded".into())}
        for f in &c.fields{
            let v=match legacy.get(&f.name){
                Some(v)=>from_legacy(v,&f.schema,index,0).map_err(|e|format!("{}: {e}",f.name))?,
                None=>draft_value(&f.schema,index,0),
            };
            document.props.insert(f.name.clone(),v);
            super::managed_document::bounded_json_size(&document,MAX_OWNER_BYTES)?;
        }
        Ok(Self{version:1,host:host.into(),source:source.into(),next_id:1,document})
    }
    pub fn create_object(&mut self,index:&SemanticIndex,rule:&S,class_id:&str)->Result<String,String>{
        let constraint=rule.constraint().ok_or("Expected managed reference")?;
        let c=index.managed_candidates(constraint).into_iter().find(|c|c.class_id==class_id).ok_or("Incompatible or missing concrete class")?;
        if self.document.managed_objects.len()>=512||self.next_id>=MAX_ID||c.fields.len()>512{return Err("Managed object budget exhausted".into())}
        let id=format!("r{}",self.next_id);
        if self.document.managed_objects.contains_key(&id){return Err("Managed ID already used".into())}
        let mut budget=1024;let fields=c.fields.iter().map(|f|(f.name.clone(),draft_value_inner(&f.schema,index,0,&mut budget))).collect();
        let object=WireObject{type_id:class_id.into(),schema_version:1,fields};
        let projected=serde_json::to_vec(self).map_err(|e|e.to_string())?.len()+serde_json::to_vec(&object).map_err(|e|e.to_string())?.len()+64;
        if projected>MAX_OWNER_BYTES{return Err("Managed draft exceeds byte budget".into())}
        self.document.managed_objects.insert(id.clone(),object);
        self.next_id+=1;Ok(id)
    }
    pub fn unreachable(&self)->Vec<String>{
        let mut pending=Vec::new();for v in self.document.props.values(){refs(v,&mut pending);}
        let mut reached=BTreeSet::new();
        while let Some(id)=pending.pop(){if reached.insert(id.clone()){if let Some(o)=self.document.managed_objects.get(&id){for v in o.fields.values(){refs(v,&mut pending);}}}}
        self.document.managed_objects.keys().filter(|id|!reached.contains(*id)).cloned().collect()
    }
    pub fn ref_counts(&self)->BTreeMap<String,usize>{
        let mut all=Vec::new();for v in self.document.props.values(){refs(v,&mut all);}
        for o in self.document.managed_objects.values(){for v in o.fields.values(){refs(v,&mut all);}}
        let mut out=BTreeMap::new();for id in all{*out.entry(id).or_default()+=1;}out
    }
    pub fn prune_unreachable(&mut self){for id in self.unreachable(){self.document.managed_objects.remove(&id);}}
}
pub fn nullable(rule:&S)->bool{match rule{S::Boolean{nullable}|S::Number{nullable}|S::String{nullable}|S::Array{nullable,..}|S::ManagedReference{nullable,..}|S::ExternalReference{nullable,..}|S::Object{nullable,..}|S::Record{nullable,..}|S::Map{nullable,..}|S::Event{nullable,..}=>*nullable,S::LiteralKeys{..}=>false}}
pub fn advanced(rule:&S,index:&SemanticIndex,depth:usize)->bool{
    if depth>32{return false}
    match rule{S::ManagedReference{..}|S::Record{..}|S::Map{..}|S::Event{..}=>true,S::Array{element,..}=>advanced(element,index,depth+1),S::Object{class_id,..}=>index.class(class_id).is_some_and(|c|c.fields.iter().any(|f|advanced(&f.schema,index,depth+1))),_=>false}
}
pub fn number(n:f64)->W{if n.fract()==0.{W::Int(n)}else{W::Float(n)}}
pub fn literal(k:&LiteralKey)->W{match k{LiteralKey::String(s)=>W::String(s.clone()),LiteralKey::Number(n)=>number(*n)}}
pub fn literal_record(k:&LiteralKey)->String{match k{LiteralKey::String(s)=>s.clone(),LiteralKey::Number(n)=>super::managed_document::canonical_numeric_key(*n).unwrap_or_else(||format!("{n}"))}}
/// Deliberately incomplete nonnullable refs are Null placeholders in detached
/// drafts; checked() rejects them until a person picks/creates a typed target.
pub fn draft_value(rule:&S,index:&SemanticIndex,depth:usize)->W{draft_value_inner(rule,index,depth,&mut 1024)}
fn draft_value_inner(rule:&S,index:&SemanticIndex,depth:usize,budget:&mut usize)->W{
    if *budget==0||depth>32||nullable(rule){return W::Null}
    *budget-=1;
    match rule{
        S::Boolean{..}=>W::Bool(false),S::Number{..}=>W::Int(0.),S::String{..}=>W::String(String::new()),
        S::Event{declaration,..}=>W::Event(crate::domain::signals::serializable_event::Document{declaration:declaration.clone(),bindings:vec![]}),
        S::Array{..}=>W::Array(vec![]),S::Map{..}=>W::Map(vec![]),
        S::Record{key,value,partial,..}=>W::Record(if let S::LiteralKeys{values}=key.as_ref(){if !partial&&values.len()<=*budget{values.iter().map(|k|RecordEntry{key:literal_record(k),value:draft_value_inner(value,index,depth+1,budget)}).collect()}else{vec![]}}else{vec![]}),
        S::Object{class_id,..}=>index.class(class_id).filter(|c|c.fields.len()<=*budget).map(|c|W::Object(WireObject{type_id:class_id.clone(),schema_version:1,fields:c.fields.iter().map(|f|(f.name.clone(),draft_value_inner(&f.schema,index,depth+1,budget))).collect()})).unwrap_or(W::Null),
        S::LiteralKeys{values}=>values.first().map(literal).unwrap_or(W::Null),
        _=>W::Null
    }
}
pub fn from_legacy(v:&Value,rule:&S,index:&SemanticIndex,depth:usize)->Result<W,String>{
    if depth>32{return Err("Legacy nested data depth exceeded".into())}
    if matches!(v,Value::Null|Value::Asset(None)|Value::Node(None)){return Ok(W::Null)}
    match (v,rule){
        (Value::Bool(b),S::Boolean{..})=>Ok(W::Bool(*b)),(Value::Int(n),S::Number{..}) if n.unsigned_abs()<=MAX_ID=>Ok(W::Int(*n as f64)),
        (Value::Float(n),S::Number{..}) if n.is_finite()=>Ok(number(*n)),(Value::Enum(n),S::Number{..}) if n.unsigned_abs()<=MAX_ID=>Ok(W::Int(*n as f64)),
        (Value::String(s),S::String{..})=>Ok(W::String(s.clone())),
        (Value::Array(a),S::Array{element,..})=>Ok(W::Array(a.iter().map(|v|from_legacy(v,element,index,depth+1)).collect::<Result<_,_>>()?)),
        (Value::Object{type_id,fields},S::Object{class_id,..}) if type_id==class_id=>{
            let c=index.class(class_id).ok_or("Inline class missing")?;
            if fields.keys().any(|k|!c.fields.iter().any(|f|f.name==*k)){return Err("Unknown legacy inline field; import an explicit recovery draft".into())}
            let mut out=BTreeMap::new();for f in &c.fields{out.insert(f.name.clone(),match fields.get(&f.name){Some(v)=>from_legacy(v,&f.schema,index,depth+1)?,None=>draft_value(&f.schema,index,depth+1)});}
            Ok(W::Object(WireObject{type_id:class_id.clone(),schema_version:1,fields:out}))
        },
        (Value::Asset(Some(id)),S::ExternalReference{reference_kind:super::ExternalKind::Asset|super::ExternalKind::Scriptable,..})=>{
            let S::ExternalReference{reference_kind,..}=rule else{unreachable!()};Ok(W::ExternalRef(ExternalRef{kind:(*reference_kind).into(),id:id.clone()}))
        },
        (Value::Node(Some(id)),S::ExternalReference{reference_kind:super::ExternalKind::Node,..})=>Ok(W::ExternalRef(ExternalRef{kind:ExternalRefKind::Node,id:format!("node:{}",id.0)})),
        // Untyped legacy collections cannot supply managed identity or map
        // key types. Empty placeholders are safe; nonempty data is never
        // silently erased.
        (Value::Array(a),S::Record{..}|S::Map{..}) if a.is_empty()=>Ok(draft_value(rule,index,depth+1)),
        (Value::Object{type_id,fields},S::ManagedReference{..}) if type_id.is_empty()&&fields.is_empty()=>Ok(W::Null),
        _=>Err("Cannot losslessly convert existing value; preserve legacy props and import an explicit recovery draft".into())
    }
}
fn refs(v:&W,out:&mut Vec<String>){match v{W::ManagedRef(id)=>out.push(id.clone()),W::Array(a)=>for v in a{refs(v,out)},W::Object(o)=>for v in o.fields.values(){refs(v,out)},W::Record(a)=>for r in a{refs(&r.value,out)},W::Map(a)=>for MapEntry{key,value} in a{refs(key,out);refs(value,out)},_=>{}}}
pub fn compatible(index:&SemanticIndex,actual:&str,rule:&S)->bool{rule.constraint().is_some_and(|c|index.managed_candidates(c).iter().any(|x|x.class_id==actual))}
pub fn class_assignable(index:&SemanticIndex,actual:&str,required:&str)->bool{actual==required||index.class(actual).is_some_and(|c|c.base_class_ids.iter().any(|b|b==required))}
pub fn has_slot(props:&BTreeMap<String,Value>)->bool{props.contains_key(SLOT)}
pub fn node_has_slot(n:&crate::domain::Node)->bool{n.components.iter().any(|c|has_slot(&c.props))}
pub fn reject_scene(scene:&crate::domain::Scene)->Result<(),String>{crate::domain::signals::retired_admission::reject_scene(scene)?;if scene.nodes().any(node_has_slot){Err("Managed graph requires S6 Native export and initialized hydration runtime; legacy Play/Build cannot silently discard it".into())}else{Ok(())}}
/// Runtime packaging of saved authoring documents is not allowed yet even
/// if they are extra raw bundle resources. Inspect exact JSON keys only.
pub fn reject_payload(bytes:&[u8])->Result<(),String>{
    crate::domain::signals::retired_admission::reject_payload(bytes)?;
    let value:serde_json::Value=match serde_json::from_slice(bytes){Ok(v)=>v,Err(e) if bytes.windows(SLOT.len()).any(|b|b==SLOT.as_bytes())=>return Err(format!("Invalid managed authored document: {e}")),Err(_)=>return Ok(())};
    let mut stack=vec![&value];while let Some(v)=stack.pop(){match v{serde_json::Value::Object(o)=>{if o.contains_key(SLOT)||o.contains_key("managed_component_overrides"){return Err("Managed Inspector/Variant data requires S6 Native export; raw resource packing cannot hydrate it".into())}stack.extend(o.values());},serde_json::Value::Array(a)=>stack.extend(a),_=>{}}}Ok(())
}

/// Saved dependency discovery does not infer runtime availability or class
/// validity. Malformed storage fails closed rather than yielding zero roots.
pub fn external_assets(props:&BTreeMap<String,Value>)->Result<Vec<String>,String>{
    let Some(v)=props.get(SLOT)else{return Ok(vec![])};
    let raw=v.as_str().ok_or("Invalid managed owner storage")?;
    if raw.len()>MAX_OWNER_BYTES{return Err("Managed owner byte budget".into())}
    let g=GraphDraft::parse_unbound(raw)?;
    let mut refs=vec![];
    fn collect(v:&W,out:&mut Vec<String>){match v{
        W::ExternalRef(r) if matches!(r.kind,ExternalRefKind::Asset|ExternalRefKind::Scriptable)=>out.push(r.id.clone()),
        W::Event(d)=>for row in &d.bindings{if row.target.kind==crate::domain::signals::serializable_event::TargetKind::Scriptable&&row.target.id!="self"{out.push(row.target.id.clone())}},
        W::Array(a)=>for v in a{collect(v,out)},W::Object(o)=>for v in o.fields.values(){collect(v,out)},W::Record(a)=>for r in a{collect(&r.value,out)},W::Map(a)=>for e in a{collect(&e.key,out);collect(&e.value,out);},_=>{}
    }}
    for v in g.document.props.values(){collect(v,&mut refs);}
    for o in g.document.managed_objects.values(){for v in o.fields.values(){collect(v,&mut refs);}}
    Ok(refs)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn s4_golden_reopen_shared_identity_counter_and_explicit_cleanup(){
        let i=SemanticIndex::try_from(serde_json::from_slice::<crate::domain::semantic::SemanticDocument>(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap()).unwrap();
        let doc=ManagedDocument::parse(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-graph.json")).unwrap();
        let mut d=GraphDraft{version:1,host:"Host".into(),source:"assets/host.ts".into(),next_id:3,document:doc};
        let (raw,checked)=d.checked(&i,OwnerScope::Scene).unwrap();assert_eq!(checked.report.managed_objects,2);
        assert_eq!(GraphDraft::parse(&raw,"Host","assets/host.ts").unwrap(),d);
        let rule=i.class("Host").unwrap().fields[0].schema.clone();
        let new=d.create_object(&i,&rule,"Attack").unwrap();assert_eq!(new,"r3");
        assert!(d.checked(&i,OwnerScope::Scene).is_err());assert_eq!(d.unreachable(),vec!["r3"]);d.prune_unreachable();
        assert_eq!(d.create_object(&i,&rule,"Attack").unwrap(),"r4");d.prune_unreachable();
        assert!(d.checked(&i,OwnerScope::Scene).is_ok());assert!(d.ref_counts()["r1"]>=2);
        let mut props=BTreeMap::new();props.insert(SLOT.into(),Value::String(raw));assert_eq!(external_assets(&props).unwrap(),vec!["atlas#frame"]);
        assert!(GraphDraft::parse(props[SLOT].as_str().unwrap(),"Other","assets/host.ts").is_err());
        let malformed="not a graph".to_string();props.insert(SLOT.into(),Value::String(malformed.clone()));assert!(external_assets(&props).is_err());assert_eq!(props[SLOT],Value::String(malformed));
    }
}

/// S5 explicit schema migration. Never infer field renames or discard
/// obsolete data: each rename/removal is a separate reviewed draft action.
pub fn migration_fields(d:&GraphDraft,index:&SemanticIndex)->Vec<(Option<String>,String)>{
    let mut rows=vec![];
    let mut collect=|id:Option<String>,class:&str,fields:&BTreeMap<String,W>|{
        if let Some(c)=index.class(class){for key in fields.keys(){if !c.fields.iter().any(|f|f.name==*key){rows.push((id.clone(),key.clone()));}}}
    };
    collect(None,&d.host,&d.document.props);
    for (id,o) in &d.document.managed_objects{collect(Some(id.clone()),&o.type_id,&o.fields);}rows
}
pub fn migrate_field(d:&mut GraphDraft,index:&SemanticIndex,owner:Option<&str>,old:&str,new:Option<&str>)->Result<(),String>{
    let mut draft=d.clone();
    let (class,fields)=match owner{None=>(draft.host.clone(),&mut draft.document.props),Some(id)=>{let o=draft.document.managed_objects.get_mut(id).ok_or("Missing owner ID")?;(o.type_id.clone(),&mut o.fields)}};
    let schema=index.class(&class).ok_or("Missing class; restore metadata first")?;
    if schema.fields.iter().any(|f|f.name==old){return Err("Only obsolete fields can be explicitly migrated".into())}
    let value=fields.remove(old).ok_or("Obsolete field missing")?;
    if let Some(new)=new{
        if !schema.fields.iter().any(|f|f.name==new)||fields.contains_key(new){return Err("Target field must be an unoccupied current schema field".into())}
        fields.insert(new.into(),value);
    }
    *d=draft;Ok(())
}
pub fn add_missing_fields(d:&mut GraphDraft,index:&SemanticIndex)->Result<usize,String>{
    let mut draft=d.clone();let mut count=0;
    let mut add=|class:&str,fields:&mut BTreeMap<String,W>|->Result<(),String>{
        let c=index.class(class).ok_or("Missing class; no automatic type migration")?;
        for f in &c.fields{if !fields.contains_key(&f.name){fields.insert(f.name.clone(),draft_value(&f.schema,index,0));count+=1;}}
        Ok(())
    };
    add(&draft.host,&mut draft.document.props)?;
    for o in draft.document.managed_objects.values_mut(){add(&o.type_id,&mut o.fields)?;}
    if serde_json::to_vec(&draft).map_err(|e|e.to_string())?.len()>MAX_OWNER_BYTES{return Err("Migrated draft exceeds owner byte budget".into())}
    *d=draft;Ok(count)
}

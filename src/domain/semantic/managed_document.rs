//! S2/S3 Rust owner-local managed graph wire model. Compatible with the explicit
//! TypeScript ManagedGraphCodec v1. No constructor, runtime loading or filesystem I/O.
use super::{ClassCategory, ExternalKind, LiteralKey, ReferenceConstraint, SemanticField, SemanticIndex, SemanticSchema};
use crate::domain::signals::serializable_event as ev;
use serde::{Deserialize, Serialize, de::{MapAccess, Visitor}};
use std::{collections::{BTreeMap, BTreeSet}, fmt, marker::PhantomData};

pub(crate) const MAX_OBJECTS: usize = 10_000;
pub(crate) const MAX_VALUES: usize = 100_000;
pub(crate) const MAX_DEPTH: usize = 32;
pub(crate) const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_STRING_BYTES:usize=1024*1024;
pub const MAX_KEY_UNITS:usize=1024;

pub(crate) fn unique_map<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<BTreeMap<String, T>, D::Error> {
    struct Unique<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String,T>;
        fn expecting(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{write!(f,"unique JSON object keys")}
        fn visit_map<A:MapAccess<'de>>(self,mut map:A)->Result<Self::Value,A::Error>{
            let mut result=BTreeMap::new();
            while let Some((key,value))=map.next_entry::<String,T>()? {
                if result.insert(key,value).is_some(){return Err(serde::de::Error::custom("duplicate JSON key"));}
                if result.len()>MAX_VALUES{return Err(serde::de::Error::custom("JSON table exceeds quota"));}
            }
            Ok(result)
        }
    }
    d.deserialize_map(Unique(PhantomData))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all="snake_case", deny_unknown_fields)]
pub enum WireValue {
    Null, Bool(bool), Int(f64), Float(f64), String(String),
    Array(Vec<WireValue>), ManagedRef(String), Record(Vec<RecordEntry>),
    Map(Vec<MapEntry>), ExternalRef(ExternalRef), Object(WireObject), Event(ev::Document),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordEntry { pub key:String, pub value:WireValue }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapEntry { pub key:WireValue, pub value:WireValue }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalRef { pub kind:ExternalRefKind, pub id:String }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all="lowercase")]
pub enum ExternalRefKind { Asset, Scriptable, Node, Component }
impl From<ExternalKind> for ExternalRefKind {
    fn from(x:ExternalKind)->Self{match x{ExternalKind::Asset=>Self::Asset,ExternalKind::Scriptable=>Self::Scriptable,ExternalKind::Node=>Self::Node,ExternalKind::Component=>Self::Component}}
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireObject {
    pub type_id:String, pub schema_version:u32,
    #[serde(deserialize_with="unique_map")] pub fields:BTreeMap<String,WireValue>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManagedDocument {
    pub serialization_version:u32,
    #[serde(deserialize_with="unique_map")] pub props:BTreeMap<String,WireValue>,
    #[serde(deserialize_with="unique_map")] pub managed_objects:BTreeMap<String,WireObject>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum OwnerScope { Scene, Asset }
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct ExternalRequirement { pub kind:ExternalRefKind,pub id:String,pub class_id:String }
/// External references are collected, NOT resolved. Native proof needs a real
/// loaded scene/asset resolver. Structural success is not native export approval.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ValidationReport {
    pub managed_objects:usize,pub inline_objects:usize,pub values:usize,
    pub serialized_bytes:usize,
    pub external_requirements:BTreeSet<ExternalRequirement>,
}
#[derive(Clone,Debug,PartialEq)]
pub struct CheckedDocument {
    pub document:ManagedDocument,
    pub report:ValidationReport,
}

fn invalid(path:&str,reason:&str)->String {format!("{path}: {reason}")}
pub(crate) fn safe_key(x:&str)->bool{!x.is_empty()&&x.encode_utf16().count()<=MAX_KEY_UNITS&&!matches!(x,"__proto__"|"constructor"|"prototype")}
pub(crate) fn safe_field(x:&str)->bool{safe_key(x)&&!x.chars().any(char::is_control)&&!matches!(x,"__editor_managed_document_v1"|"_managedGraphDocument"|"_managedGraphReferences")}
fn id_valid(x:&str)->bool{
    x.strip_prefix('r').is_some_and(|n| !n.is_empty()&&!n.starts_with('0')&&n.bytes().all(|b|b.is_ascii_digit())&&n.parse::<u64>().is_ok_and(|v|v>0&&v<MAX_SAFE_INTEGER as u64))
}
pub(crate) fn external_valid(x:&str)->bool {
    let js_space=|c:char|matches!(c,'\u{0009}'..='\u{000d}'|'\u{0020}'|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}');
    !x.is_empty()&&x.encode_utf16().count()<=1024&&x.trim_matches(js_space)==x&&!x.chars().any(|c|c<'\u{20}'||c=='\u{7f}')
}
pub(crate) fn canonical_component_id(x:&str)->bool{
    x.strip_prefix("component:").and_then(|s|s.parse::<u64>().ok()).is_some_and(|n|n>0&&format!("component:{n}")==x)
}
fn finite_number(x:f64)->bool {x.is_finite()&&(x.fract()!=0.||x.abs()<=MAX_SAFE_INTEGER)}
pub(crate) fn canonical_numeric_key(n:f64)->Option<String> {
    if !finite_number(n){return None}
    // ECMAScript uses decimal for 1e-6 <= |x| < 1e21 and scientific
    // below that. Integers outside the safe range are inadmissible here.
    if n==0.{return Some("0".into())}
    // Rust default shortest Display resolves decimal ties upward; JS chooses
    // even, e.g. 1720873269390745.25 -> "1720873269390745.2".
    // Search the shortest precision using correctly rounded formatter.
    for p in 0..=24 {
        let candidate=if n.abs()<1e-6{format!("{n:.p$e}")}else{format!("{n:.p$}")};
        if candidate.parse::<f64>().ok()==Some(n){return Some(candidate);}
    }
    None
}
fn numeric_key(s:&str)->bool{s.parse::<f64>().ok().and_then(canonical_numeric_key).as_deref()==Some(s)}
pub(crate) fn scalar_number(value:&WireValue)->Option<f64>{match value{
    WireValue::Int(x) if finite_number(*x)&&x.fract()==0.=>Some(*x),
    WireValue::Float(x) if finite_number(*x)&&x.fract()!=0.=>Some(*x), _=>None,
}}
fn compare_js(a:&str,b:&str)->std::cmp::Ordering{a.encode_utf16().cmp(b.encode_utf16())}
fn compatible(index:&SemanticIndex,actual:&str,constraint:ReferenceConstraint<'_>)->bool{
    index.class(actual).is_some_and(|c|c.managed_eligible&&match constraint{
        ReferenceConstraint::Class(id)=>actual==id||c.base_class_ids.iter().any(|b|b==id),
        ReferenceConstraint::Interface(id)=>c.interfaces.iter().any(|i|i==id),
    })
}
fn host_fields<'a>(index:&'a SemanticIndex,host:&str,scope:OwnerScope)->Result<&'a [SemanticField],String>{
    if !index.binding_ready(){return Err("Binding-ready semantic index required".into())}
    let c=index.class(host).ok_or("Unknown host class")?;
    if c.is_abstract||match scope{OwnerScope::Scene=>c.category!=ClassCategory::Component,OwnerScope::Asset=>c.category!=ClassCategory::Scriptable}{
        return Err("Host class does not match Component/ScriptableObject scope".into())
    }
    Ok(&c.fields)
}

// Validate asset-scope schema transitively even if the current value is null,
// partial, or empty, including all possible managed subtypes.
fn scope_schema(index:&SemanticIndex,fields:&[SemanticField],scope:OwnerScope)->Result<(),String>{
    if scope==OwnerScope::Scene{return Ok(())}
    let mut pending:Vec<&SemanticSchema>=fields.iter().map(|f|&f.schema).collect();
    let mut seen_classes=BTreeSet::new();let mut seen_constraints=BTreeSet::new();let mut visits=0;
    while let Some(rule)=pending.pop(){
        visits+=1;if visits>MAX_VALUES{return Err("Reachable schema exceeds quota".into())}
        match rule{
            SemanticSchema::ExternalReference{reference_kind:ExternalKind::Node|ExternalKind::Component,..}=>return Err("Asset scope cannot reference scene objects".into()),
            SemanticSchema::Array{element,..}=>pending.push(element),
            SemanticSchema::Record{value,..}=>pending.push(value),
            SemanticSchema::Map{key,value,..}=>{pending.push(key);pending.push(value);}
            SemanticSchema::Object{class_id,..}=>{
                if seen_classes.insert(class_id.as_str()){let c=index.class(class_id).ok_or("Unknown inline class")?;pending.extend(c.fields.iter().map(|f|&f.schema));}
            }
            SemanticSchema::ManagedReference{..}=>{
                let c=rule.constraint().ok_or("Invalid reference constraint")?;
                let key=match c{ReferenceConstraint::Class(id)=>(0,id),ReferenceConstraint::Interface(id)=>(1,id)};
                if seen_constraints.insert(key){
                    for candidate in index.managed_candidates(c){
                        if seen_classes.insert(candidate.class_id.as_str()){pending.extend(candidate.fields.iter().map(|f|&f.schema));}
                    }
                }
            }
            _=>{}
        }
    }
    Ok(())
}

/// Stable, exact map key identity, never row index or display/field equality.
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum MapKey { Boolean(bool), NumberBits(u64), String(String), Managed(String), External(ExternalRefKind,String) }
impl MapKey {
    pub fn from_wire(value:&WireValue)->Result<Self,String>{
        match value{
            WireValue::Bool(x)=>Ok(Self::Boolean(*x)),
            WireValue::String(x)=>Ok(Self::String(x.clone())),
            WireValue::ManagedRef(x)=>Ok(Self::Managed(x.clone())),
            WireValue::ExternalRef(x)=>Ok(Self::External(x.kind,x.id.clone())),
            x=>scalar_number(x).map(|n|Self::NumberBits(if n==0.{0}else{n.to_bits()})).ok_or("Invalid map key".into()),
        }
    }
}
struct Validator<'a>{
    doc:&'a ManagedDocument,index:&'a SemanticIndex,report:ValidationReport,host:&'a str,scope:OwnerScope,event_count:usize,
    edges:BTreeMap<String,BTreeSet<String>>,
}
impl Validator<'_>{
    fn fields(&mut self,raw:&BTreeMap<String,WireValue>,fields:&[SemanticField],owner:&str,path:&str,depth:usize)->Result<(),String>{
        if raw.len()!=fields.len(){return Err(invalid(path,"Unknown or missing field"))}
        for f in fields{
            if !safe_field(&f.name){return Err(invalid(path,"Unsafe field"))}
            let value=raw.get(&f.name).ok_or_else(||invalid(path,"Unknown or missing field"))?;
            self.value(value,&f.schema,owner,&format!("{path}.{}",f.name),depth)?;
        }
        Ok(())
    }
    fn value(&mut self,value:&WireValue,rule:&SemanticSchema,owner:&str,path:&str,depth:usize)->Result<(),String>{
        self.report.values+=1;
        if depth>MAX_DEPTH||self.report.values>MAX_VALUES{return Err(invalid(path,"Value quota exceeded"))}
        if matches!(value,WireValue::Null){
            return if rule.nullable(){Ok(())}else{Err(invalid(path,"Null not allowed"))}
        }
        use WireValue as W;use SemanticSchema as S;
        match (value,rule){
            (W::Bool(_),S::Boolean{..})=>Ok(()),
            (W::String(s),S::String{..}) if s.len()<=MAX_STRING_BYTES=>Ok(()),
            (v,S::Number{..}) if scalar_number(v).is_some()=>Ok(()),
            (W::Event(document),S::Event{declaration,..})=>{
                self.event_count+=1;if self.event_count>4096{return Err(invalid(path,"EV3 event quota exceeded"))}
                if &document.declaration!=declaration{return Err(invalid(path,"EV3 event declaration changed"))}
                let checked=self.index.event_catalog().ok_or_else(||invalid(path,"EV3 fresh callable catalog required"))?.validate_document(document)?;
                for row in &checked.bindings{
                    let class=&row.method.declaring_type_id;
                    let target=&row.target;
                    let kind=match target.kind{
                        ev::TargetKind::Static=>continue,
                        ev::TargetKind::Component if self.scope==OwnerScope::Asset=>return Err(invalid(path,"ScriptableObject event cannot target scene Component")),
                        ev::TargetKind::Component=>ExternalRefKind::Component,
                        ev::TargetKind::Scriptable=>ExternalRefKind::Scriptable,
                    };
                    if target.id=="self"{
                        if (kind==ExternalRefKind::Scriptable)!=(self.scope==OwnerScope::Asset)||!super::managed_authoring::class_assignable(self.index,self.host,class){return Err(invalid(path,"EV3 incompatible self target"))}
                    }else{
                        if kind==ExternalRefKind::Component&&!canonical_component_id(&target.id){return Err(invalid(path,"EV3 invalid exact component target identity"))}
                        if !external_valid(&target.id){return Err(invalid(path,"EV3 invalid target identity"))}
                        self.report.external_requirements.insert(ExternalRequirement{kind,id:target.id.clone(),class_id:class.clone()});
                    }
                }
                Ok(())
            }
            (W::Array(values),S::Array{element,..})=>{
                for (i,v) in values.iter().enumerate(){self.value(v,element,owner,&format!("{path}[{i}]"),depth+1)?;}Ok(())
            }
            (W::ManagedRef(id),S::ManagedReference{..})=>{
                let object=self.doc.managed_objects.get(id).ok_or_else(||invalid(path,"Dangling managed reference"))?;
                if !compatible(self.index,&object.type_id,rule.constraint().ok_or("Invalid reference constraint")?){return Err(invalid(path,"Incompatible managed class"))}
                self.edges.entry(owner.into()).or_default().insert(id.clone());Ok(())
            }
            (W::Object(object),S::Object{class_id,..})=>{
                if object.type_id!=*class_id||object.schema_version!=1{return Err(invalid(path,"Invalid inline class or schema version"))}
                self.report.inline_objects+=1;
                if self.report.inline_objects+self.report.managed_objects>MAX_OBJECTS{return Err(invalid(path,"Object quota exceeded"))}
                let class=self.index.class(class_id).filter(|c|c.managed_eligible).ok_or_else(||invalid(path,"Unknown inline class"))?;
                self.fields(&object.fields,&class.fields,owner,path,depth+1)
            }
            (W::ExternalRef(reference),S::ExternalReference{reference_kind,class_id,..})=>{
                if reference.kind!=ExternalRefKind::from(*reference_kind)||!external_valid(&reference.id){return Err(invalid(path,"Invalid external reference kind or ID"))}
                self.report.external_requirements.insert(ExternalRequirement{kind:reference.kind,id:reference.id.clone(),class_id:class_id.clone()});Ok(())
            }
            (W::Record(entries),S::Record{key,value,partial,..})=>{
                let mut seen=BTreeSet::new();
                for (i,e) in entries.iter().enumerate(){
                    let at=format!("{path}[{i}]");
                    if !safe_key(&e.key)||!seen.insert(e.key.as_str()){return Err(invalid(&at,"Unsafe or duplicate record key"))}
                    match key.as_ref(){
                        S::String{..}=>{},
                        S::Number{..} if numeric_key(&e.key)=>{},
                        S::LiteralKeys{values} if values.iter().any(|k|matches!(k,LiteralKey::String(s) if s==&e.key))=>{},
                        _=>return Err(invalid(&at,"Invalid record key")),
                    }
                    self.value(&e.value,value,owner,&format!("{at}.value"),depth+1)?;
                }
                if !partial&&let S::LiteralKeys{values}=key.as_ref()&&values.iter().any(|k|matches!(k,LiteralKey::String(s) if !seen.contains(s.as_str()))){return Err(invalid(path,"Missing required record key"))}
                Ok(())
            }
            (W::Map(entries),S::Map{key,value,..})=>{
                let mut seen=BTreeSet::new();
                for (i,e) in entries.iter().enumerate(){
                    let at=format!("{path}[{i}]");
                    if let S::LiteralKeys{values}=key.as_ref(){
                        let matched=values.iter().any(|k|match (k,&e.key){
                            (LiteralKey::String(s),W::String(x))=>s==x,
                            (LiteralKey::Number(n),v)=>scalar_number(v)==Some(*n),_=>false});
                        if !matched{return Err(invalid(&at,"Unknown literal map key"))}
                        self.value(&e.key,&if matches!(&e.key,W::String(_)){S::String{nullable:false}}else{S::Number{nullable:false}},owner,&format!("{at}.key"),depth+1)?;
                    }else{self.value(&e.key,key,owner,&format!("{at}.key"),depth+1)?;}
                    if !seen.insert(MapKey::from_wire(&e.key)?){return Err(invalid(&at,"Duplicate map key"))}
                    self.value(&e.value,value,owner,&format!("{at}.value"),depth+1)?;
                }
                Ok(())
            }
            _=>Err(invalid(path,"Wire tag does not match schema")),
        }
    }
}
fn canonical_value(value:&mut WireValue){
    match value{
        WireValue::Array(v)=>{for x in v{canonical_value(x);}},
        WireValue::Record(v)=>{v.sort_by(|a,b|compare_js(&a.key,&b.key));for e in v{canonical_value(&mut e.value);}},
        WireValue::Map(v)=>{for e in v{canonical_value(&mut e.key);canonical_value(&mut e.value);}},
        WireValue::Object(o)=>{for x in o.fields.values_mut(){canonical_value(x);}},
        WireValue::Event(d)=>{if let Ok(checked)=d.checked(){*d=checked;}},
        _=>{}
    }
}
pub fn bounded_json_size<T:Serialize>(value:&T,limit:usize)->Result<usize,String>{
    struct Count{total:usize,limit:usize}
    impl std::io::Write for Count{
        fn write(&mut self,buf:&[u8])->std::io::Result<usize>{
            let n=self.total.checked_add(buf.len()).filter(|v|*v<=self.limit)
                .ok_or_else(||std::io::Error::other("Managed JSON byte budget exceeded"))?;
            self.total=n;Ok(buf.len())
        }
        fn flush(&mut self)->std::io::Result<()>{Ok(())}
    }
    let mut writer=Count{total:0,limit};serde_json::to_writer(&mut writer,value).map_err(|e|e.to_string())?;Ok(writer.total)
}

impl ManagedDocument {
    pub fn parse(bytes:&[u8])->Result<Self,String>{
        if bytes.len()>MAX_DOCUMENT_BYTES{return Err("Managed document exceeds 8 MiB".into())}
        serde_json::from_slice(bytes).map_err(|e|e.to_string())
    }
    /// Structural validation against fresh caller-supplied metadata; unknown
    /// class/version/fields reject without repairing source or dropping payload.
    pub fn check(&self,index:&SemanticIndex,host:&str,scope:OwnerScope)->Result<CheckedDocument,String>{
        if self.serialization_version!=1||self.managed_objects.len()>MAX_OBJECTS{return Err("Unsupported version or object quota exceeded".into())}
        let fields=host_fields(index,host,scope)?;scope_schema(index,fields,scope)?;
        for (id,o) in &self.managed_objects{
            if !id_valid(id)||o.schema_version!=1||!index.class(&o.type_id).is_some_and(|c|c.managed_eligible){return Err(invalid(id,"Invalid identity, class or schema version"))}
        }
        let mut validator=Validator{doc:self,index,host,scope,event_count:0,report:ValidationReport{managed_objects:self.managed_objects.len(),inline_objects:0,values:0,serialized_bytes:0,external_requirements:BTreeSet::new()},edges:BTreeMap::new()};
        validator.fields(&self.props,fields,"host","host",0)?;
        for (id,o) in &self.managed_objects{
            let class=index.class(&o.type_id).expect("checked");
            validator.fields(&o.fields,&class.fields,id,id,0)?;
        }
        let mut reachable=BTreeSet::new();
        let mut pending:Vec<_>=validator.edges.get("host").into_iter().flatten().map(String::as_str).collect();
        while let Some(id)=pending.pop(){
            if reachable.insert(id){if let Some(edges)=validator.edges.get(id){pending.extend(edges.iter().map(String::as_str));}}
        }
        if reachable.len()!=self.managed_objects.len(){return Err("Unreachable managed object; explicit cleanup required".into())}
        // Do not allocate an unbounded serialization to measure bytes. Shape,
        // depth and values have already been validated by the typed walker.
        validator.report.serialized_bytes=bounded_json_size(self,MAX_DOCUMENT_BYTES)?;
        let mut document=self.clone();
        for v in document.props.values_mut(){canonical_value(v);}
        for o in document.managed_objects.values_mut(){for v in o.fields.values_mut(){canonical_value(v);}}
        Ok(CheckedDocument{document,report:validator.report})
    }
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Owner { Host, Managed(String) }
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum PathStep { ArrayIndex(usize), InlineField(String), RecordValue(String), MapValue(MapKey) }
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ValuePath { pub owner:Owner,pub field:String,pub steps:Vec<PathStep> }
#[derive(Clone,Debug,PartialEq)]
pub enum Edit {
    Replace{path:ValuePath,before:WireValue,after:WireValue},
    RenameRecordKey{path:ValuePath,old:String,new:String},
    AddObject{id:String,object:WireObject},
    RemoveObject{id:String,before:WireObject},
}
pub(crate) fn locate<'a>(doc:&'a mut ManagedDocument,path:&ValuePath)->Result<&'a mut WireValue,String>{
    if path.steps.len()>MAX_DEPTH{return Err("Edit path too deep".into())}
    let fields=match &path.owner{Owner::Host=>&mut doc.props,Owner::Managed(id)=>&mut doc.managed_objects.get_mut(id).ok_or("Missing managed owner")?.fields};
    let mut v=fields.get_mut(&path.field).ok_or("Missing field")?;
    for step in &path.steps{
        v=match (v,step){
            (WireValue::Array(a),PathStep::ArrayIndex(i))=>a.get_mut(*i),
            (WireValue::Object(o),PathStep::InlineField(f))=>o.fields.get_mut(f),
            (WireValue::Record(r),PathStep::RecordValue(k))=>r.iter_mut().find(|e|e.key==*k).map(|e|&mut e.value),
            (WireValue::Map(m),PathStep::MapValue(k))=>m.iter_mut().find(|e|MapKey::from_wire(&e.key).as_ref().ok()==Some(k)).map(|e|&mut e.value),
            _=>None,
        }.ok_or("Typed edit path no longer exists")?;
    }
    Ok(v)
}
impl ManagedDocument {
    /// Detached batch: old values/identity are reviewed, final graph is
    /// revalidated atomically; failure leaves original graph unchanged.
    /// Caller stores before/after in a future document history command.
    pub fn edit(&self,index:&SemanticIndex,host:&str,scope:OwnerScope,edits:&[Edit])->Result<CheckedDocument,String>{
        if edits.len()>1024{return Err("Edit budget exceeded".into())}
        let mut next=self.check(index,host,scope)?.document;
        let mut used:BTreeSet<_>=next.managed_objects.keys().cloned().collect();
        for edit in edits{
            match edit{
                Edit::Replace{path,before,after}=>{
                    let slot=locate(&mut next,path)?;
                    let mut expected=before.clone();canonical_value(&mut expected);
                    if *slot!=expected{return Err("Stale graph edit".into())}
                    *slot=after.clone();
                }
                Edit::RenameRecordKey{path,old,new}=>{
                    let WireValue::Record(entries)=locate(&mut next,path)? else{return Err("Expected record".into())};
                    if !safe_key(new)||entries.iter().any(|e|e.key==*new){return Err("Unsafe or duplicate new key".into())}
                    let entry=entries.iter_mut().find(|e|e.key==*old).ok_or("Old key missing")?;entry.key=new.clone();
                }
                Edit::AddObject{id,object}=>{
                    if !id_valid(id)||!used.insert(id.clone()){return Err("Object identity already used or invalid".into())}
                    next.managed_objects.insert(id.clone(),object.clone());
                }
                Edit::RemoveObject{id,before}=>{
                    let mut expected=before.clone();for v in expected.fields.values_mut(){canonical_value(v);}
                    if next.managed_objects.get(id)!=Some(&expected){return Err("Stale object removal".into())}
                    next.managed_objects.remove(id);
                }
            }
        }
        next.check(index,host,scope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::semantic::SemanticDocument;
    const SCHEMA:&[u8]=include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-schema.json");
    const GOLDEN:&[u8]=include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-graph.json");
    fn metadata()->SemanticIndex{SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(SCHEMA).unwrap()).unwrap()}
    fn path(field:&str,steps:Vec<PathStep>)->ValuePath{ValuePath{owner:Owner::Host,field:field.into(),steps}}
    fn check(doc:&ManagedDocument)->Result<CheckedDocument,String>{doc.check(&metadata(),"Host",OwnerScope::Scene)}

    #[test]
    fn s2_s3_rust_typescript_golden_alias_cycle_collection_roundtrip(){
        let doc=ManagedDocument::parse(GOLDEN).unwrap();let checked=check(&doc).unwrap();
        assert_eq!(checked.document,doc);assert_eq!(checked.report.managed_objects,2);assert_eq!(checked.report.inline_objects,1);
        assert_eq!(checked.report.external_requirements,BTreeSet::from([ExternalRequirement{kind:ExternalRefKind::Asset,id:"atlas#frame".into(),class_id:"cc.SpriteFrame".into()}]));
        assert_eq!(ManagedDocument::parse(&serde_json::to_vec(&doc).unwrap()).unwrap(),doc);
        let cloned=doc.clone();
        assert_eq!(cloned.props["primary"],cloned.props["secondary"]);
        assert_eq!(cloned.managed_objects["r2"].fields["next"],WireValue::ManagedRef("r1".into()));
    }

    #[test]
    fn s2_s3_reject_invalid_or_dangling_without_mutating_or_losing_bytes(){
        let raw:serde_json::Value=serde_json::from_slice(GOLDEN).unwrap();
        for (pointer,value) in [
            ("/serialization_version",serde_json::json!(2)),
            ("/props/primary/v",serde_json::json!("r99")),
            ("/managed_objects/r2/type_id",serde_json::json!("MissingClass")),
            ("/managed_objects/r2/schema_version",serde_json::json!(2)),
            ("/managed_objects/r2/fields/damage/v",serde_json::json!(9_007_199_254_740_992_u64)),
            ("/props/record/v/0/key",serde_json::json!("__proto__")),
            ("/props/map/v/1/key/v",serde_json::json!("r2")),
            ("/props/numeric/v/2/key",serde_json::json!("0.0000001")),
            ("/props/numeric/v/1/key",serde_json::json!("1720873269390745.3")),
            ("/props/numeric/v/3/key",serde_json::json!("-0")),
            ("/props/required/v/0/key",serde_json::json!("other")),
            ("/props/icon/v/kind",serde_json::json!("node")),
            ("/props/icon/v/id",serde_json::json!(" bad ")),
            ("/props/record/v/0/value/v/type_id",serde_json::json!("Attack")),
        ]{
            let mut broken=raw.clone();*broken.pointer_mut(pointer).unwrap()=value;
            let bytes=serde_json::to_vec(&broken).unwrap();let source=bytes.clone();
            if let Ok(doc)=ManagedDocument::parse(&bytes){assert!(check(&doc).is_err(),"{pointer}");}
            assert_eq!(bytes,source);
        }
        let duplicate=std::str::from_utf8(GOLDEN).unwrap().replace("\"primary\":{\"t\":\"managed_ref\",\"v\":\"r1\"},","\"primary\":{\"t\":\"null\"},\"primary\":{\"t\":\"managed_ref\",\"v\":\"r1\"},");
        assert!(ManagedDocument::parse(duplicate.as_bytes()).is_err());
        let mut unknown=raw.clone();unknown["props"]["primary"]["hidden"]=serde_json::json!(true);
        assert!(ManagedDocument::parse(&serde_json::to_vec(&unknown).unwrap()).is_err());
        let mut doc=ManagedDocument::parse(GOLDEN).unwrap();
        doc.managed_objects.insert("r3".into(),doc.managed_objects["r1"].clone());
        assert!(check(&doc).unwrap_err().contains("Unreachable"));
        assert!(ManagedDocument::parse(&vec![0;MAX_DOCUMENT_BYTES+1]).is_err());
    }

    #[test]
    fn s2_s3_asset_scope_transitive_and_fresh_metadata(){
        let doc=ManagedDocument::parse(GOLDEN).unwrap();
        let mut meta:serde_json::Value=serde_json::from_slice(SCHEMA).unwrap();
        meta["classes"][2]["category"]=serde_json::json!("scriptable");
        let index=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(meta.clone()).unwrap()).unwrap();
        assert!(doc.check(&index,"Host",OwnerScope::Asset).unwrap_err().contains("Asset scope"));
        // Even a null host reference cannot hide a restricted field in a
        // possible managed class.
        meta["classes"][2]["fields"].as_array_mut().unwrap().retain(|f|f["name"]!="target");
        meta["classes"][0]["fields"].as_array_mut().unwrap().push(serde_json::json!({"name":"component","schema":{"kind":"external-reference","referenceKind":"component","classId":"cc.Component","nullable":true}}));
        let index=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(meta.clone()).unwrap()).unwrap();
        assert!(doc.check(&index,"Host",OwnerScope::Asset).unwrap_err().contains("Asset scope"));
        meta["bindingReady"]=serde_json::json!(false);
        let index=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(meta).unwrap()).unwrap();
        assert!(doc.check(&index,"Host",OwnerScope::Asset).unwrap_err().contains("Binding-ready"));
    }

    #[test]
    fn s4_detached_record_key_and_map_identity_edit_atomic(){
        let index=metadata();let original=ManagedDocument::parse(GOLDEN).unwrap();
        let before=original.clone();
        let edits=[
            Edit::RenameRecordKey{path:path("record",vec![]),old:"a.b[0]".into(),new:"nested[1].name".into()},
            Edit::Replace{path:path("record",vec![PathStep::RecordValue("nested[1].name".into()),PathStep::InlineField("enabled".into())]),before:WireValue::Bool(true),after:WireValue::Bool(false)},
            Edit::Replace{path:path("map",vec![PathStep::MapValue(MapKey::Managed("r2".into()))]),before:WireValue::ManagedRef("r1".into()),after:WireValue::ManagedRef("r2".into())},
            Edit::Replace{path:ValuePath{owner:Owner::Managed("r1".into()),field:"damage".into(),steps:vec![]},before:WireValue::Int(10.),after:WireValue::Int(11.)},
        ];
        let edited=original.edit(&index,"Host",OwnerScope::Scene,&edits).unwrap().document;
        assert_eq!(original,before);
        let WireValue::Record(entries)=&edited.props["record"] else{panic!("record")};assert_eq!(entries[0].key,"nested[1].name");
        let WireValue::Object(inline)=&entries[0].value else{panic!("object")};assert_eq!(inline.fields["enabled"],WireValue::Bool(false));
        let WireValue::Map(entries)=&edited.props["map"] else{panic!("map")};assert_eq!(entries[0].key,WireValue::ManagedRef("r2".into()));assert_eq!(entries[0].value,WireValue::ManagedRef("r2".into()));
        assert_eq!(edited.managed_objects["r1"].fields["damage"],WireValue::Int(11.));
        let mut bad=edits.to_vec();bad.push(Edit::Replace{path:path("secondary",vec![]),before:WireValue::ManagedRef("r1".into()),after:WireValue::ManagedRef("r999".into())});
        assert!(original.edit(&index,"Host",OwnerScope::Scene,&bad).is_err());
        assert_eq!(original,before);
        assert!(edited.edit(&index,"Host",OwnerScope::Scene,&edits).is_err());
    }

    #[test]
    fn s4_create_new_object_only_if_reachable_and_explicit_remove_guard(){
        let index=metadata();let original=ManagedDocument::parse(GOLDEN).unwrap();
        let new=WireObject{type_id:"Attack".into(),schema_version:1,fields:BTreeMap::from([("damage".into(),WireValue::Int(50.)),("next".into(),WireValue::Null)])};
        let add=Edit::AddObject{id:"r3".into(),object:new.clone()};
        assert!(original.edit(&index,"Host",OwnerScope::Scene,&[add.clone()]).is_err());
        let linked=original.edit(&index,"Host",OwnerScope::Scene,&[add,Edit::Replace{path:path("primary",vec![]),before:WireValue::ManagedRef("r1".into()),after:WireValue::ManagedRef("r3".into())}]).unwrap().document;
        assert_eq!(linked.managed_objects.len(),3);
        let remove=Edit::RemoveObject{id:"r3".into(),before:new};
        assert!(linked.edit(&index,"Host",OwnerScope::Scene,&[remove.clone()]).is_err());
        let cleaned=linked.edit(&index,"Host",OwnerScope::Scene,&[Edit::Replace{path:path("primary",vec![]),before:WireValue::ManagedRef("r3".into()),after:WireValue::ManagedRef("r1".into())},remove]).unwrap().document;
        assert_eq!(cleaned,original);
    }
}

#[cfg(test)]
mod s7_tests{
    use super::*;
    #[test]
    fn s7_large_graph_record_map_deterministic_and_bounded(){
        let mut schema:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap();
        let host=schema["classes"].as_array_mut().unwrap().iter_mut().find(|c|c["classId"]=="Host").unwrap();
        host["fields"]=serde_json::json!([
            {"name":"head","schema":{"kind":"managed-reference","classId":"Attack"}},
            {"name":"record","schema":{"kind":"record","key":{"kind":"string"},"value":{"kind":"managed-reference","classId":"Attack"},"partial":false}},
            {"name":"map","schema":{"kind":"map","key":{"kind":"managed-reference","classId":"Attack"},"value":{"kind":"managed-reference","classId":"Attack"}}}
        ]);
        let i=SemanticIndex::try_from(serde_json::from_value::<super::super::SemanticDocument>(schema).unwrap()).unwrap();
        let n=4000;let r=12000;let id=|i:usize|format!("r{}",i+1);let reference=|i|WireValue::ManagedRef(id(i));
        let objects=(0..n).map(|k|(id(k),WireObject{type_id:"Attack".into(),schema_version:1,fields:BTreeMap::from([("damage".into(),WireValue::Int(k as f64)),("next".into(),reference((k+1)%n))])})).collect();
        let mut doc=ManagedDocument{serialization_version:1,managed_objects:objects,props:BTreeMap::from([
            ("head".into(),reference(0)),
            ("record".into(),WireValue::Record((0..r).rev().map(|k|RecordEntry{key:format!("key{k:05}"),value:reference(k%n)}).collect())),
            ("map".into(),WireValue::Map((0..n).map(|k|MapEntry{key:reference(k),value:reference((k+1)%n)}).collect()))
        ])};
        let start=std::time::Instant::now();let check=doc.check(&i,"Host",OwnerScope::Scene).unwrap();let elapsed=start.elapsed();
        let bytes=serde_json::to_vec(&check.document).unwrap();
        assert_eq!(check.report.managed_objects,n);assert_eq!(check.report.serialized_bytes,bytes.len());
        let WireValue::Record(rows)=doc.props.get_mut("record").unwrap()else{panic!()};rows.reverse();
        assert_eq!(serde_json::to_vec(&doc.check(&i,"Host",OwnerScope::Scene).unwrap().document).unwrap(),bytes);
        assert!(elapsed<std::time::Duration::from_secs(12));println!("S7 Rust graph objects={n} record={r} map={n} bytes={} check_ms={}",bytes.len(),elapsed.as_millis());
        let WireValue::Record(rows)=doc.props.get_mut("record").unwrap()else{panic!()};rows[0].key="x".repeat(1025);
        assert!(doc.check(&i,"Host",OwnerScope::Scene).is_err());
        assert!(bounded_json_size(&vec!["x".repeat(1024*1024);9],MAX_DOCUMENT_BYTES).is_err());
    }
    #[test]fn s7_metadata_duplicate_id_and_reserved_field_fail(){
        let raw=r#"{"version":3,"typescript":"5.8.3","bindingReady":true,"ids":{"a#I":"if_11111111-1111-4111-8111-111111111111","a#I":"if_22222222-2222-4222-8222-222222222222"},"interfaces":[],"classes":[],"warnings":[]}"#;
        assert!(serde_json::from_str::<super::super::SemanticDocument>(raw).is_err());
        assert!(!safe_field("_managedGraphDocument"));assert!(!safe_key("constructor"));
    }
}

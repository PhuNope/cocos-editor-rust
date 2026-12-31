//! S5 stable typed owner override paths; no row indices for Record/Map keys.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Serialize,Deserialize};
use super::{managed_authoring::GraphDraft, managed_document::{WireValue as W,WireObject,RecordEntry,MapEntry,MapKey}};
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",content="id",rename_all="snake_case",deny_unknown_fields)]
pub enum Step{Host(String),Object{ id:String,class:String,version:u32 },Field{ name:String,class:String,version:u32 },Record(String),Map(W)}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",content="value",rename_all="snake_case",deny_unknown_fields)]
pub enum Atom{Value(W),Object(WireObject),Order(Vec<W>)}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change{pub path:Vec<Step>,pub before:Option<Atom>,pub after:Option<Atom>}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphDelta{pub host:String,pub source:String,#[serde(default,skip_serializing_if="Option::is_none")]pub target_source:Option<String>,pub next_id:u64,pub base_next_id:u64,pub changes:Vec<Change>}
impl Change{
    pub fn label(&self)->String{self.path.iter().map(|s|match s{Step::Host(f)=>format!("host.{f}"),Step::Object{id,..}=>id.clone(),Step::Field{name,..}=>name.clone(),Step::Record(k)=>format!("Record[{k:?}]"),Step::Map(k)=>format!("Map[{:?}]",MapKey::from_wire(k).ok())}).collect::<Vec<_>>().join(" / ")+if matches!(self.after,Some(Atom::Order(_))){" / order"}else{""}}
}
fn change(out:&mut Vec<Change>,path:&[Step],before:Option<Atom>,after:Option<Atom>){if before!=after{out.push(Change{path:path.to_vec(),before,after});}}
fn values(out:&mut Vec<Change>,path:&mut Vec<Step>,a:Option<&W>,b:Option<&W>){
    if a==b{return}
    match (a,b){
        (Some(W::Object(a)),Some(W::Object(b))) if a.type_id==b.type_id&&a.schema_version==b.schema_version=>{
            for k in a.fields.keys().chain(b.fields.keys()).collect::<BTreeSet<_>>(){path.push(Step::Field{name:k.clone(),class:a.type_id.clone(),version:a.schema_version});values(out,path,a.fields.get(k),b.fields.get(k));path.pop();}
        },
        (Some(W::Record(a)),Some(W::Record(b)))=>{
            let a:BTreeMap<_,_>=a.iter().map(|e|(&e.key,&e.value)).collect();let b:BTreeMap<_,_>=b.iter().map(|e|(&e.key,&e.value)).collect();
            for k in a.keys().chain(b.keys()).copied().collect::<BTreeSet<_>>(){path.push(Step::Record(k.clone()));values(out,path,a.get(k).copied(),b.get(k).copied());path.pop();}
        },
        (Some(W::Map(a)),Some(W::Map(b)))=>{
            let am:BTreeMap<_,_>=a.iter().filter_map(|e|MapKey::from_wire(&e.key).ok().map(|k|(k,e))).collect();
            let bm:BTreeMap<_,_>=b.iter().filter_map(|e|MapKey::from_wire(&e.key).ok().map(|k|(k,e))).collect();
            for k in am.keys().chain(bm.keys()).collect::<BTreeSet<_>>(){
                let x=am.get(k);let y=bm.get(k);let key=y.or(x).unwrap().key.clone();
                path.push(Step::Map(key));values(out,path,x.map(|e|&e.value),y.map(|e|&e.value));path.pop();
            }
            // Ordered entries: identify by typed key, never by row position.
            change(out,path,Some(Atom::Order(a.iter().map(|e|e.key.clone()).collect())),Some(Atom::Order(b.iter().map(|e|e.key.clone()).collect())));
        },
        _=>change(out,path,a.cloned().map(Atom::Value),b.cloned().map(Atom::Value))
    }
}
impl GraphDelta{
    pub fn between(a:&GraphDraft,b:&GraphDraft)->Result<Self,String>{
        if a.host!=b.host||a.version!=b.version{return Err("Managed schema identity changed; explicit graph recovery required".into())}
        super::managed_prefab::validate_graph(a)?;super::managed_prefab::validate_graph(b)?;
        let mut changes=vec![];
        for k in a.document.props.keys().chain(b.document.props.keys()).collect::<BTreeSet<_>>(){values(&mut changes,&mut vec![Step::Host(k.clone())],a.document.props.get(k),b.document.props.get(k));}
        for id in a.document.managed_objects.keys().chain(b.document.managed_objects.keys()).collect::<BTreeSet<_>>(){
            let x=a.document.managed_objects.get(id);let y=b.document.managed_objects.get(id);
            if let (Some(x),Some(y))=(x,y){if x.type_id==y.type_id&&x.schema_version==y.schema_version{
                for k in x.fields.keys().chain(y.fields.keys()).collect::<BTreeSet<_>>(){values(&mut changes,&mut vec![Step::Object{id:id.clone(),class:x.type_id.clone(),version:x.schema_version},Step::Field{name:k.clone(),class:x.type_id.clone(),version:x.schema_version}],x.fields.get(k),y.fields.get(k));}continue;
            }}
            let descriptor=x.or(y).unwrap();
            change(&mut changes,&[Step::Object{id:id.clone(),class:descriptor.type_id.clone(),version:descriptor.schema_version}],x.cloned().map(Atom::Object),y.cloned().map(Atom::Object));
        }
        if changes.len()>4096{return Err("Managed delta exceeds 4096 changes".into())}
        let delta=Self{host:a.host.clone(),source:a.source.clone(),target_source:(a.source!=b.source).then(||b.source.clone()),next_id:b.next_id,base_next_id:a.next_id,changes};
        super::managed_document::bounded_json_size(&delta,1024*1024)?;Ok(delta)
    }
    pub fn apply(&self,base:&GraphDraft)->Result<GraphDraft,String>{
        if self.host!=base.host||self.source!=base.source||self.changes.len()>4096{return Err("Stale managed owner schema or delta quota".into())}
        super::managed_prefab::validate_graph(base)?;
        super::managed_document::bounded_json_size(self,1024*1024)?;
        let mut draft=base.clone();let mut paths=BTreeSet::new();
        for c in &self.changes{
            let identity=serde_json::to_string(&(&c.path,matches!(c.after,Some(Atom::Order(_))))).map_err(|e|e.to_string())?;
            if !paths.insert(identity){return Err("Duplicate managed override path".into())}
            if let ([Step::Object{id,..}],None,Some(Atom::Object(_)))=(c.path.as_slice(),&c.before,&c.after){
                let n=id.strip_prefix('r').and_then(|n|n.parse::<u64>().ok()).ok_or("Invalid object ID")?;
                if n<self.base_next_id||n<base.next_id{return Err(format!("Managed ID {id} was already reserved by base; resolve variant collision explicitly"))}
            }if c.path.is_empty()||c.path.len()>34{return Err("Invalid managed override path".into())}apply_change(&mut draft,c).map_err(|e|format!("{}: {e}",c.label()))?;}
        draft.next_id=base.next_id.max(self.next_id);
        if let Some(source)=&self.target_source{
            if !source.starts_with("assets/")||!source.ends_with(".ts")||source.contains(['\\',':'])||source.split('/').any(|p|matches!(p,""|"."|"..")){return Err("Invalid moved script source".into())}
            draft.source=source.clone();
        }
        super::managed_prefab::validate_graph(&draft)?;Ok(draft)
    }
}
fn replacement<T:Clone+PartialEq>(current:Option<&T>,before:Option<&T>,after:Option<&T>)->Result<Option<T>,String>{
    // Updates at an existing typed identity override the base, but deletion
    // of independently changed data, missing keys and ID collision fail closed.
    if current==before{return Ok(after.cloned())}
    if current.is_some()&&before.is_some()&&after.is_some(){return Ok(after.cloned())}
    Err("Stale/missing or colliding override identity".into())
}
fn atom_value(a:&Option<Atom>)->Result<Option<&W>,String>{match a{None=>Ok(None),Some(Atom::Value(v))=>Ok(Some(v)),_=>Err("Expected wire value atom".into())}}
fn atom_obj(a:&Option<Atom>)->Result<Option<&WireObject>,String>{match a{None=>Ok(None),Some(Atom::Object(v))=>Ok(Some(v)),_=>Err("Expected wire object atom".into())}}
fn value_replace(old:Option<&W>,c:&Change)->Result<Option<W>,String>{
    let before=atom_value(&c.before)?;let after=atom_value(&c.after)?;
    if let (Some(old),Some(expected))=(old,before){if std::mem::discriminant(old)!=std::mem::discriminant(expected)&&old!=expected{return Err("Managed value type changed in base".into())}}
    replacement(old,before,after)
}
fn fields(f:&mut BTreeMap<String,W>,k:&str,rest:&[Step],c:&Change)->Result<(),String>{
    if rest.is_empty()&&!matches!(c.after,Some(Atom::Order(_))){let next=value_replace(f.get(k),c)?;if let Some(v)=next{f.insert(k.into(),v);}else{f.remove(k);}return Ok(())}
    descend(f.get_mut(k).ok_or("Missing field")?,rest,c)
}
fn descend(v:&mut W,rest:&[Step],c:&Change)->Result<(),String>{
    if rest.is_empty(){
        let (W::Map(entries),Some(Atom::Order(order)))=(v,&c.after)else{return Err("Expected Map order override".into())};
        let mut keys=BTreeSet::new();let mut next=Vec::new();let mut original_order=Vec::new();let mut by_id=BTreeMap::new();
        for e in entries.iter(){let id=MapKey::from_wire(&e.key)?;if by_id.insert(id.clone(),e).is_some(){return Err("Duplicate typed Map identity".into())}original_order.push(id);}
        for key in order{let id=MapKey::from_wire(key)?;if !keys.insert(id.clone()){return Err("Duplicate order key".into())}if let Some(e)=by_id.remove(&id){next.push(e.clone());}}
        for id in original_order{if let Some(e)=by_id.remove(&id){next.push(e.clone());}}
        *entries=next;return Ok(())
    }
    let tail=&rest[1..];
    match (&rest[0],v){
        (Step::Field{name,class,version},W::Object(o)) if o.type_id==*class&&o.schema_version==*version=>fields(&mut o.fields,name,tail,c),
        (Step::Record(k),W::Record(a))=>{
            let at=a.iter().position(|e|e.key==*k);
            if tail.is_empty()&&!matches!(c.after,Some(Atom::Order(_))){
                let next=value_replace(at.map(|i|&a[i].value),c)?;
                match (at,next){(Some(i),Some(v))=>a[i].value=v,(Some(i),None)=>{a.remove(i);},(None,Some(v))=>a.push(RecordEntry{key:k.clone(),value:v}),_=>{}}
                a.sort_by(|a,b|a.key.encode_utf16().cmp(b.key.encode_utf16()));Ok(())
            }else{descend(&mut a[at.ok_or("Missing Record key")?].value,tail,c)}
        },
        (Step::Map(key),W::Map(a))=>{
            let id=MapKey::from_wire(key)?;let at=a.iter().position(|e|MapKey::from_wire(&e.key).ok().as_ref()==Some(&id));
            if tail.is_empty()&&!matches!(c.after,Some(Atom::Order(_))){
                let next=value_replace(at.map(|i|&a[i].value),c)?;
                match (at,next){(Some(i),Some(v))=>a[i].value=v,(Some(i),None)=>{a.remove(i);},(None,Some(v))=>a.push(MapEntry{key:key.clone(),value:v}),_=>{}}Ok(())
            }else{descend(&mut a[at.ok_or("Missing typed Map key")?].value,tail,c)}
        },
        _=>Err("Typed override path changed in base".into())
    }
}
fn apply_change(d:&mut GraphDraft,c:&Change)->Result<(),String>{
    match &c.path[0]{
        Step::Host(k)=>fields(&mut d.document.props,k,&c.path[1..],c),
        Step::Object{id,class,version}=>{
            if c.path.len()==1{
                let current=d.document.managed_objects.get(id);let before=atom_obj(&c.before)?;let after=atom_obj(&c.after)?;
                if current!=before{return Err("Stale object identity or changed object class".into())}
                if let Some(o)=after{d.document.managed_objects.insert(id.clone(),o.clone());}else{d.document.managed_objects.remove(id);}Ok(())
            }else{
                let Step::Field{name,class:fc,version:fv}=&c.path[1]else{return Err("Expected object field".into())};
                let o=d.document.managed_objects.get_mut(id).ok_or("Missing managed object ID")?;
                if o.type_id!=*class||o.schema_version!=*version||fc!=class||fv!=version{return Err("Managed object class/version changed".into())}
                fields(&mut o.fields,name,&c.path[2..],c)
            }
        },
        _=>Err("Expected host or managed object root".into())
    }
}

/// Dependencies stored by a variant are explicit typed values and key
/// identities, including before values needed for conflict diagnostics.
pub fn external_assets(d:&GraphDelta)->Vec<String>{
    use super::managed_document::ExternalRefKind as K;
    fn walk(v:&W,out:&mut Vec<String>){match v{
        W::ExternalRef(r) if matches!(r.kind,K::Asset|K::Scriptable)=>out.push(r.id.clone()),
        W::Array(a)=>for v in a{walk(v,out)},W::Object(o)=>for v in o.fields.values(){walk(v,out)},
        W::Record(a)=>for e in a{walk(&e.value,out)},W::Map(a)=>for e in a{walk(&e.key,out);walk(&e.value,out)},_=>{}
    }}
    let mut out=vec![];
    for c in &d.changes{
        for p in &c.path{if let Step::Map(k)=p{walk(k,&mut out)}}
        for a in [&c.before,&c.after].into_iter().flatten(){match a{Atom::Value(v)=>walk(v,&mut out),Atom::Object(o)=>for v in o.fields.values(){walk(v,&mut out)},Atom::Order(a)=>for v in a{walk(v,&mut out)}}}
    }out
}

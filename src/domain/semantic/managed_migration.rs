//! S7 detached migration review for host, shared graph and inline values.
//! Stable identities for Record and Map; no inferred renames or source writes.
use std::collections::BTreeMap;
use super::{SemanticIndex,managed_authoring::{GraphDraft,draft_value,MAX_OWNER_BYTES},managed_document::{WireValue as W,ValuePath,Owner,PathStep,MapKey,locate,bounded_json_size}};
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Location{Owner(Owner),Inline(ValuePath)}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Row{pub at:Location,pub class:String,pub field:String,pub missing:bool}
impl Row{pub fn label(&self)->String{format!("{:?} · {}.{}",self.at,self.class,self.field)}}
fn fields<'a>(draft:&'a GraphDraft,at:&Location)->Result<(&'a str,&'a BTreeMap<String,W>),String>{
    match at{
        Location::Owner(Owner::Host)=>Ok((&draft.host,&draft.document.props)),
        Location::Owner(Owner::Managed(id))=>{let object=draft.document.managed_objects.get(id).ok_or("Stale managed owner")?;Ok((&object.type_id,&object.fields))},
        Location::Inline(path)=>{
            let values=match &path.owner{Owner::Host=>&draft.document.props,Owner::Managed(id)=>&draft.document.managed_objects.get(id).ok_or("Missing managed owner")?.fields};
            let mut value=values.get(&path.field).ok_or("Missing field")?;
            for step in &path.steps{value=match (value,step){
                (W::Array(a),PathStep::ArrayIndex(i))=>a.get(*i),
                (W::Object(o),PathStep::InlineField(f))=>o.fields.get(f),
                (W::Record(a),PathStep::RecordValue(k))=>a.iter().find(|e|e.key==*k).map(|e|&e.value),
                (W::Map(a),PathStep::MapValue(k))=>a.iter().find(|e|MapKey::from_wire(&e.key).as_ref().ok()==Some(k)).map(|e|&e.value),
                _=>None
            }.ok_or("Stale typed migration path")?;}
            let W::Object(o)=value else{return Err("Migration path is not inline object".into())};Ok((&o.type_id,&o.fields))
        }
    }
}
fn fields_mut<'a>(draft:&'a mut GraphDraft,at:&Location)->Result<(&'a str,&'a mut BTreeMap<String,W>),String>{
    match at{
        Location::Owner(Owner::Host)=>Ok((&draft.host,&mut draft.document.props)),
        Location::Owner(Owner::Managed(id))=>{let object=draft.document.managed_objects.get_mut(id).ok_or("Stale managed owner")?;Ok((&object.type_id,&mut object.fields))},
        Location::Inline(path)=>{let W::Object(o)=locate(&mut draft.document,path)? else{return Err("Migration path is not inline object".into())};Ok((&o.type_id,&mut o.fields))}
    }
}
/// Enumerate known class field changes. Unknown classes remain byte-exact
/// recovery data and are never automatically removed or replaced.
pub fn review(d:&GraphDraft,index:&SemanticIndex)->Result<Vec<Row>,String>{
    let mut out=Vec::new();
    let add=|rows:&mut Vec<Row>,at:Location,class:&str,fields:&BTreeMap<String,W>|->Result<(),String>{
        if let Some(c)=index.class(class){
            for key in fields.keys(){if !c.fields.iter().any(|f|f.name==*key){if rows.len()>=4096{return Err("Migration review exceeds 4096 issues; repair smaller sections".into())}rows.push(Row{at:at.clone(),class:class.into(),field:key.clone(),missing:false});}}
            for f in &c.fields{if !fields.contains_key(&f.name){if rows.len()>=4096{return Err("Migration review exceeds 4096 issues; repair smaller sections".into())}rows.push(Row{at:at.clone(),class:class.into(),field:f.name.clone(),missing:true});}}
        }Ok(())
    };
    let mut stack=Vec::new();
    let mut owner=|at:Owner,class:&str,fields:&BTreeMap<String,W>|->Result<(),String>{
        add(&mut out,Location::Owner(at.clone()),class,fields)?;
        // The owner envelope is already byte-bounded; traverse detached values.
        for (name,value) in fields{stack.push((ValuePath{owner:at.clone(),field:name.clone(),steps:vec![]},value.clone()));}Ok(())
    };
    owner(Owner::Host,&d.host,&d.document.props)?;for (id,o) in &d.document.managed_objects{owner(Owner::Managed(id.clone()),&o.type_id,&o.fields)?;}
    let mut budget=100_000;
    while let Some((path,v))=stack.pop(){
        if budget==0{return Err("Migration traversal quota exceeded".into())}budget-=1;
        if path.steps.len()>32{continue}
        let push=|stack:&mut Vec<(ValuePath,W)>,step:PathStep,v:W|{let mut p=path.clone();p.steps.push(step);stack.push((p,v));};
        match v{
            W::Object(o)=>{add(&mut out,Location::Inline(path.clone()),&o.type_id,&o.fields)?;for (name,v) in o.fields{push(&mut stack,PathStep::InlineField(name),v);}},
            W::Array(a)=>for (i,v) in a.into_iter().enumerate(){push(&mut stack,PathStep::ArrayIndex(i),v);},
            W::Record(a)=>for e in a{push(&mut stack,PathStep::RecordValue(e.key),e.value);},
            W::Map(a)=>for e in a{if let Ok(k)=MapKey::from_wire(&e.key){push(&mut stack,PathStep::MapValue(k),e.value);}},
            _=>{}
        }
    }
    Ok(out)
}
pub fn candidates(d:&GraphDraft,index:&SemanticIndex,row:&Row)->Vec<String>{
    let Ok((class,values))=fields(d,&row.at)else{return vec![]};
    if class!=row.class{return vec![]}
    index.class(class).map(|c|c.fields.iter().filter(|f|!values.contains_key(&f.name)).map(|f|f.name.clone()).collect()).unwrap_or_default()
}
/// Review row binds its type and exact owner/path. Only an obsolete field
/// may be renamed to a currently missing field or explicitly discarded.
pub fn resolve(d:&mut GraphDraft,index:&SemanticIndex,row:&Row,rename:Option<&str>)->Result<(),String>{
    if row.missing{return Err("Use reviewed defaults for missing schema fields".into())}
    let mut next=d.clone();let (class,values)=fields_mut(&mut next,&row.at)?;
    if class!=row.class{return Err("Migration class changed".into())}
    let schema=index.class(class).ok_or("Missing class")?;
    if schema.fields.iter().any(|f|f.name==row.field){return Err("Field is no longer obsolete".into())}
    let value=values.remove(&row.field).ok_or("Obsolete field already removed")?;
    if let Some(name)=rename{
        if !schema.fields.iter().any(|f|f.name==name)||values.contains_key(name){return Err("Rename target must be missing and declared".into())}
        values.insert(name.into(),value);
    }
    bounded_json_size(&next,MAX_OWNER_BYTES)?;*d=next;Ok(())
}
pub fn add_missing(d:&mut GraphDraft,index:&SemanticIndex)->Result<usize,String>{
    let mut next=d.clone();let mut count=0;
    // Review existing paths first; added defaults already recursively contain
    // bounded schema values. Recheck each location/field before writing.
    let rows=review(&next,index)?;
    for row in rows.iter().filter(|r|r.missing){
        if count>=1024{return Err("Migration exceeds reviewed field quota".into())}
        let (class,values)=fields_mut(&mut next,&row.at)?;
        if class!=row.class{return Err("Migration class changed".into())}
        let spec=index.class(class).and_then(|c|c.fields.iter().find(|f|f.name==row.field)).ok_or("Stale missing field")?;
        if !values.contains_key(&row.field){values.insert(row.field.clone(),draft_value(&spec.schema,index,0));count+=1;}
        bounded_json_size(&next,MAX_OWNER_BYTES)?;
    }
    *d=next;Ok(count)
}

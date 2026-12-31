//! Stable component-file identity and typed managed deltas for variants.
use serde::{Serialize,Deserialize};
use std::collections::{BTreeMap,BTreeSet};
use crate::domain::{Component,ComponentId,Node,Value};
use super::{managed_authoring::SLOT,managed_delta::GraphDelta,managed_prefab as managed};
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentDelta{
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub removed:Vec<ComponentId>,
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub added:Vec<Component>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub order:Option<Vec<ComponentId>>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")] pub edits:BTreeMap<ComponentId,ComponentEdit>,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentEdit{
    pub type_id:String,
    #[serde(default,skip_serializing_if="Option::is_none")] pub enabled:Option<bool>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")] pub props:BTreeMap<String,Option<Value>>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub graph:Option<GraphDelta>
}
impl ComponentDelta{
    pub fn between(a:&Node,b:&Node)->Result<Self,String>{
        let mut out=Self::default();
        for c in &a.components{
            let Some(d)=b.component_by_id(c.id)else{out.removed.push(c.id);continue};
            if c.type_id!=d.type_id{return Err("Component file identity reused for another type".into())}
            let mut edit=ComponentEdit{type_id:c.type_id.clone(),enabled:(c.enabled!=d.enabled).then_some(d.enabled),props:BTreeMap::new(),graph:None};
            for k in c.props.keys().chain(d.props.keys()).collect::<BTreeSet<_>>(){
                if c.props.get(k)==d.props.get(k){continue}
                if k==SLOT{
                    if let (Some(x),Some(y))=(managed::read(&c.props)?,managed::read(&d.props)?){edit.graph=Some(GraphDelta::between(&x,&y)?);continue}
                }
                edit.props.insert(k.clone(),d.props.get(k).cloned());
            }
            if edit.enabled.is_some()||!edit.props.is_empty()||edit.graph.is_some(){out.edits.insert(c.id,edit);}
        }
        out.added=b.components.iter().filter(|c|a.component_by_id(c.id).is_none()).cloned().collect();
        let default_order=a.components.iter().filter(|c|!out.removed.contains(&c.id)).map(|c|c.id).chain(out.added.iter().map(|c|c.id)).collect::<Vec<_>>();
        let order=b.components.iter().map(|c|c.id).collect::<Vec<_>>();
        if order!=default_order{out.order=Some(order)}Ok(out)
    }
    pub fn apply(&self,node:&mut Node)->Result<(),String>{
        for id in &self.removed{let at=node.components.iter().position(|c|c.id==*id).ok_or("Stale removed component identity")?;node.components.remove(at);}
        for c in &self.added{if node.component_by_id(c.id).is_some(){return Err("Variant component ID collides with base".into())}node.components.push(c.clone());}
        for (id,e) in &self.edits{
            let c=node.component_by_id_mut(*id).ok_or("Managed variant component no longer exists")?;
            if c.type_id!=e.type_id{return Err("Managed variant component type changed".into())}
            if let Some(v)=e.enabled{c.enabled=v}
            for (k,v) in &e.props{if let Some(v)=v{c.props.insert(k.clone(),v.clone());}else{c.props.remove(k);}}
            if let Some(g)=&e.graph{
                if e.props.contains_key(SLOT){return Err("Conflicting managed owner overrides".into())}
                let current=managed::read(&c.props)?.ok_or("Managed base owner missing")?;
                let next=g.apply(&current)?;managed::write(&mut c.props,&next)?;
            }
        }
        if let Some(order)=&self.order{
            let mut keys=BTreeSet::new();let mut arranged=vec![];
            for id in order{if !keys.insert(*id){return Err("Duplicate component order identity".into())}arranged.push(node.component_by_id(*id).ok_or("Stale component order identity")?.clone());}
            arranged.extend(node.components.iter().filter(|c|!keys.contains(&c.id)).cloned());node.components=arranged;
        }
        Ok(())
    }
    pub fn is_empty(&self)->bool{self==&Self::default()}
}

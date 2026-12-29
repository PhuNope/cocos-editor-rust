//! Inspector-only typed multi-value adapter. Mixed is UI state, never Value.
use crate::domain::{Component,ComponentId,ComponentSchema,NodeId,PropertySchema,Value,ValueKind,Vec2,Vec3};
use super::{EditorContext,commands::{Batch,Command,SetOptionalProperty}};
use std::collections::BTreeSet;

#[derive(Clone,Debug,Default)]
pub struct PropertyQuery{words:Vec<String>}
impl PropertyQuery{
    pub fn new(s:&str)->Self{Self{words:s.split_whitespace().map(str::to_lowercase).collect()}}
    pub fn is_empty(&self)->bool{self.words.is_empty()}
    pub fn matches_text(&self,text:&str)->bool{let text=text.to_lowercase();self.words.iter().all(|w|text.contains(w))}
    pub fn matches(&self,component:&str,p:&PropertySchema)->bool{
        !p.hidden&&self.matches_text(&format!("{component} {} {} {} {} {}",p.name,p.label(),p.group.as_deref().unwrap_or(""),p.header.as_deref().unwrap_or(""),p.tooltip.as_deref().unwrap_or("")))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EditMode{ChangedAxes,Replace}
#[derive(Clone,Debug,PartialEq)]
struct Target{node:NodeId,component:ComponentId,stored:Option<Value>,effective:Value}
#[derive(Clone,Debug,PartialEq)]
pub struct PropertySnapshot{pub mixed:bool,pub first:Value,targets:Vec<Target>,epoch:u64,version:u64,type_id:String,nth:usize,name:String}
fn value(c:&Component,s:&ComponentSchema,name:&str)->Option<Value>{c.props.get(name).cloned().or_else(||s.property(name).map(|p|p.default_value()))}
pub fn component_snapshot(ctx:&EditorContext,nodes:&[NodeId],schema:&ComponentSchema,nth:usize,prop:&PropertySchema)->Result<PropertySnapshot,String>{
    if nodes.is_empty()||nodes.iter().collect::<BTreeSet<_>>().len()!=nodes.len(){return Err("Invalid inspector selection".into())}
    if ctx.asset_identity_busy()||prop.hidden||prop.readonly{return Err("Property unavailable or read-only".into())}
    let mut targets=vec![];
    for &node in nodes{
        let n=ctx.scene.node(node).filter(|_|ctx.editor_can_select(node)).ok_or("Node missing or protected")?;
        let c=n.components.iter().filter(|c|c.type_id==schema.id).nth(nth).ok_or("Component is not common to all selected nodes")?;
        if prop.visible_if.as_ref().is_some_and(|cond|!cond.holds(value(c,schema,&cond.property).as_ref())){return Err("Property not visible on every selected node".into())}
        targets.push(Target{node,component:c.id,stored:c.props.get(&prop.name).cloned(),effective:value(c,schema,&prop.name).ok_or("Unknown property")?});
    }
    let first=targets[0].effective.clone();let mixed=targets.iter().any(|t|t.effective!=first);
    Ok(PropertySnapshot{mixed,first,targets,epoch:ctx.scene_document_epoch(),version:ctx.history.version(),type_id:schema.id.clone(),nth,name:prop.name.clone()})
}
pub fn simple_kind(p:&PropertySchema)->bool{!matches!(p.kind,ValueKind::Array|ValueKind::Object)}
pub fn validate_value(ctx:&EditorContext,p:&PropertySchema,v:&Value)->Result<(),String>{
    let numeric=|n:f64|n.is_finite()&&p.min.is_none_or(|x|n>=x)&&p.max.is_none_or(|x|n<=x);
    let good=match (&p.kind,v){
        (ValueKind::Bool,Value::Bool(_))|(ValueKind::String,Value::String(_))|(ValueKind::Color,Value::Color(_))=>true,
        (ValueKind::Int,Value::Int(i))=>numeric(*i as f64),
        (ValueKind::Float,Value::Float(f))=>numeric(*f),
        (ValueKind::Enum,Value::Enum(i))=>p.enum_list.is_empty()||p.enum_list.iter().any(|e|e.value==*i),
        (ValueKind::Vec2,Value::Vec2(v))=>numeric(v.x)&&numeric(v.y),
        (ValueKind::Vec3,Value::Vec3(v))=>numeric(v.x)&&numeric(v.y)&&numeric(v.z),
        (ValueKind::Asset,Value::Asset(None))|(ValueKind::Node,Value::Node(None))=>true,
        (ValueKind::Asset,Value::Asset(Some(id)))=>super::resource_picker::check_asset_assignment(ctx,id,p.asset_type.as_deref()).is_ok(),
        (ValueKind::Node,Value::Node(Some(id)))=>ctx.scene.node(*id).is_some_and(|n|p.component_type.as_ref().is_none_or(|t|n.component(t).is_some())),
        _=>false
    };
    if good{Ok(())}else{Err(format!("Invalid typed value for {}",p.name))}
}
pub fn combine_axes(seed:&Value,next:&Value,current:&Value,mode:EditMode)->Value{
    if mode==EditMode::Replace{return next.clone()}
    match (seed,next,current){
        (Value::Vec2(a),Value::Vec2(b),Value::Vec2(c))=>Value::Vec2(Vec2::new(if a.x!=b.x{b.x}else{c.x},if a.y!=b.y{b.y}else{c.y})),
        (Value::Vec3(a),Value::Vec3(b),Value::Vec3(c))=>Value::Vec3(Vec3::new(if a.x!=b.x{b.x}else{c.x},if a.y!=b.y{b.y}else{c.y},if a.z!=b.z{b.z}else{c.z})),
        _=>next.clone()
    }
}
pub fn apply_component(ctx:&mut EditorContext,snap:&PropertySnapshot,prop:&PropertySchema,next:Value,mode:EditMode,gesture:Option<u64>)->Result<bool,String>{
    if ctx.asset_identity_busy()||ctx.scene_document_epoch()!=snap.epoch||ctx.history.version()!=snap.version||prop.name!=snap.name||prop.hidden||prop.readonly{return Err("Inspector property snapshot is stale or read-only".into())}
    let schema=ctx.schemas.get(&snap.type_id).ok_or("Component schema missing")?;
    // Re-project physics group choices in the UI, but schema visibility and
    // kind remain authoritative for the current component declaration.
    let current=schema.property(&snap.name).filter(|p|p.kind==prop.kind&&!p.hidden&&!p.readonly).ok_or("Property schema changed")?;
    let fresh=component_snapshot(ctx,&snap.targets.iter().map(|t|t.node).collect::<Vec<_>>(),schema,snap.nth,current)?;
    if fresh.targets.iter().zip(&snap.targets).any(|(a,b)|a.component!=b.component||a.stored!=b.stored||a.effective!=b.effective){return Err("Property changed before apply".into())}
    let mut cmds:Vec<Box<dyn Command>>=vec![];let mut changed=false;
    for target in &snap.targets{
        let v=combine_axes(&snap.first,&next,&target.effective,mode);
        if simple_kind(prop){validate_value(ctx,current,&v)?;validate_value(ctx,prop,&v)?;}
        else{super::complex_properties::validate_edit(ctx,current,&target.effective,&v)?;super::complex_properties::validate_edit(ctx,prop,&target.effective,&v)?;}
        changed|=v!=target.effective;
        // Retain missing authored properties if the effective default is unchanged.
        let stored=if v==target.effective&&target.stored.is_none(){None}else{Some(v)};
        cmds.push(Box::new(SetOptionalProperty::new(target.node,target.component,&prop.name,stored)));
    }
    if !changed{return Ok(false)}
    if ctx.execute_inspector_gesture(Box::new(Batch::new(&format!("Edit {}",prop.label()),cmds)),gesture){Ok(true)}else{Err("Inspector edit rejected".into())}
}

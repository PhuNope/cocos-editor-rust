//! GD3d bounded persistent Button Click bindings. The wire value embeds typed
//! Node references so the existing scene/prefab clone and override paths remap them.
use super::{ComponentId,NodeId,Scene,Value};
use std::collections::{BTreeMap,BTreeSet};
pub const PROPERTY:&str="serializedClickSignals";
pub const MAX_BINDINGS:usize=64;
const BINDING_TYPE:&str="cocos.SerializedSignalBinding.v1";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action { LabelText,LabelFontSize,SpriteGrayscale,SpriteEnabled,ButtonInteractable }
impl Action {
    pub const ALL:[Self;5]=[Self::LabelText,Self::LabelFontSize,Self::SpriteGrayscale,Self::SpriteEnabled,Self::ButtonInteractable];
    pub fn id(self)->&'static str{match self{
        Self::LabelText=>"cc.Label.SetText.v1",Self::LabelFontSize=>"cc.Label.SetFontSize.v1",
        Self::SpriteGrayscale=>"cc.Sprite.SetGrayscale.v1",Self::SpriteEnabled=>"cc.Sprite.SetEnabled.v1",
        Self::ButtonInteractable=>"cc.Button.SetInteractable.v1"}}
    pub fn label(self)->&'static str{match self{
        Self::LabelText=>"Label / SetText (string)",Self::LabelFontSize=>"Label / SetFontSize (number)",
        Self::SpriteGrayscale=>"Sprite / SetGrayscale (bool)",Self::SpriteEnabled=>"Sprite / SetEnabled (bool)",
        Self::ButtonInteractable=>"Button / SetInteractable (bool)"}}
    pub fn class(self)->&'static str{match self{
        Self::LabelText|Self::LabelFontSize=>"cc.Label",
        Self::SpriteGrayscale|Self::SpriteEnabled=>"cc.Sprite",Self::ButtonInteractable=>"cc.Button"}}
    pub fn default_arg(self)->Value{match self{
        Self::LabelText=>Value::String(String::new()),Self::LabelFontSize=>Value::Float(24.0),
        _=>Value::Bool(true)}}
    pub fn accepts(self,v:&Value)->bool{match(self,v){
        (Self::LabelText,Value::String(s))=>s.len()<=4096,
        (Self::LabelFontSize,Value::Float(n))=>n.is_finite()&&*n>=1.0&&*n<=512.0,
        (Self::SpriteGrayscale|Self::SpriteEnabled|Self::ButtonInteractable,Value::Bool(_))=>true,
        _=>false}}
    fn parse(s:&str)->Result<Self,String>{Self::ALL.into_iter().find(|a|a.id()==s).ok_or_else(||format!("Unrecognized signal method: {s}"))}
}

#[derive(Clone,Debug,PartialEq)]
pub struct Binding {
    pub id:String,pub enabled:bool,pub target:Option<NodeId>,pub action:Action,pub arg:Value
}
fn valid_id(id:&str)->bool{!id.is_empty()&&id.len()<=80&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')}
pub fn encode(list:&[Binding])->Value{
    Value::Array(list.iter().map(|b|Value::Object{type_id:BINDING_TYPE.into(),fields:BTreeMap::from([
        ("id".into(),Value::String(b.id.clone())),("enabled".into(),Value::Bool(b.enabled)),
        ("target".into(),Value::Node(b.target)),("action".into(),Value::String(b.action.id().into())),
        ("arg".into(),b.arg.clone())])}).collect())
}
pub fn decode(value:Option<&Value>)->Result<Vec<Binding>,String>{
    let Some(value)=value else{return Ok(Vec::new())};
    let Value::Array(values)=value else{return Err("Signal list is not an array".into())};
    if values.len()>MAX_BINDINGS{return Err("Signal list exceeds 64 bindings".into())}
    let mut ids=BTreeSet::new();
    values.iter().enumerate().map(|(i,v)|{
        let invalid=||format!("Invalid serialized signal binding at row {}",i+1);
        let Value::Object{type_id,fields}=v else{return Err(invalid())};
        if type_id!=BINDING_TYPE||fields.len()!=5{return Err(invalid())}
        let Some(Value::String(id))=fields.get("id") else{return Err(invalid())};
        let Some(Value::Bool(enabled))=fields.get("enabled") else{return Err(invalid())};
        let Some(Value::Node(target))=fields.get("target") else{return Err(invalid())};
        let Some(Value::String(action))=fields.get("action") else{return Err(invalid())};
        let action=Action::parse(action)?;
        let arg=fields.get("arg").ok_or_else(||invalid())?.clone();
        if !valid_id(id)||!ids.insert(id.clone())||!action.accepts(&arg){return Err(invalid())}
        Ok(Binding{id:id.clone(),enabled:*enabled,target:*target,action,arg})
    }).collect()
}
/// Exact class-qualified owner; duplicate matching components are invalid,
/// including disabled duplicates. Never bind to an arbitrary first component.
pub fn resolve(scene:&Scene,b:&Binding)->Result<ComponentId,String>{
    let owner=scene.node(b.target.ok_or("No target selected")?).ok_or("Target node is missing")?;
    let mut matches=owner.components.iter().filter(|c|c.type_id==b.action.class());
    let exact=matches.next().ok_or_else(||format!("Target lacks {}",b.action.class()))?;
    if matches.next().is_some(){return Err(format!("Ambiguous {} on target",b.action.class()))}
    Ok(exact.id)
}
pub fn validate(scene:&Scene,list:&[Binding])->Result<(),String>{
    // Round-trip strict shape, count, type and unique listener identities.
    decode(Some(&encode(list)))?;
    for b in list{if b.enabled{resolve(scene,b).map_err(|e|format!("Signal {}: {e}",b.id))?;}}
    Ok(())
}

/// EV1 standalone typed event persistence DTO (not native scene integration).
pub mod serializable_event;
pub mod callable_catalog;
pub mod event_authoring;
pub mod event_usage;

pub mod event_migration;
pub mod native_event_migration;

//! GD16: bounded declarative SDK v1. Never executes downloaded code.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
use serde_json::Value as Json;
use sha2::{Digest,Sha256};
use crate::{application::{actions::Action,templates::NodeTemplate,EditorContext},domain::{ComponentSchema,PropertySchema,Value,ValueKind,Scene}};
use super::model::{PanelDecl,InspectorLayout,MenuItem,ShortcutDecl,Widget};
pub const MAX_MANIFEST:usize=128*1024;
pub const MAX_PACKAGES:usize=16;
#[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd,Serialize,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum Permission{Ui,Store,SceneEdit,ImportGuard,BuildGuard}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeDrawer{pub id:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gizmo{pub component:String,pub size:f64,pub color:[u8;4],pub view:GizmoView}
#[derive(Clone,Copy,Debug,Serialize,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum GizmoView{TwoD,ThreeD}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportRule{pub asset_type:String,pub max_bytes:u64,pub message:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildRule{pub component:String,pub maximum:usize,pub message:String}
#[derive(Clone,Debug,Default,Serialize,Deserialize)]
#[serde(default,deny_unknown_fields)]
pub struct Contrib{
    pub components:Vec<ComponentSchema>,
    pub templates:Vec<NodeTemplate>,
    pub store:BTreeMap<String,Json>,
    pub messages:BTreeMap<String,Vec<Action>>,
    pub component_inspectors:BTreeMap<String,InspectorLayout>,
    pub asset_inspectors:BTreeMap<String,InspectorLayout>,
    pub drawers:Vec<RangeDrawer>,
    pub gizmos:Vec<Gizmo>,
    pub import_rules:Vec<ImportRule>,
    pub build_rules:Vec<BuildRule>,
    pub menu:Vec<MenuItem>,
    pub shortcuts:Vec<ShortcutDecl>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest{
    pub sdk_version:u32,pub name:String,pub version:String,pub title:String,pub description:String,
    pub permissions:BTreeSet<Permission>,
    #[serde(default)]pub panels:BTreeMap<String,PanelDecl>,
    #[serde(default)]pub contributions:Contrib,
}
fn short(s:&str,n:usize)->bool{!s.is_empty()&&s.len()<=n&&!s.chars().any(|c|c.is_control()&&c!='\n'&&c!='\t')}
fn ident(s:&str)->bool{!s.is_empty()&&s.len()<=96&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))&&!s.starts_with('.')&&!s.ends_with('.')&&!s.contains("..")}
fn name_ok(s:&str)->bool{s.strip_prefix("sdk.").is_some_and(|s|!s.is_empty()&&s.len()<=40&&s.bytes().next().is_some_and(|b|b.is_ascii_lowercase())&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-'))}
fn version_ok(s:&str)->bool{s.split('.').count()==3&&s.split('.').all(|v|!v.is_empty()&&(v=="0"||!v.starts_with('0'))&&v.parse::<u32>().is_ok())}
fn scalar(j:&Json)->bool{j.is_boolean()||j.as_str().is_some_and(|s|s.len()<=2048)||j.as_f64().is_some_and(|n|n.is_finite()&&n.abs()<=1e9)}
fn numeric(p:&PropertySchema,v:f64)->bool{v.is_finite()&&v.abs()<=1e9&&p.min.is_none_or(|m|v>=m)&&p.max.is_none_or(|m|v<=m)}
fn literal(p:&PropertySchema,j:&Json)->Result<Value,String>{
    let okay=match p.kind{
        ValueKind::Bool=>j.is_boolean(),
        ValueKind::String=>j.as_str().is_some_and(|s|s.len()<=2048),
        ValueKind::Int=>j.as_i64().is_some_and(|v|numeric(p,v as f64)),
        ValueKind::Float=>j.as_f64().is_some_and(|v|numeric(p,v)),
        ValueKind::Enum=>j.as_i64().is_some_and(|v|p.enum_list.iter().any(|e|e.value==v)),
        ValueKind::Vec2|ValueKind::Vec3=>j.as_array().is_some_and(|v|v.len()==(if p.kind==ValueKind::Vec2{2}else{3})&&v.iter().all(|x|x.as_f64().is_some_and(|n|numeric(p,n)))),
        _=>false
    };
    if !okay{return Err(format!("Invalid SDK literal for {}",p.name))}
    Ok(Value::from_json(p.kind,j))
}
impl Manifest{
    pub fn prefix(&self)->String{format!("{}.",self.name)}
    pub fn owns(&self,id:&str)->bool{ident(id)&&id.starts_with(&self.prefix())}
    pub fn panel_id(&self,key:&str)->String{if key=="default"{self.name.clone()}else{format!("{}.{key}",self.name)}}
    fn panel_exists(&self,id:&str)->bool{self.panels.keys().any(|k|self.panel_id(k)==id)}
    pub fn schema(&self,id:&str)->Option<&ComponentSchema>{self.contributions.components.iter().find(|s|s.id==id)}
    fn owned_store(&self,key:&str)->bool{self.owns(key)&&self.contributions.store.contains_key(key)}
    fn message(&self,id:&str)->bool{self.owns(id)&&self.contributions.messages.contains_key(id)}
    fn reference(&self,s:&str)->Result<(),String>{
        if let Some(k)=s.strip_prefix("store."){if !self.owned_store(k){return Err(format!("Foreign store reference {s}"))}}
        Ok(())
    }
    fn text(&self,s:&str)->Result<(),String>{
        if s.len()>2048{return Err("SDK text exceeds 2048 bytes".into())}
        let mut tail=s;
        while let Some((_,rest))=tail.split_once('{'){let Some((key,next))=rest.split_once('}')else{break};self.reference(key)?;tail=next;}
        Ok(())
    }
    fn widgets(&self,items:&[Widget],schema:Option<&ComponentSchema>,depth:usize,count:&mut usize)->Result<(),String>{
        if depth>8{return Err("SDK widget nesting exceeds 8".into())}
        for w in items{
            *count+=1;if *count>512{return Err("SDK widget limit".into())}
            match w{
                Widget::Label{text,..}|Widget::Help{text}=>self.text(text)?,
                Widget::Button{label,message,args,tooltip}=>{if !self.message(message)||!args.is_null(){return Err("SDK button must call an owned message with null args".into())}self.text(label)?;if let Some(t)=tooltip{self.text(t)?}},
                Widget::Progress{value,max,label,..}=>{self.reference(value)?;self.reference(max)?;if let Some(t)=label{self.text(t)?}},
                Widget::Property{name}=>{if schema.and_then(|s|s.property(name)).is_none(){return Err("SDK property widget has unknown field".into())}},
                Widget::StoreNumber{key,label,min,max,..}=>{if !self.owned_store(key)||!self.contributions.store[key].is_number()||min.is_some_and(|n|!n.is_finite())||max.is_some_and(|n|!n.is_finite())||min.zip(*max).is_some_and(|(a,b)|a>b){return Err("Invalid SDK numeric store binding".into())}self.text(label)?},
                Widget::StoreText{key,label}=>{if !self.owned_store(key)||!self.contributions.store[key].is_string(){return Err("Invalid SDK text store binding".into())}self.text(label)?},
                Widget::StoreToggle{key,label}=>{if !self.owned_store(key)||!self.contributions.store[key].is_boolean(){return Err("Invalid SDK Bool store binding".into())}self.text(label)?},
                Widget::Swatch{source}=>self.reference(source)?,
                Widget::Row{children}=>self.widgets(children,schema,depth+1,count)?,
                Widget::Group{children,title,..}=>{self.text(title)?;self.widgets(children,schema,depth+1,count)?},
                Widget::If{value,equals,children}=>{self.reference(value)?;if !scalar(equals){return Err("SDK condition must be scalar".into())}self.widgets(children,schema,depth+1,count)?},
                Widget::Separator=>{}
            }
        }Ok(())
    }
    fn layout(&self,l:&InspectorLayout,schema:Option<&ComponentSchema>,count:&mut usize)->Result<(),String>{
        // No hidden native fields or body override for foreign component schemas.
        if !l.hide.is_empty(){return Err("SDK inspectors cannot hide authored fields".into())}
        self.widgets(&l.header,schema,0,count)?;self.widgets(&l.footer,schema,0,count)?;
        if schema.is_none()&&!l.sections.is_empty(){return Err("Asset/foreign inspector supports header/footer only".into())}
        let mut listed=BTreeSet::new();
        for s in &l.sections{self.text(&s.title)?;for p in &s.properties{if schema.and_then(|s|s.property(p)).is_none()||!listed.insert(p){return Err("Unknown or duplicate SDK inspector property".into())}}self.widgets(&s.widgets,schema,0,count)?;}
        Ok(())
    }
    pub fn required_permissions(&self)->BTreeSet<Permission>{
        let c=&self.contributions;let mut p=BTreeSet::new();
        if !self.panels.is_empty()||!c.component_inspectors.is_empty()||!c.asset_inspectors.is_empty()||!c.drawers.is_empty()||!c.gizmos.is_empty()||!c.menu.is_empty()||!c.shortcuts.is_empty()||!c.messages.is_empty(){p.insert(Permission::Ui);}
        if !c.store.is_empty(){p.insert(Permission::Store);}
        if !c.components.is_empty()||!c.templates.is_empty()||c.messages.values().flatten().any(|a|matches!(a,Action::SetProperty{..}|Action::AddProperty{..}|Action::CreateNode{..})){p.insert(Permission::SceneEdit);}
        if !c.import_rules.is_empty(){p.insert(Permission::ImportGuard);}
        if !c.build_rules.is_empty(){p.insert(Permission::BuildGuard);}
        p
    }
    pub fn validate(&self)->Result<(),String>{
        let c=&self.contributions;
        if self.sdk_version!=1||!name_ok(&self.name)||!version_ok(&self.version)||!short(&self.title,96)||!short(&self.description,2048)||self.permissions!=self.required_permissions(){return Err("Incompatible SDK, name/version or permissions do not exactly match contributions".into())}
        if [self.panels.len(),c.components.len(),c.templates.len(),c.store.len(),c.messages.len(),c.component_inspectors.len(),c.asset_inspectors.len(),c.drawers.len(),c.gizmos.len(),c.import_rules.len(),c.build_rules.len(),c.menu.len(),c.shortcuts.len()].iter().any(|n|*n>32){return Err("SDK contribution limit (32 per kind)".into())}
        let mut ids=BTreeSet::new();
        for s in &c.components{
            if !self.owns(&s.id)||!ids.insert(&s.id)||s.scriptable||s.serializable||!s.requires.is_empty()||!s.implements.is_empty()||s.script_class.is_some()||s.properties.len()>32{return Err("SDK component must be unique, owned and data-only".into())}
            let mut fields=BTreeSet::new();
            for p in &s.properties{
                if !ident(&p.name)||!fields.insert(&p.name)||p.hidden||p.readonly||p.visible_if.is_some()||p.min.is_some_and(|n|!n.is_finite())||p.max.is_some_and(|n|!n.is_finite())||p.min.zip(p.max).is_some_and(|(a,b)|a>b)||p.step.is_some_and(|n|!n.is_finite()||n<=0.)||p.space.is_some_and(|n|!n.is_finite()||n<0.||n>128.){return Err("Invalid SDK property descriptor".into())}
                let j=p.default.as_ref().ok_or("SDK properties need explicit defaults")?;literal(p,j)?;
                if let Some(id)=&p.ui{if !c.drawers.iter().any(|d|&d.id==id)||!matches!(p.kind,ValueKind::Int|ValueKind::Float)||p.min.is_none()||p.max.is_none(){return Err("Custom SDK range drawer needs own numeric min/max".into())}}
            }
        }
        for (k,v) in &c.store{if !self.owns(k)||!scalar(v){return Err("SDK store initial values must be own bounded scalars".into())}}
        let mut templates=BTreeSet::new();
        for t in &c.templates{
            if !self.owns(&t.id)||!templates.insert(&t.id)||!t.children.is_empty()||t.needs_canvas||t.components.is_empty()||t.components.len()>8{return Err("SDK templates are flat, owned and bounded".into())}
            if t.position.is_some_and(|v|v.iter().any(|n|!n.is_finite()||n.abs()>1e6)){return Err("Invalid template position".into())}
            let mut types=BTreeSet::new();
            for comp in &t.components{
                let schema=self.schema(&comp.type_id).ok_or("SDK templates may instantiate only owned components")?;
                if !types.insert(&comp.type_id){return Err("Duplicate template component".into())}
                for (name,value) in &comp.props{literal(schema.property(name).ok_or("Unknown template field")?,value)?;}
            }
        }
        for (name,actions) in &c.messages{
            if !self.owns(name)||actions.is_empty()||actions.len()>32{return Err("Invalid SDK message".into())}
            // A message is either an atomic scene edit batch, a single create,
            // or pure store/log/open-panel actions; never mixes effects.
            let mut targets=BTreeSet::new();
            let scene=actions.iter().any(|a|matches!(a,Action::SetProperty{..}|Action::AddProperty{..}|Action::CreateNode{..}));
            for a in actions{
                match a{
                    Action::SetProperty{component,property,value}=>{if !targets.insert((component,property)){return Err("Duplicate SDK edit target".into())}literal(self.schema(component).and_then(|s|s.property(property)).ok_or("SDK edit must target owned property")?,value)?;},
                    Action::AddProperty{component,property,amount}=>{if !targets.insert((component,property)){return Err("Duplicate SDK edit target".into())}let p=self.schema(component).and_then(|s|s.property(property)).ok_or("SDK edit must target owned property")?;if !matches!(p.kind,ValueKind::Int|ValueKind::Float)||!amount.is_finite()||amount.abs()>1e9{return Err("SDK add needs bounded number".into())}},
                    Action::CreateNode{template} if actions.len()==1&&templates.contains(template)=>{},
                    Action::Log{text,..} if !scene=>self.text(text)?,
                    Action::SetStore{key,value} if !scene&&self.owned_store(key)&&scalar(value)&&self.contributions.store[key].is_number()==value.is_number()&&self.contributions.store[key].is_string()==value.is_string()=>{},
                    Action::AddStore{key,amount} if !scene&&self.owned_store(key)&&self.contributions.store[key].is_number()&&amount.is_finite()&&amount.abs()<=1e9=>{},
                    Action::ToggleStore{key} if !scene&&self.owned_store(key)&&self.contributions.store[key].is_boolean()=>{},
                    Action::OpenPanel{panel} if !scene&&self.panel_exists(panel)=>{},
                    _=>return Err("Forbidden SDK action or mixed scene/non-scene transaction".into())
                }
            }
        }
        let mut count=0;
        for (id,p) in &self.panels{if !ident(id)||id.contains('.')||p.kind.as_deref().unwrap_or("simple-json")!="simple-json"||!short(&p.title,96){return Err("SDK accepts only simple-json panels".into())}self.widgets(&p.layout,None,0,&mut count)?;}
        for (id,l) in &c.component_inspectors{if !ident(id){return Err("Invalid component inspector target".into())}self.layout(l,self.schema(id),&mut count)?;}
        for (id,l) in &c.asset_inspectors{if !ident(id){return Err("Invalid asset inspector target".into())}self.layout(l,None,&mut count)?;}
        let mut drawer_ids=BTreeSet::new();for d in &c.drawers{if !self.owns(&d.id)||!drawer_ids.insert(&d.id){return Err("Duplicate or foreign SDK drawer ID".into())}}
        for g in &c.gizmos{if !ident(&g.component)||!g.size.is_finite()||g.size<=0.||g.size>1e4{return Err("Invalid SDK gizmo".into())}}
        for r in &c.import_rules{if !ident(&r.asset_type)||r.max_bytes==0||r.max_bytes>32*1024*1024||!short(&r.message,256){return Err("Invalid SDK import guard".into())}}
        for r in &c.build_rules{if !ident(&r.component)||r.maximum>100_000||!short(&r.message,256){return Err("Invalid SDK build guard".into())}}
        for m in &c.menu{if !m.path.starts_with("Extension/")||!self.message(&m.message)||!m.args.is_null()||!short(&m.label,96){return Err("SDK menu must target owned message in Extension menu".into())}}
        for s in &c.shortcuts{if !self.message(&s.message)||!s.args.is_null()||!short(&s.win,40)||!s.win.contains("ctrl+")||s.when.as_ref().is_some_and(|w|w.split('|').any(|p|!self.panel_exists(p))){return Err("SDK shortcut needs Ctrl and owned message/scope".into())}}
        Ok(())
    }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package{pub raw:String,pub sha256:String,pub enabled:bool}
impl Package{
    pub fn review(raw:String)->Result<Self,String>{
        if raw.len()>MAX_MANIFEST{return Err("SDK manifest exceeds 128 KiB".into())}
        let m:Manifest=serde_json::from_str(&raw).map_err(|e|format!("SDK manifest: {e}"))?;m.validate()?;
        Ok(Self{sha256:format!("{:x}",Sha256::digest(raw.as_bytes())),raw,enabled:false})
    }
    pub fn manifest(&self)->Result<Manifest,String>{
        let checked=Self::review(self.raw.clone())?;
        if checked.sha256!=self.sha256{return Err("SDK manifest digest changed after review".into())}
        serde_json::from_str(&self.raw).map_err(|e|e.to_string())
    }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog{pub version:u32,pub packages:BTreeMap<String,Package>}
impl Default for Catalog{fn default()->Self{Self{version:1,packages:BTreeMap::new()}}}
impl Catalog{pub fn validate(&self)->Result<(),String>{if self.version!=1||self.packages.len()>MAX_PACKAGES{return Err("Invalid plugin catalog version/count".into())}for (id,p) in &self.packages{if &p.manifest()?.name!=id{return Err("Plugin catalog identity mismatch".into())}}Ok(())}}
#[derive(Clone,Debug)]
pub enum Change{Install{package:Package,expected:Option<String>},Enable{name:String,sha:String},Disable{name:String,sha:String},Remove{name:String,sha:String}}
#[derive(Clone,Default)]
pub struct Hooks{pub import:Vec<(String,ImportRule)>,pub build:Vec<(String,BuildRule)>}
impl Hooks{
    pub fn remove(&mut self,owner:&str){self.import.retain(|(o,_)|o!=owner);self.build.retain(|(o,_)|o!=owner);}
    pub fn check_import(&self,kind:&str,size:u64)->Result<(),String>{for (id,r) in &self.import{if kind==r.asset_type&&size>r.max_bytes{return Err(format!("Plugin {id}: {}",r.message))}}Ok(())}
    pub fn check_build(&self,scene:&Scene)->Result<(),String>{for (id,r) in &self.build{let count=scene.nodes().flat_map(|n|&n.components).filter(|c|c.type_id==r.component).count();if count>r.maximum{return Err(format!("Plugin {id}: {} ({count} > {})",r.message,r.maximum))}}Ok(())}
}
/// No arbitrary dispatch. Recheck live schema ownership, values and locks.
/// Scene edits are one command batch (or a single native template creation).
pub fn run_message(ctx:&mut EditorContext,m:&Manifest,actions:&[Action])->Result<(),String>{
    use crate::application::commands::{Batch,Command,SetProperty};
    if ctx.asset_identity_busy()||ctx.close_confirmation_pending()||ctx.prefab_edit_url().is_some(){return Err("SDK action unavailable while editing stage closes or runtime/build is active".into())}
    let mut edits:Vec<Box<dyn Command>>=vec![];
    for a in actions{
        match a{
            Action::SetProperty{component,property,..}|Action::AddProperty{component,property,..}=>{
                let declared=m.schema(component).and_then(|s|s.property(property)).ok_or("Foreign SDK component property")?;
                let actual=ctx.schemas.get(component).filter(|s|s.source==m.name).and_then(|s|s.property(property)).filter(|p|*p==declared).ok_or("SDK schema changed")?;
                for n in ctx.selection.nodes(){
                    if ctx.editor_node_locked(*n){return Err("SDK edit selection locked".into())}
                    let Some(c)=ctx.scene.node(*n).and_then(|n|n.component(component))else{continue};
                    let next=match a{
                        Action::SetProperty{value,..}=>literal(actual,value)?,
                        Action::AddProperty{amount,..}=>{
                            let old=c.get(property).cloned().unwrap_or_else(||actual.default_value());let next=old.as_f64().ok_or("SDK numeric field changed type")?+amount;
                            let json=if actual.kind==ValueKind::Int{Json::from(next.round() as i64)}else{Json::from(next)};
                            literal(actual,&json)?
                        }
                        _=>unreachable!()
                    };
                    crate::application::inspector_properties::validate_value(ctx,actual,&next)?;
                    edits.push(Box::new(SetProperty::new(*n,c.id,property,next)));
                }
            }
            Action::CreateNode{template}=>{if ctx.templates.get(template).is_none_or(|t|t.source!=m.name){return Err("SDK template disappeared".into())}ctx.create_from_template(template,None).ok_or("SDK template create rejected")?;},
            Action::Log{text,..}=>{let msg=ctx.interpolate(text);ctx.console.info(msg);},
            Action::SetStore{key,value}=>ctx.store_set(key,value.clone()),
            Action::AddStore{key,amount}=>{let n=ctx.store_get(key).as_f64().ok_or("SDK store type changed")?+amount;if !n.is_finite()||n.abs()>1e9{return Err("SDK store numeric bounds".into())}ctx.store_set(key,Json::from(n));},
            Action::ToggleStore{key}=>{let n=ctx.store_get(key).as_bool().ok_or("SDK store type changed")?;ctx.store_set(key,Json::from(!n));},
            Action::OpenPanel{panel}=>ctx.ui_requests.push(crate::application::UiRequest::OpenPanel(panel.clone())),
            _=>return Err("Forbidden SDK action".into())
        }
    }
    if !edits.is_empty()&&!ctx.execute(Box::new(Batch::new(&m.title,edits))){return Err("SDK edit rejected".into())}
    Ok(())
}
#[derive(Default)]
pub(crate) struct UiState{
    pub catalog:Catalog,pub active:BTreeSet<String>,pub errors:BTreeMap<String,String>,
    pub pending:Option<Change>,pub status:String,pub ready:bool,
}

#[cfg(test)]
mod tests{
    use super::*;
    const EXAMPLE:&str=include_str!("../../extensions/sdk-example/package.json");
    #[test]fn review_rejects_incompatible_foreign_code_and_ungranted_permissions(){
        let p=Package::review(EXAMPLE.into()).unwrap();assert!(!p.enabled);let m=p.manifest().unwrap();assert_eq!(m.required_permissions(),m.permissions);
        let raw:Json=serde_json::from_str(EXAMPLE).unwrap();
        for (key,value) in [("sdk_version",Json::from(2)),("name",Json::from("core")),("permissions",serde_json::json!(["ui"])),("scripts",serde_json::json!({"postinstall":"no"}))]{
            let mut v=raw.clone();v[key]=value;assert!(Package::review(v.to_string()).is_err(),"{key}");
        }
        let mut v=raw.clone();v["contributions"]["messages"]["sdk.level-tools.reset"]=serde_json::json!([{"action":"post","message":"build"}]);assert!(Package::review(v.to_string()).is_err());
        let mut v=raw.clone();v["panels"]["default"]["layout"][0]["text"]=Json::from("{store.__messages}");assert!(Package::review(v.to_string()).is_err());
        let mut v=raw.clone();v["contributions"]["components"][0]["id"]=Json::from("cc.Camera");assert!(Package::review(v.to_string()).is_err());
        let mut v=raw.clone();v["contributions"]["components"][0]["properties"][0]["min"]=Json::from(999);assert!(Package::review(v.to_string()).is_err());
        let mut bad=p.clone();bad.raw.push(' ');assert!(bad.manifest().is_err());
    }
}

#[cfg(test)]
pub(crate) struct TestRoot(pub std::path::PathBuf);
#[cfg(test)]
impl TestRoot{
    pub(crate) fn create()->Result<Self,String>{
        let mut nonce=[0_u8;12];getrandom::fill(&mut nonce).map_err(|_|"Test entropy unavailable")?;
        let name: String=nonce.iter().map(|n|format!("{n:02x}")).collect();
        let path=std::env::temp_dir().join(format!("cocos-gd16-{name}"));
        std::fs::create_dir(&path).map_err(|e|e.to_string())?;Ok(Self(path))
    }
}
#[cfg(test)]
impl Drop for TestRoot{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}

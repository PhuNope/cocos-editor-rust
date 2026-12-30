//! Managed V2 UI metadata; never serialized as native arbitrary components.
use super::{ui_authoring::Layout,Scene,NodeId,Value,Vec3};
use serde::{Serialize,Deserialize};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Insets{pub left:u32,pub right:u32,pub bottom:u32,pub top:u32}
impl Insets{
    pub fn validate(self,w:u32,h:u32)->Result<(),String>{
        if self.left.checked_add(self.right).is_none_or(|x|x>=w)||self.bottom.checked_add(self.top).is_none_or(|x|x>=h)||[self.left,self.right,self.top,self.bottom].iter().all(|n|*n==0){return Err("Nine-slice requires nonempty center and at least one border".into())}Ok(())
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group{pub layout:Layout,pub targets:Vec<NodeId>}
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Atlas {pub columns:u32,pub rows:u32,pub first:u32,pub count:u32,pub fps:u32,pub looped:bool}
impl Default for Atlas{fn default()->Self{Self{columns:4,rows:1,first:0,count:4,fps:12,looped:true}}}
impl Atlas{
    pub fn validate(self,w:u32,h:u32)->Result<(),String>{
        if !(1..=64).contains(&self.columns)||!(1..=64).contains(&self.rows)||!(1..=256).contains(&self.count)||!(1..=60).contains(&self.fps)
            ||self.first.checked_add(self.count).is_none_or(|end|end>self.columns*self.rows)||w==0||h==0||w%self.columns!=0||h%self.rows!=0{
            return Err("Atlas requires divisible grid, bounded frame range and 1–60 fps".into())
        }Ok(())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipRect{pub x:f64,pub y:f64,pub w:f64,pub h:f64}
impl Default for ClipRect{fn default()->Self{Self{x:0.,y:0.,w:0.5,h:1.}}}
impl ClipRect{pub fn validate(self)->Result<(),String>{if [self.x,self.y,self.w,self.h].iter().any(|v|!v.is_finite()||*v<0.||*v>1.)||self.w<=0.||self.h<=0.||self.x+self.w>1.||self.y+self.h>1.{return Err("Clip must be a nonempty normalized rectangle inside Sprite".into())}Ok(())}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ControlKind{#[default] Button,Toggle,Slider}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control{pub kind:ControlKind,pub enabled:bool,pub tab_order:u16,pub checked:bool,pub value:u8,pub step:u8}
impl Default for Control{fn default()->Self{Self{kind:ControlKind::Button,enabled:true,tab_order:0,checked:false,value:50,step:10}}}
impl Control{pub fn validate(self)->Result<(),String>{if self.value>100||!(1..=100).contains(&self.step){return Err("Control requires percent 0–100 and step 1–100".into())}Ok(())}}
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeUi{pub groups:Vec<Group>,pub slices:BTreeMap<NodeId,Insets>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]pub flipbooks:BTreeMap<NodeId,Atlas>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]pub clips:BTreeMap<NodeId,ClipRect>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]pub controls:BTreeMap<NodeId,Control>,
}
impl RuntimeUi{
    pub fn is_empty(&self)->bool{self.groups.is_empty()&&self.slices.is_empty()&&self.flipbooks.is_empty()&&self.clips.is_empty()&&self.controls.is_empty()}
    pub fn validate(&self,scene:&Scene)->Result<(),String>{
        if self.groups.len()>32||self.slices.len()>64||self.flipbooks.len()>64||self.clips.len()>64||self.controls.len()>64{return Err("Runtime UI budget".into())}
        let mut used=BTreeSet::new();
        if !self.groups.is_empty()||!self.controls.is_empty(){
            let mut cameras=scene.nodes().filter(|n|n.component("cc.Camera").is_some());
            let cam=cameras.next().ok_or("Responsive UI requires Camera")?;
            if cameras.next().is_some()||cam.parent!=Some(scene.root)||cam.rotation!=Vec3::ZERO||cam.scale!=Vec3::ONE||cam.component("cc.Camera").and_then(|c|c.get("projection"))!=Some(&Value::Enum(0)){return Err("Responsive UI requires one root orthographic unrotated Camera".into())}
        }
        for group in &self.groups{
            if group.layout.resize_parent||group.targets.len()>64||group.targets.is_empty()||group.layout.size.x>4096.||group.layout.size.y>4096.{return Err("Responsive group requires bounded virtual root rectangle".into())}
            let plan=group.layout.compute(scene,&group.targets)?;
            if plan.parent!=scene.root||plan.placements.iter().any(|p|p.size.x>4096.||p.size.y>4096.){return Err("Responsive group requires root Sprite children".into())}
            for &id in &group.targets{
                let n=scene.node(id).ok_or("Missing UI target")?;
                if !used.insert(id)||n.component("cc.Sprite").is_none()||scene.animation.clips.iter().flat_map(|c|&c.tracks).any(|t|t.target==id){return Err("Responsive targets must be distinct Sprite nodes without animation tracks".into())}
            }
        }
        if used.len()>64{return Err("Responsive target budget".into())}
        for (&id,i) in &self.slices{
            let n=scene.node(id).ok_or("Missing sliced Sprite target")?;
            if n.parent!=Some(scene.root)||n.prefab.is_some()||!n.active||n.component("cc.Sprite").and_then(|c|c.get("type"))!=Some(&Value::Enum(1))||n.component("cc.UITransform").is_none(){return Err("Nine-slice requires root SLICED Sprite".into())}
            i.validate(1025,1025)?;
        }
        for (&id,atlas) in &self.flipbooks{
            let n=scene.node(id).ok_or("Missing flipbook Sprite")?;
            if n.parent!=Some(scene.root)||n.prefab.is_some()||!n.active||self.slices.contains_key(&id)||n.component("cc.Sprite").and_then(|c|c.get("type"))!=Some(&Value::Enum(0))||n.component("cc.UITransform").is_none(){return Err("Flipbook requires root SIMPLE Sprite".into())}
            if !(1..=64).contains(&atlas.columns)||!(1..=64).contains(&atlas.rows){return Err("Atlas grid budget".into())}
            atlas.validate(atlas.columns,atlas.rows)?;
        }
        for (&id,clip) in &self.clips{
            let n=scene.node(id).ok_or("Missing clip Sprite")?;
            if n.parent!=Some(scene.root)||n.prefab.is_some()||!n.active||n.component("cc.Sprite").is_none()||n.component("cc.UITransform").is_none(){return Err("Clip requires active root Sprite".into())}
            clip.validate()?;
        }
        for (&id,c) in &self.controls{
            let n=scene.node(id).ok_or("Missing UI control Sprite")?;
            if n.parent!=Some(scene.root)||!n.active||n.prefab.is_some()||n.rotation!=Vec3::ZERO||n.scale!=Vec3::ONE||n.component("cc.Sprite").is_none()||n.component("cc.UITransform").is_none()||scene.animation.clips.iter().flat_map(|clip|&clip.tracks).any(|t|t.target==id){return Err("Controls require active unrotated unit-scale root Sprites without TRS animation".into())}
            c.validate()?;
        }
        if !self.controls.is_empty()&&scene.nodes().any(|n|n.components.iter().any(|c|c.type_id==super::render_objects::TYPE)){return Err("Controls require base Sprite pass without Render Objects".into())}
        Ok(())
    }
    pub fn targets(&self)->BTreeSet<NodeId>{self.groups.iter().flat_map(|g|g.targets.iter().copied()).chain(self.slices.keys().copied()).chain(self.flipbooks.keys().copied()).chain(self.clips.keys().copied()).chain(self.controls.keys().copied()).collect()}
}

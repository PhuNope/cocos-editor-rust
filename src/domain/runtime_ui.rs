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
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeUi{pub groups:Vec<Group>,pub slices:BTreeMap<NodeId,Insets>}
impl RuntimeUi{
    pub fn is_empty(&self)->bool{self.groups.is_empty()&&self.slices.is_empty()}
    pub fn validate(&self,scene:&Scene)->Result<(),String>{
        if self.groups.len()>32||self.slices.len()>64{return Err("Runtime UI budget".into())}
        let mut used=BTreeSet::new();
        if !self.groups.is_empty(){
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
        Ok(())
    }
    pub fn targets(&self)->BTreeSet<NodeId>{self.groups.iter().flat_map(|g|g.targets.iter().copied()).chain(self.slices.keys().copied()).collect()}
}

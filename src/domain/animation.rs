//! Scene-owned animation, independent of UI, file paths and runtime objects.
use super::{NodeId, Scene, Vec3};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Property { Position, Rotation, Scale }
impl Property {
    pub const ALL:[Self;3]=[Self::Position,Self::Rotation,Self::Scale];
    pub fn get(self,n:&super::Node)->Vec3 {match self{Self::Position=>n.position,Self::Rotation=>n.rotation,Self::Scale=>n.scale}}
    pub fn set(self,n:&mut super::Node,v:Vec3){match self{Self::Position=>n.position=v,Self::Rotation=>n.rotation=v,Self::Scale=>n.scale=v}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Interpolation { Step, Linear, Smooth }
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {pub time:f64,pub value:Vec3,pub interpolation:Interpolation}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {pub target:NodeId,pub property:Property,pub keys:Vec<Key>}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {pub time:f64,pub name:String}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {pub name:String,pub duration:f64,pub looping:bool,pub tracks:Vec<Track>,pub markers:Vec<Marker>}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {pub from:String,pub to:String,pub exit_time:f64,pub blend:f64,pub parameter:String,pub threshold:f64}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animation {pub version:u32,pub clips:Vec<Clip>,pub start:String,pub parameters:BTreeMap<String,f64>,pub transitions:Vec<Transition>}
impl Default for Animation {fn default()->Self{Self{version:1,clips:vec![],start:String::new(),parameters:BTreeMap::new(),transitions:vec![]}}}
fn valid_name(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'-'|b' '))}
fn number(n:f64)->bool{n.is_finite()&&n.abs()<=1e6}
fn vector(v:Vec3)->bool{[v.x,v.y,v.z].into_iter().all(number)}
fn time(t:f64,d:f64)->bool{t.is_finite()&&t>=0.&&t<=d}
pub fn lerp(a:Vec3,b:Vec3,t:f64)->Vec3{Vec3::new(a.x+(b.x-a.x)*t,a.y+(b.y-a.y)*t,a.z+(b.z-a.z)*t)}
impl Track {
    pub fn record(&mut self,key:Key){match self.keys.binary_search_by(|k|k.time.total_cmp(&key.time)){Ok(i)=>self.keys[i]=key,Err(i)=>self.keys.insert(i,key)}}
    pub fn sample(&self,t:f64)->Option<Vec3>{
        if !t.is_finite(){return None}
        let first=self.keys.first()?;
        let i=self.keys.partition_point(|k|k.time<=t);
        if i==0{return Some(first.value)}
        let a=&self.keys[i-1];let Some(b)=self.keys.get(i)else{return Some(a.value)};
        let x=((t-a.time)/(b.time-a.time)).clamp(0.,1.);
        let weight=match a.interpolation{Interpolation::Step=>0.,Interpolation::Linear=>x,Interpolation::Smooth=>x*x*(3.-2.*x)};
        Some(lerp(a.value,b.value,weight))
    }
}
impl Animation {
    pub fn is_empty(&self)->bool{self.clips.is_empty()&&self.start.is_empty()&&self.parameters.is_empty()&&self.transitions.is_empty()&&self.version==1}
    pub fn validate(&self)->Result<(),String>{
        if self.version!=1||self.clips.len()>32||self.transitions.len()>128||self.parameters.len()>32{return Err("Invalid animation version or budget".into())}
        let names:BTreeSet<_>=self.clips.iter().map(|c|c.name.as_str()).collect();
        if names.len()!=self.clips.len()||(!self.start.is_empty()&&!names.contains(self.start.as_str()))||(!self.clips.is_empty()&&self.start.is_empty()) {return Err("Invalid clip identities or start clip".into())}
        let mut count=0;
        for c in &self.clips {
            if !valid_name(&c.name)||!c.duration.is_finite()||!(0.01..=600.).contains(&c.duration)||c.tracks.len()>128||c.markers.len()>128{return Err("Invalid clip name, duration or budget".into())}
            let mut tracks=BTreeSet::new();
            for t in &c.tracks {
                if t.target.0==0||!tracks.insert((t.target,t.property))||t.keys.is_empty()||t.keys.len()>512{return Err("Invalid or duplicate track".into())}
                count+=t.keys.len();
                if count>8192||t.keys.iter().any(|k|!time(k.time,c.duration)||!vector(k.value))||t.keys.windows(2).any(|w|w[0].time>=w[1].time){return Err("Invalid key value, order or budget".into())}
            }
            if c.markers.iter().any(|m|!valid_name(&m.name)||!time(m.time,c.duration))||c.markers.windows(2).any(|w|w[0].time>w[1].time){return Err("Invalid event markers".into())}
        }
        if self.parameters.iter().any(|(n,v)|!valid_name(n)||!number(*v)){return Err("Invalid animation parameter".into())}
        for t in &self.transitions {
            let from=self.clips.iter().find(|c|c.name==t.from).ok_or("Missing transition source")?;
            if t.from==t.to||!names.contains(t.to.as_str())||!time(t.exit_time,from.duration)||t.exit_time<=0.||!time(t.blend,10.)||!number(t.threshold)||(!t.parameter.is_empty()&&!self.parameters.contains_key(&t.parameter)){return Err("Invalid transition".into())}
        }
        Ok(())
    }
    pub fn validate_targets(&self,scene:&Scene)->Result<(),String>{
        self.validate()?;
        for t in self.clips.iter().flat_map(|c|&c.tracks){
            let n=scene.node(t.target).filter(|n|n.id!=scene.root).ok_or("Animation target missing or root")?;
            if n.prefab.is_some()||n.component("cc.Camera").is_some()||scene.descendants(n.id).iter().any(|id|scene.node(*id).is_some_and(|n|n.component("cc.Camera").is_some())){return Err("Animation target must be a non-camera authored node".into())}
        }Ok(())
    }
    pub fn preview(&self,scene:&Scene,name:&str,t:f64)->Result<Scene,String>{
        self.validate_targets(scene)?;
        let c=self.clips.iter().find(|c|c.name==name).ok_or("Clip missing")?;
        let mut pose=scene.clone();
        for track in &c.tracks {if let Some(v)=track.sample(t.clamp(0.,c.duration)){track.property.set(pose.node_mut(track.target).ok_or("Target missing")?,v);}}
        Ok(pose)
    }
}

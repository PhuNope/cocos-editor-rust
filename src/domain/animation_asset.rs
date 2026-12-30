//! Portable clip slots and strict Cocos native VectorTrack conversion.
use super::{animation::{Animation,Clip,Track,Key,Property,Interpolation},NodeId,Scene,Vec3};
use serde::{Deserialize,Serialize};
use serde_json::Value as J;
use std::collections::{BTreeMap,BTreeSet};
pub const LIMIT:u64=1024*1024;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipAsset {pub version:u32,pub slots:BTreeMap<NodeId,String>,pub clip:Clip}
impl ClipAsset {
    pub fn validate(&self)->Result<(),String>{
        if self.version!=1||self.slots.len()>128||self.slots.values().any(|s|s.is_empty()||s.len()>512||s.chars().any(char::is_control)){return Err("Invalid clip asset version or slots".into())}
        let ids:BTreeSet<_>=self.clip.tracks.iter().map(|t|t.target).collect();
        if ids.is_empty()||ids!=self.slots.keys().copied().collect(){return Err("Clip asset must bind each track to one declared slot".into())}
        let a=Animation{start:self.clip.name.clone(),clips:vec![self.clip.clone()],..Default::default()};a.validate()
    }
    pub fn capture(clip:&Clip,scene:&Scene)->Result<Self,String>{
        let a=Animation{start:clip.name.clone(),clips:vec![clip.clone()],..Default::default()};
        a.validate_targets(scene)?;
        let slots=clip.tracks.iter().map(|t|{let name=&scene.node(t.target).expect("validated target").name;(t.target,if name.is_empty(){format!("Node #{}",t.target.0)}else{name.clone()})}).collect();
        let asset=Self{version:1,slots,clip:clip.clone()};asset.validate()?;Ok(asset)
    }
    pub fn parse(text:&str)->Result<Self,String>{
        if text.len() as u64>LIMIT{return Err("Clip source exceeds byte budget".into())}
        let value:Self=serde_json::from_str(text).map_err(|e|e.to_string())?;value.validate()?;Ok(value)
    }
    pub fn json(&self)->Result<String,String>{self.validate()?;let s=serde_json::to_string_pretty(self).map_err(|e|e.to_string())?;if s.len() as u64>LIMIT{return Err("Clip exceeds byte budget".into())}Ok(s)}
    pub fn bind(&self,scene:&Scene,mapping:&BTreeMap<NodeId,NodeId>,name:&str)->Result<Clip,String>{
        self.validate()?;
        if mapping.len()!=self.slots.len()||!self.slots.keys().all(|k|mapping.contains_key(k))||mapping.values().copied().collect::<BTreeSet<_>>().len()!=mapping.len(){return Err("Bind every slot to a distinct target explicitly".into())}
        let mut clip=self.clip.clone();clip.name=name.to_owned();for t in &mut clip.tracks{t.target=*mapping.get(&t.target).ok_or("Missing slot binding")?;}
        let a=Animation{start:clip.name.clone(),clips:vec![clip.clone()],..Default::default()};a.validate_targets(scene)?;Ok(clip)
    }
}
struct Native<'a>{table:Option<&'a Vec<J>>}
impl<'a> Native<'a>{
    fn object(&self,v:&'a J,kind:&str)->Result<&'a J,String>{
        let x=if let Some(i)=v.get("__id__"){if v.as_object().is_none_or(|m|m.len()!=1){return Err("Malformed native object reference".into())}self.table.and_then(|t|i.as_u64().and_then(|n|usize::try_from(n).ok()).and_then(|i|t.get(i))).ok_or("Invalid native object reference")?}else{v};
        if x["__type__"]!=kind{return Err(format!("Expected {kind}"))}Ok(x)
    }
    fn fields(v:&J,allowed:&[&str])->Result<(),String>{
        if v.as_object().is_none_or(|m|m.keys().any(|k|!allowed.contains(&k.as_str())&&!matches!(k.as_str(),"__type__"|"__editorExtras__"))){return Err("Unknown native animated field".into())}Ok(())
    }
    fn optional_zero(v:&J,k:&str)->bool{v.get(k).is_none_or(|n|n.as_f64()==Some(0.))}
    fn empty(v:&J,k:&str)->bool{v.get(k).is_none_or(|n|n.is_null()||n.as_array().is_some_and(Vec::is_empty))}
    fn channel(&self,v:&'a J)->Result<Vec<(f64,f64,Interpolation)>,String>{
        let ch=self.object(v,"cc.animation.Channel")?;Self::fields(ch,&["_curve","name"])?;let curve=self.object(&ch["_curve"],"cc.RealCurve")?;Self::fields(curve,&["_times","_values","preExtrapolation","postExtrapolation"])?;
        if ["preExtrapolation","postExtrapolation"].iter().any(|k|curve.get(k).is_some_and(|v|v.as_u64()!=Some(1))){return Err("Only clamped native curves supported".into())}
        let times=curve["_times"].as_array().ok_or("Unsupported native time encoding")?;
        let values=curve["_values"].as_array().ok_or("Unsupported native value encoding")?;
        if times.len()!=values.len()||times.len()>512{return Err("Native curve key count mismatch".into())}
        let mut keys=vec![];
        for (t,value) in times.iter().zip(values){
            let time=t.as_f64().ok_or("Invalid native key time")?;let value=self.object(value,"cc.RealKeyframeValue")?;Self::fields(value,&["value","interpolationMode","tangentWeightMode","leftTangentWeight","rightTangentWeight","easingMethod","leftTangent","rightTangent"])?;
            if !["tangentWeightMode","leftTangentWeight","rightTangentWeight","easingMethod","leftTangent","rightTangent"].iter().all(|k|Self::optional_zero(value,k)){return Err("Weighted or eased native keys unsupported".into())}
            let mode=match value.get("interpolationMode").map(|n|n.as_u64()).unwrap_or(Some(0)){
                Some(0)=>Interpolation::Linear,Some(1)=>Interpolation::Step,
                Some(2) if Self::optional_zero(value,"leftTangent")&&Self::optional_zero(value,"rightTangent")=>Interpolation::Smooth,
                _=>return Err("Only zero-tangent native cubic interpolation supported".into())
            };
            let value=value.get("value").map(|n|n.as_f64()).unwrap_or(Some(0.)).ok_or("Invalid native value")?;
            keys.push((time,value,mode));
        }Ok(keys)
    }
    fn track(&self,v:&'a J)->Result<(String,Property,Vec<Key>),String>{
        let t=self.object(v,"cc.animation.VectorTrack")?;Self::fields(t,&["_nComponents","_binding","_channels"])?;
        if t["_nComponents"].as_u64()!=Some(3){return Err("Only native Vector3 tracks supported".into())}
        let binding=self.object(&t["_binding"],"cc.animation.TrackBinding")?;Self::fields(binding,&["path","proxy"])?;
        if binding.get("proxy").is_some_and(|v|!v.is_null()){return Err("Native track value proxies unsupported".into())}
        let path_obj=self.object(&binding["path"],"cc.animation.TrackPath")?;Self::fields(path_obj,&["_paths"])?;let path=path_obj["_paths"].as_array().ok_or("Missing native path")?;
        let (label,p)=match path.as_slice(){
            [p]=>(String::from("(clip root)"),p),
            [h,p]=>{let h=self.object(h,"cc.animation.HierarchyPath")?;Self::fields(h,&["path"])?;let s=h["path"].as_str().ok_or("Invalid native hierarchy label")?;(if s.is_empty(){"(clip root)".into()}else{s.to_owned()},p)},
            _=>return Err("Only one hierarchy label and direct TRS property supported".into())
        };
        let property=match p.as_str(){Some("position")=>Property::Position,Some("eulerAngles")=>Property::Rotation,Some("scale")=>Property::Scale,_=>return Err("Native property unsupported; quaternion/other properties require dedicated import".into())};
        let channels=t["_channels"].as_array().filter(|a|a.len()==4).ok_or("Expected four native vector channels")?;
        let x=self.channel(&channels[0])?;let y=self.channel(&channels[1])?;let z=self.channel(&channels[2])?;let w=self.channel(&channels[3])?;
        if x.is_empty()||x.len()!=y.len()||x.len()!=z.len()||!w.is_empty(){return Err("Native channels must have matching XYZ keys and empty W".into())}
        let mut keys=vec![];
        for ((a,b),c) in x.into_iter().zip(y).zip(z){if a.0!=b.0||a.0!=c.0||a.2!=b.2||a.2!=c.2{return Err("Asynchronous or differently interpolated axis keys unsupported".into())}keys.push(Key{time:a.0,value:Vec3::new(a.1,b.1,c.1),interpolation:a.2});}
        Ok((label,property,keys))
    }
}
pub fn parse_native(text:&str)->Result<ClipAsset,String>{
    if text.len() as u64>LIMIT{return Err("Native clip exceeds byte budget".into())}
    let json:J=serde_json::from_str(text).map_err(|e|e.to_string())?;
    fn safe(v:&J,depth:usize)->bool{if depth>48{return false}match v{J::Array(a)=>a.iter().all(|v|safe(v,depth+1)),J::Object(o)=>!o.contains_key("__uuid__")&&o.values().all(|v|safe(v,depth+1)),_=>true}}
    if !safe(&json,0){return Err("External native refs or excessive nesting unsupported".into())}
    let native=Native{table:json.as_array()};
    let clip=if let Some(t)=native.table{
        if t.len()>4096{return Err("Native animation object table too large".into())}
        let mut clips=t.iter().filter(|v|v["__type__"]=="cc.AnimationClip");let c=clips.next().ok_or("Missing native AnimationClip")?;if clips.next().is_some(){return Err("Expected one native clip".into())}c
    }else{native.object(&json,"cc.AnimationClip")?};
    Native::fields(clip,&["_name","_objFlags","_native","sample","speed","wrapMode","enableTrsBlending","_duration","_hash","_tracks","_events","_embeddedPlayers","_exoticAnimation","_auxiliaryCurveEntries","_legacyData","_additiveSettings"])?;
    if clip.get("_native").is_some_and(|v|v.as_str()!=Some("")){return Err("Native external payload unsupported".into())}
    if clip.get("speed").is_some_and(|v|v.as_f64()!=Some(1.))||clip.get("enableTrsBlending").is_some_and(|v|v.as_bool()!=Some(false))||!["_events","_embeddedPlayers","_exoticAnimation","_auxiliaryCurveEntries","_legacyData"].iter().all(|k|Native::empty(clip,k)){return Err("Native event, embedded, exotic, legacy or blended clip unsupported".into())}
    if let Some(v)=clip.get("_additiveSettings").filter(|v|!v.is_null()){
        let settings=native.object(v,"cc.AnimationClipAdditiveSettings")?;Native::fields(settings,&["enabled","refClip"])?;
        if settings.get("enabled").is_some_and(|v|v.as_bool()!=Some(false))||settings.get("refClip").is_some_and(|v|!v.is_null()){return Err("Native additive clip unsupported".into())}
    }
    let looping=match clip.get("wrapMode").map(|n|n.as_u64()).unwrap_or(Some(1)){Some(1)=>false,Some(2)=>true,_=>return Err("Only normal or loop native wrap supported".into())};
    let duration=clip["_duration"].as_f64().ok_or("Missing native duration")?;
    let name=clip["_name"].as_str().filter(|s|!s.is_empty()).unwrap_or("Imported Clip").to_owned();
    let mut slots=BTreeMap::new();let mut labels=BTreeMap::new();let mut tracks=vec![];
    for t in clip["_tracks"].as_array().filter(|a|a.len()<=128).ok_or("Missing native track list")?{
        let (label,property,keys)=native.track(t)?;
        let next=NodeId(labels.len() as u64+1);let id=*labels.entry(label.clone()).or_insert(next);slots.insert(id,label);tracks.push(Track{target:id,property,keys});
    }
    let result=ClipAsset{version:1,slots,clip:Clip{name,duration,looping,tracks,markers:vec![]}};result.validate()?;Ok(result)
}

//! Detached managed AudioSource metadata and identity-bound raw PCM packet.
use std::{collections::{BTreeMap,BTreeSet},path::{Path,PathBuf}};
use serde::Serialize;
use crate::{application::build::{BuildControl,BuildSnapshot},domain::{Scene,Value,NodeId,asset::{AssetInfo,runtime_scene_node_uuid,uuid_for_url},audio_mixer::{Mixer,Wav,MAX_WAV,MAX_PACKET,uuid_valid}}};
use super::{asset_identity::plain_path,fs_repos::ProjectPaths,web_compilation::read_plain};
#[derive(Clone,Debug,Serialize,PartialEq)]
pub(super) struct SourceRow{
    pub id:String,pub owner:Option<String>,pub clip:String,pub bus:String,pub volume:f64,pub looping:bool,pub autoplay:bool,
}
#[derive(Clone,Debug,Serialize,PartialEq)]
pub(super) struct Description{pub version:u8,pub mixer:Mixer,pub sources:Vec<SourceRow>}
impl Description{
    fn clips(&self)->BTreeSet<String>{self.sources.iter().map(|s|s.clip.clone()).collect()}
}
pub(super) fn strip(scene:&Scene)->Scene{
    let mut native=scene.clone();let ids=native.nodes().map(|n|n.id).collect::<Vec<NodeId>>();for id in ids{native.node_mut(id).unwrap().components.retain(|c|c.type_id!="cc.AudioSource");}native
}
pub(super) fn present(scene:&Scene)->bool{scene.nodes().any(|n|n.components.iter().any(|c|c.type_id=="cc.AudioSource"))}
pub(super) fn describe(s:&BuildSnapshot,ns:&str)->Result<Option<Description>,String>{
    s.audio_mixer.validate()?;let mut sources=vec![];
    for n in s.scene.nodes(){for c in n.components.iter().filter(|c|c.type_id=="cc.AudioSource"){
        if !c.enabled||!s.scene.active_in_hierarchy(n.id){continue}
        if n.id==s.scene.root{return Err("Managed AudioSource requires a non-root owner".into())}
        if c.props.keys().any(|k|!matches!(k.as_str(),"clip"|"loop"|"playOnAwake"|"volume")){return Err("Unsupported managed AudioSource field".into())}
        let clip=match c.get("clip"){Some(Value::Asset(Some(v))) if uuid_valid(v)=>v.clone(),_=>return Err("Assign a project PCM WAV to enabled AudioSource".into())};
        let flag=|key:&str,default:bool|->Result<bool,String>{match c.get(key){Some(Value::Bool(v))=>Ok(*v),None=>Ok(default),_=>Err(format!("Invalid AudioSource {key}"))}};
        let volume=match c.get("volume"){Some(Value::Float(v))=>*v,None=>1.,_=>return Err("Invalid AudioSource volume".into())};
        if !volume.is_finite()||!(0. ..=1.).contains(&volume){return Err("AudioSource volume 0–1".into())}
        sources.push(SourceRow{id:uuid_for_url(&format!("{ns}#audio:{}",c.id.0)),owner:Some(runtime_scene_node_uuid(ns,n.id)),bus:s.audio_mixer.bus_for(&clip),clip,volume,looping:flag("loop",false)?,autoplay:flag("playOnAwake",true)?});
    }}
    // Explicitly routed assets are also auditionable without changing a scene.
    for (clip,bus) in &s.audio_mixer.routes{sources.push(SourceRow{id:uuid_for_url(&format!("managed-audio-preview:{clip}")),owner:None,clip:clip.clone(),bus:bus.clone(),volume:1.,looping:false,autoplay:false});}
    if sources.is_empty()&&s.audio_mixer.is_default(){return Ok(None)}
    let d=Description{version:1,mixer:s.audio_mixer.clone(),sources};
    if d.sources.len()>32||d.clips().len()>16||d.sources.iter().map(|s|&s.id).collect::<BTreeSet<_>>().len()!=d.sources.len(){return Err("Managed audio source/clip capacity or duplicate".into())}Ok(Some(d))
}
#[derive(Clone)]
pub(super) struct AudioPacket{root:PathBuf,clips:BTreeMap<String,String>}
impl AudioPacket{
    pub(super) fn resolve(snapshot:&BuildSnapshot,root:&Path,assets:&[AssetInfo])->Result<Option<Self>,String>{
        let Some(d)=describe(snapshot,"capture")?else{return Ok(None)};let mut clips=BTreeMap::new();
        for clip in d.clips(){
            let mut matches=assets.iter().filter(|a|a.uuid==clip);let a=matches.next().ok_or("Managed Audio clip missing")?;
            let relative=a.url.strip_prefix("db://assets/").ok_or("Invalid Audio URL")?;
            if matches.next().is_some()||a.is_dir||a.editor_only||a.asset_type!="audio"||a.size>MAX_WAV||!relative.to_ascii_lowercase().ends_with(".wav")||
                relative.split('/').any(|s|s.is_empty()||s.starts_with('.')||s.contains([':', '\\'])||crate::domain::asset::is_editor_folder_name(s)||s.chars().any(char::is_control)){
                return Err("Managed audio requires unique runtime WAV ≤8 MiB".into())
            }
            clips.insert(clip,relative.to_owned());
        }
        Ok(Some(Self{root:root.to_owned(),clips}))
    }
    pub(super) fn packet(&self,snapshot:&BuildSnapshot,control:&BuildControl)->Result<Vec<u8>,String>{
        let d=describe(snapshot,"capture")?.ok_or("Audio snapshot missing")?;
        if !d.clips().iter().eq(self.clips.keys()){return Err("Audio snapshot changed".into())}
        let mut packet=Vec::from(*b"AUV1");packet.extend((self.clips.len() as u16).to_le_bytes());
        for (id,relative) in &self.clips{
            control.checkpoint()?;
            if super::asset_identity::identity_at(&self.root,&format!("db://assets/{relative}"))?!=*id{return Err("Audio asset identity changed".into())}
            let path=plain_path(&ProjectPaths{root:self.root.clone()},&format!("db://assets/{relative}"))?;let bytes=read_plain(&path,MAX_WAV)?;Wav::parse(&bytes)?.managed()?;
            if packet.len()+40+bytes.len()>MAX_PACKET{return Err("Managed audio aggregate >16 MiB".into())}
            packet.extend(id.as_bytes());packet.extend((bytes.len() as u32).to_le_bytes());packet.extend(bytes);
        }Ok(packet)
    }
}

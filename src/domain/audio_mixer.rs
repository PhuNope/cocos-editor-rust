//! Bounded authored mixer graph and exact PCM16 clip parsing.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
pub const MAX_WAV:u64=8*1024*1024;
pub const MAX_PACKET:usize=16*1024*1024;
pub const MASTER:&str="Master";
pub fn id_valid(s:&str)->bool{super::runtime_systems::valid_name(s)}
pub fn uuid_valid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,c)|if [8,13,18,23].contains(&i){c==b'-'}else{c.is_ascii_hexdigit()&&!c.is_ascii_uppercase()})}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Effect{
    LowPass{frequency:f64,q:f64},HighPass{frequency:f64,q:f64},
    Compressor{threshold:f64,ratio:f64,attack:f64,release:f64},
    Delay{seconds:f64,wet:f64},
}
impl Effect{pub fn valid(&self)->bool{
    let range=|v:f64,min:f64,max:f64|v.is_finite()&&(min..=max).contains(&v);
    match *self{
        Self::LowPass{frequency,q}|Self::HighPass{frequency,q}=>range(frequency,20.,20000.)&&range(q,0.1,20.),
        Self::Compressor{threshold,ratio,attack,release}=>range(threshold,-80.,0.)&&range(ratio,1.,20.)&&range(attack,0.,1.)&&range(release,0.,1.),
        Self::Delay{seconds,wet}=>range(seconds,0.01,1.5)&&range(wet,0.,1.),
    }
}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Send{pub target:String,pub gain_db:f64}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bus{
    pub id:String,pub label:String,pub parent:Option<String>,pub gain_db:f64,pub mute:bool,pub solo:bool,pub sends:Vec<Send>,pub effects:Vec<Effect>,
}
impl Bus{pub fn new(id:&str)->Self{Self{id:id.into(),label:id.into(),parent:(id!=MASTER).then(||MASTER.into()),gain_db:0.,mute:false,solo:false,sends:vec![],effects:vec![]}}}
pub fn gain_valid(v:f64)->bool{v.is_finite()&&(-80. ..=12.).contains(&v)}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mixer{pub version:u8,pub buses:Vec<Bus>,pub routes:BTreeMap<String,String>}
impl Default for Mixer{fn default()->Self{Self{version:1,buses:vec![Bus::new(MASTER)],routes:BTreeMap::new()}}}
impl Mixer{
    pub fn is_default(&self)->bool{self==&Self::default()}
    pub fn validate(&self)->Result<(),String>{
        if self.version!=1||self.buses.is_empty()||self.buses.len()>16||self.routes.len()>16{return Err("Mixer capacity/version".into())}
        let mut ids=BTreeSet::new();
        for b in &self.buses{
            if !id_valid(&b.id)||!ids.insert(b.id.as_str())||b.label.is_empty()||b.label.len()>64||b.label.chars().any(char::is_control)||
                !gain_valid(b.gain_db)||b.effects.len()>4||b.effects.iter().any(|e|!e.valid())||b.sends.len()>4{return Err(format!("Invalid mixer bus: {}",b.id))}
        }
        if !ids.contains(MASTER){return Err("Master required".into())}
        for b in &self.buses{
            let mut targets=BTreeSet::new();
            if b.id==MASTER {if b.parent.is_some()||!b.sends.is_empty()||b.solo{return Err("Master cannot route, send or solo".into())}}
            else if let Some(p)=&b.parent{if p==&b.id||!ids.contains(p.as_str()){return Err(format!("Missing/invalid parent: {}",b.id))}targets.insert(p.as_str());}
            else{return Err("Every non-Master bus routes to a parent".into())}
            for s in &b.sends{if !gain_valid(s.gain_db)||s.target==b.id||!ids.contains(s.target.as_str())||!targets.insert(s.target.as_str()){return Err(format!("Invalid or duplicate send: {}",b.id))}}
        }
        fn visit<'a>(m:&'a Mixer,id:&'a str,visiting:&mut BTreeSet<&'a str>,done:&mut BTreeSet<&'a str>)->Result<(),String>{
            if done.contains(id){return Ok(())}if !visiting.insert(id){return Err("Mixer routing/send cycle".into())}
            let b=m.buses.iter().find(|b|b.id==id).ok_or("Unknown bus")?;
            for to in b.parent.iter().map(String::as_str).chain(b.sends.iter().map(|s|s.target.as_str())){visit(m,to,visiting,done)?;}
            visiting.remove(id);done.insert(id);Ok(())
        }
        let mut done=BTreeSet::new();
        for b in &self.buses{visit(self,&b.id,&mut BTreeSet::new(),&mut done)?;}
        for (clip,bus) in &self.routes{if !uuid_valid(clip)||!ids.contains(bus.as_str()){return Err("Missing or invalid clip route".into())}}
        Ok(())
    }
    pub fn bus_for(&self,id:&str)->String{self.routes.get(id).cloned().unwrap_or_else(||MASTER.into())}
    pub fn remove_bus(&mut self,id:&str)->Result<(),String>{
        if id==MASTER||!self.buses.iter().any(|b|b.id==id){return Err("Cannot remove Master or unknown bus".into())}
        self.buses.retain(|b|b.id!=id);
        for b in &mut self.buses{if b.parent.as_deref()==Some(id){b.parent=Some(MASTER.into());}b.sends.retain(|s|s.target!=id);if let Some(p)=&b.parent{b.sends.retain(|s|&s.target!=p);}}
        for bus in self.routes.values_mut(){if bus==id{*bus=MASTER.into();}}self.validate()
    }
}
#[derive(Clone,Debug)]
pub struct Wav<'a>{pub channels:u16,pub rate:u32,pub frames:usize,pub pcm:&'a[u8]}
impl<'a> Wav<'a>{
    pub fn parse(b:&'a[u8])->Result<Self,String>{
        let u16le=|b:&[u8],i:usize|->Result<u16,String>{Ok(u16::from_le_bytes(b.get(i..i+2).ok_or("Truncated WAV")?.try_into().unwrap()))};
        let u32le=|b:&[u8],i:usize|->Result<u32,String>{Ok(u32::from_le_bytes(b.get(i..i+4).ok_or("Truncated WAV")?.try_into().unwrap()))};
        if b.get(..4)!=Some(b"RIFF")||b.get(8..12)!=Some(b"WAVE")||u32le(b,4)? as usize!=b.len().saturating_sub(8){return Err("Expected complete RIFF/WAVE".into())}
        let mut pos=12;let mut fmt=None;let mut pcm=None;
        while pos<b.len(){let tag=b.get(pos..pos+4).ok_or("Truncated WAV chunk")?;let len=u32le(b,pos+4)? as usize;
            let start=pos+8;let end=start.checked_add(len).ok_or("WAV overflow")?;let chunk=b.get(start..end).ok_or("Truncated WAV payload")?;
            match tag{b"fmt "=>{if fmt.replace(chunk).is_some(){return Err("Duplicate WAV format".into())}},b"data"=>{if pcm.replace(chunk).is_some(){return Err("Duplicate WAV data".into())}},_=>{}}
            pos=end.checked_add(len&1).ok_or("WAV offset overflow")?;if pos>b.len(){return Err("Missing WAV pad byte".into())}
        }
        let f=fmt.ok_or("Missing WAV format")?;let pcm=pcm.ok_or("Missing WAV data")?;
        let channels=u16le(f,2)?;let rate=u32le(f,4)?;let align=u16le(f,12)?;
        if u16le(f,0)?!=1||u16le(f,14)?!=16||!(1..=8).contains(&channels)||!(8000..=192000).contains(&rate)||align!=channels*2||u32le(f,8)?!=rate*u32::from(align)||pcm.is_empty()||pcm.len()%usize::from(align)!=0{return Err("Only complete PCM16 WAV, 1–8 channels, 8–192 kHz supported".into())}
        Ok(Self{channels,rate,frames:pcm.len()/usize::from(align),pcm})
    }
    pub fn duration(&self)->f64{self.frames as f64/f64::from(self.rate)}
    pub fn managed(&self)->Result<(),String>{if self.channels>2||self.rate>96000||self.duration()>120.||self.pcm.len()>MAX_WAV as usize{return Err("Managed memory WAV: mono/stereo, ≤96 kHz, ≤120 s and ≤8 MiB".into())}Ok(())}
    pub fn waveform(&self,buckets:usize)->Vec<Vec<[f32;2]>>{
        let buckets=buckets.clamp(1,512);let stride=usize::from(self.channels)*2;
        (0..usize::from(self.channels)).map(|c|(0..buckets).map(|i|{
            let start=(i*self.frames/buckets).min(self.frames-1);let end=((i+1)*self.frames/buckets).max(start+1).min(self.frames);
            let mut lo=1f32;let mut hi=-1f32;for f in start..end{let j=f*stride+c*2;let v=f32::from(i16::from_le_bytes([self.pcm[j],self.pcm[j+1]]))/32768.;lo=lo.min(v);hi=hi.max(v)}[lo,hi]
        }).collect()).collect()
    }
    pub fn trimmed(&self,start:f64,limit:f64)->Result<Vec<u8>,String>{
        self.managed()?;if !start.is_finite()||!limit.is_finite()||start<0.||start>=self.duration()||limit<=0.{return Err("Invalid preview interval".into())}
        let first=((start*f64::from(self.rate)).floor() as usize).min(self.frames-1);let last=first.saturating_add((limit*f64::from(self.rate)).ceil() as usize).min(self.frames);
        let align=self.channels*2;let data=&self.pcm[first*usize::from(align)..last*usize::from(align)];let len=u32::try_from(data.len()).map_err(|_|"WAV overflow")?;
        let mut b=Vec::with_capacity(44+data.len());b.extend(b"RIFF");b.extend((36+len).to_le_bytes());b.extend(b"WAVEfmt ");b.extend(16u32.to_le_bytes());b.extend(1u16.to_le_bytes());b.extend(self.channels.to_le_bytes());b.extend(self.rate.to_le_bytes());b.extend((self.rate*u32::from(align)).to_le_bytes());b.extend(align.to_le_bytes());b.extend(16u16.to_le_bytes());b.extend(b"data");b.extend(len.to_le_bytes());b.extend(data);Ok(b)
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn graph_rejects_parent_send_cycles_and_remaps_delete(){let mut m=Mixer::default();m.buses.push(Bus::new("SFX"));m.buses.push(Bus::new("FX"));
        m.buses[1].sends.push(Send{target:"FX".into(),gain_db:-9.});assert!(m.validate().is_ok());m.buses[2].parent=Some("SFX".into());assert!(m.validate().is_err());
        m.buses[2].parent=Some(MASTER.into());let id="12345678-1234-1234-1234-123456789abc".to_owned();m.routes.insert(id.clone(),"SFX".into());m.remove_bus("SFX").unwrap();assert_eq!(m.routes[&id],MASTER);assert!(m.validate().is_ok());}
    #[test]fn pcm_waveform_and_trim_are_real_samples(){let pcm=[0u8,0,0,64,0,128,255,127];let w=Wav{channels:1,rate:8000,frames:4,pcm:&pcm};
        let bytes=w.trimmed(0.,1.).unwrap();let decoded=Wav::parse(&bytes).unwrap();assert_eq!(decoded.frames,4);assert_eq!(decoded.waveform(2)[0][0],[0.,0.5]);assert_eq!(decoded.waveform(2)[0][1][0],-1.);
        let tail=decoded.trimmed(0.00025,1.).unwrap();assert_eq!(Wav::parse(&tail).unwrap().pcm,&pcm[4..]);let mut bad=bytes;bad[4]=0;assert!(Wav::parse(&bad).is_err());}
}

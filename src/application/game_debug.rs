//! Bounded Game View remote control. Unlike the authored Inspector, this
//! port carries only observations and explicitly typed, scoped operations.
use std::{collections::{BTreeMap,BTreeSet,VecDeque},sync::{Arc,Mutex}};
use serde::{Deserialize,Serialize};
use crate::domain::{NodeId,Scene,Vec3};
use super::{EditorContext,build::BuildSnapshot,managed_game_lifecycle::GameSessionId,commands::{Batch,Command,NodeField,SetNodeField}};

#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq,PartialOrd,Ord)]
#[serde(rename_all="snake_case")]
pub(crate) enum Field{Position,Rotation,Scale,Active}
impl Field{pub fn label(self)->&'static str{match self{Self::Position=>"Position",Self::Rotation=>"Rotation",Self::Scale=>"Scale",Self::Active=>"Active"}}}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq)]
#[serde(untagged)]
pub(crate) enum RemoteValue{Bool(bool),Vec([f64;3])}
impl RemoteValue{
    pub fn valid(self,f:Field)->bool{match (self,f){
        (Self::Bool(_),Field::Active)=>true,
        (Self::Vec(v),f) if f!=Field::Active=>v.into_iter().all(|n|n.is_finite()&&n.abs()<=if f==Field::Rotation{36000.}else{1e5})&&(f!=Field::Scale||v.into_iter().all(|n|n.abs()>=1e-5)),
        _=>false}}
    pub fn display(self)->String{match self{Self::Bool(b)=>b.to_string(),Self::Vec(v)=>format!("{:.3}, {:.3}, {:.3}",v[0],v[1],v[2])}}
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoteNode{
    pub id:String,pub parent:Option<String>,pub name:String,pub authored:bool,pub editable:bool,pub active:bool,
    pub position:[f64;3],pub rotation:[f64;3],pub scale:[f64;3],pub components:Vec<String>,
}
impl RemoteNode{
    pub fn value(&self,f:Field)->RemoteValue{match f{Field::Position=>RemoteValue::Vec(self.position),Field::Rotation=>RemoteValue::Vec(self.rotation),Field::Scale=>RemoteValue::Vec(self.scale),Field::Active=>RemoteValue::Bool(self.active)}}
}
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Metrics{
    pub interval_ms:Option<f64>,pub cpu_ms:Option<f64>,pub update_ms:Option<f64>,pub draw_ms:Option<f64>,pub gpu_ms:Option<f64>,
    pub draws:Option<u64>,pub triangles:Option<u64>,pub instances:Option<u64>,pub buffer_bytes:Option<u64>,pub texture_bytes:Option<u64>,pub heap_bytes:Option<u64>,
    pub trace:Vec<String>,pub trace_truncated:bool,pub sample_frame:u64,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ControlReport{pub target:String,pub kind:crate::domain::runtime_ui::ControlKind,pub enabled:bool,pub focused:bool,pub pressed:bool,pub checked:bool,pub value:u8,pub activations:u64}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct PanelReport{pub target:String,pub offset:f64,pub maximum:f64}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct TextReport{pub target:String,pub kind:crate::domain::runtime_ui::TextKind,pub value:String,pub focused:bool,pub composing:bool,pub submits:u64,pub selection_start:u16,pub selection_end:u16}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ParticleReport{pub target:String,pub alive:u16,pub capacity:u16,pub emitted:u64,pub dropped:u64,pub steps:u64}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct PassReport{
    pub name:String,pub event:String,pub kind:String,pub draws:u64,pub instances:u64,pub reason:String,
    pub filter:u32,pub writer:u32,pub override_mode:u8,pub material_uuid:Option<String>,pub material_pass:Option<u8>,
    pub stencil:String,pub color:String,pub depth:String,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct RenderingReport{pub frame:u64,pub cache_hits:u64,pub cache_misses:u64,pub link_ms:f64,pub passes:Vec<PassReport>}
impl RenderingReport{fn valid(&self,frame:u64)->bool{
    self.frame<=frame&&self.cache_hits<=SAFE&&self.cache_misses<=SAFE&&self.link_ms.is_finite()&&(0. ..=1e6).contains(&self.link_ms)&&self.passes.len()<=144&&self.passes.iter().all(|p|{
        bounded(&p.name,256)&&matches!(p.event.as_str(),"base"|"beforeOpaque"|"afterOpaque"|"beforeTransparent"|"afterTransparent")&&matches!(p.kind.as_str(),"base"|"writer"|"redraw"|"skipped")&&
        p.draws<=p.instances&&p.instances<=32768&&p.override_mode<=3&&p.material_uuid.as_ref().is_none_or(|u|bounded(u,36)&&u.len()==36)&&p.material_pass.is_none_or(|p|p<16)&&
        (p.override_mode==3)==(p.material_uuid.is_some()&&p.material_pass.is_some())&&
        matches!(p.reason.as_str(),"submitted"|"no visible instance"|"no matching Sprite"|"disabled")&&
        matches!(p.stencil.as_str(),"none"|"clear-write-bit0"|"equal-bit0"|"not-equal-bit0")&&matches!(p.color.as_str(),"blend"|"none")&&p.depth=="none"&&
        (p.instances>0)==(p.reason=="submitted")&&(p.kind!="skipped"||p.draws==0)
    })
}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActionReport{pub name:String,pub strength:f64,pub presses:u64,pub releases:u64}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ServiceReport{pub name:String,pub id:String,pub value:i32,pub persistent:bool,pub in_scene:bool}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct NavigationReport{pub width:u8,pub height:u8,pub start:[u8;2],pub goal:[u8;2],pub path:Option<Vec<[u8;2]>>}
impl NavigationReport{
    fn contains(&self,p:[u8;2])->bool{p[0]<self.width&&p[1]<self.height}
    fn valid(&self)->bool{
        if !(1..=32).contains(&self.width)||!(1..=32).contains(&self.height)||!self.contains(self.start)||!self.contains(self.goal){return false}
        self.path.as_ref().is_none_or(|p|!p.is_empty()&&p.len()<=usize::from(self.width)*usize::from(self.height)&&p.first()==Some(&self.start)&&p.last()==Some(&self.goal)&&
            p.iter().all(|c|self.contains(*c))&&p.iter().collect::<BTreeSet<_>>().len()==p.len()&&
            p.windows(2).all(|x|u16::from(x[0][0].abs_diff(x[1][0]))+u16::from(x[0][1].abs_diff(x[1][1]))==1))
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SystemsReport{pub actions:Vec<ActionReport>,pub gamepad:bool,#[serde(default)]pub captured:bool,#[serde(default)]pub text_focused:bool,#[serde(default)]pub hidden:bool,pub services:Vec<ServiceReport>,pub navigation:Option<NavigationReport>}
impl SystemsReport{fn valid(&self)->bool{
    let mut actions=BTreeSet::new();let mut services=BTreeSet::new();let mut ids=BTreeSet::new();
    self.actions.len()<=32&&self.services.len()<=16&&self.actions.iter().all(|a|crate::domain::runtime_systems::valid_name(&a.name)&&actions.insert(a.name.as_str())&&
        a.strength.is_finite()&&(0. ..=1.).contains(&a.strength)&&a.presses<=SAFE&&a.releases<=a.presses&&a.presses-a.releases==u64::from(a.strength>0.))&&
    self.services.iter().all(|s|crate::domain::runtime_systems::valid_name(&s.name)&&services.insert(s.name.as_str())&&!s.id.is_empty()&&bounded(&s.id,128)&&ids.insert(s.id.as_str()))&&
    self.navigation.as_ref().is_none_or(NavigationReport::valid)
}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AudioBusReport{pub id:String,pub gain_db:f64,pub mute:bool,pub solo:bool,pub peak:Option<f64>,pub rms:Option<f64>,#[serde(default)]pub compressor_reduction_db:Vec<f64>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AudioSourceReport{pub id:String,pub clip:String,pub bus:String,pub owner:Option<String>,pub playing:bool,pub looping:bool,pub duration:f64,pub position:f64}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct AudioReport{pub state:String,pub buses:Vec<AudioBusReport>,pub sources:Vec<AudioSourceReport>}
impl AudioReport{fn valid(&self)->bool{
    use crate::domain::audio_mixer::{id_valid,uuid_valid,gain_valid};
    let mut buses=BTreeSet::new();let mut sources=BTreeSet::new();
    matches!(self.state.as_str(),"locked"|"running"|"unavailable")&&self.buses.len()>=1&&self.buses.len()<=16&&self.sources.len()<=32&&
    self.buses.iter().all(|b|id_valid(&b.id)&&buses.insert(b.id.as_str())&&gain_valid(b.gain_db)&&!(b.id=="Master"&&b.solo)&&
        b.peak.is_some()==b.rms.is_some()&&(self.state=="running"||b.peak.is_none())&&
        b.compressor_reduction_db.len()<=4&&(b.peak.is_some()||b.compressor_reduction_db.is_empty())&&b.compressor_reduction_db.iter().all(|v|v.is_finite()&&(-160. ..=0.).contains(v))&&
        b.peak.is_none_or(|v|v.is_finite()&&(0. ..=1e12).contains(&v))&&b.rms.is_none_or(|v|v.is_finite()&&v>=0.&&v<=b.peak.unwrap_or_default()+1e-6))&&buses.contains("Master")&&
    self.sources.iter().all(|s|uuid_valid(&s.id)&&sources.insert(s.id.as_str())&&uuid_valid(&s.clip)&&s.owner.as_ref().is_none_or(|o|uuid_valid(o))&&buses.contains(s.bus.as_str())&&
        s.duration.is_finite()&&s.duration>0.&&s.duration<=120.&&s.position.is_finite()&&(0. ..=s.duration+1e-6).contains(&s.position)&&(self.state=="running"||!s.playing))
}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Report{
    pub version:u8,pub session:String,pub serial:u64,pub ack:u64,pub ok:bool,pub message:String,
    pub paused:bool,pub frame:u64,pub breakpoint:Option<u64>,pub break_hit:Option<u64>,
    pub nodes:Vec<RemoteNode>,pub metrics:Metrics,pub errors:Vec<String>,
    #[serde(default)]pub controls:Vec<ControlReport>,
    #[serde(default)]pub panels:Vec<PanelReport>,
    #[serde(default)]pub texts:Vec<TextReport>,#[serde(default)]pub language:Option<String>,
    #[serde(default)]pub particles:Vec<ParticleReport>,#[serde(default)]pub rendering:Option<RenderingReport>,
    #[serde(default)]pub systems:Option<SystemsReport>,
    #[serde(default)]pub audio:Option<AudioReport>,
}
const SAFE:u64=(1<<53)-1;
fn bounded(s:&str,n:usize)->bool{s.len()<=n&&!s.contains('\0')}
impl Report{
    pub fn valid(&self,session:GameSessionId)->bool{
        if self.version!=1||self.session!=session.get().to_string()||self.serial==0||self.serial>SAFE||self.ack>SAFE||self.frame>SAFE||
            !bounded(&self.message,160)||self.nodes.is_empty()||self.nodes.len()>1024||self.errors.len()>16||
            self.errors.iter().any(|s|!bounded(s,512))||self.breakpoint.is_some_and(|f|f>SAFE)||self.break_hit.is_some_and(|f|f>self.frame)||
            self.metrics.sample_frame>self.frame||self.metrics.trace.len()>128||
            self.metrics.trace.iter().any(|s|!matches!(s.as_str(),"begin_pass"|"end_pass"|"draw"|"submit"|"present"))||
            [self.metrics.interval_ms,self.metrics.cpu_ms,self.metrics.update_ms,self.metrics.draw_ms,self.metrics.gpu_ms].into_iter().flatten().any(|v|!v.is_finite()||v<0.||v>1e6)||
            [self.metrics.draws,self.metrics.triangles,self.metrics.instances,self.metrics.buffer_bytes,self.metrics.texture_bytes,self.metrics.heap_bytes].into_iter().flatten().any(|v|v>SAFE){return false}
        let mut seen=BTreeSet::new();
        for (i,n) in self.nodes.iter().enumerate(){
            let invalid_parent=if i==0{n.parent.is_some()||n.editable}else{n.parent.as_ref().is_none_or(|p|!seen.contains(p.as_str()))};
            if n.id.is_empty()||!bounded(&n.id,128)||!bounded(&n.name,256)||n.components.len()>32||n.components.iter().any(|s|!bounded(s,128))||invalid_parent{return false}
            if !seen.insert(n.id.as_str()){return false}
            if [n.position,n.rotation,n.scale].into_iter().flatten().any(|v|!v.is_finite()||v.abs()>1e6){return false}
        }
        let mut ids=BTreeSet::new();
        if self.controls.len()>64||self.controls.iter().filter(|c|c.focused).count()>1||self.controls.iter().filter(|c|c.pressed).count()>1{return false}
        for c in &self.controls{if !ids.insert(c.target.as_str())||!self.nodes.iter().any(|n|n.id==c.target&&n.authored&&!n.editable)||c.value>100||c.activations>SAFE||(!c.enabled&&(c.focused||c.pressed)){return false}}
        if self.panels.len()>32{return false}
        for p in &self.panels{if !ids.insert(p.target.as_str())||!self.nodes.iter().any(|n|n.id==p.target&&n.authored&&!n.editable)||!p.maximum.is_finite()||!(0. ..=8192.).contains(&p.maximum)||!p.offset.is_finite()||!(0. ..=p.maximum).contains(&p.offset){return false}}
        if self.texts.len()>16||self.language.as_ref().is_some_and(|s|!crate::domain::runtime_ui::language_valid(s))||self.texts.iter().filter(|t|t.focused).count()>1{return false}
        let mut text_ids=BTreeSet::new();
        for t in &self.texts{
            let input=t.kind==crate::domain::runtime_ui::TextKind::Input;
            if !text_ids.insert(t.target.as_str())||!self.nodes.iter().any(|n|n.id==t.target&&n.authored&&!n.editable)||!crate::domain::runtime_ui::text_valid(&t.value,!input,if input{256}else{1024})||t.submits>SAFE||t.selection_start>t.selection_end||usize::from(t.selection_end)>t.value.encode_utf16().count()||(!input&&(t.focused||t.composing)){return false}
        }
        if self.particles.len()>8||self.particles.iter().map(|p|usize::from(p.capacity)).sum::<usize>()>256||self.rendering.as_ref().is_some_and(|r|!r.valid(self.frame)){return false}
        let mut particle_ids=BTreeSet::new();for p in &self.particles{if !particle_ids.insert(p.target.as_str())||!self.nodes.iter().any(|n|n.id==p.target&&n.authored&&!n.editable)||!(1..=64).contains(&p.capacity)||p.alive>p.capacity||p.emitted>SAFE||p.dropped>SAFE||p.steps>SAFE{return false}}
        self.systems.as_ref().is_none_or(SystemsReport::valid)&&self.audio.as_ref().is_none_or(AudioReport::valid)
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(tag="type",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum Operation{
    Pause,Resume,Step,BreakFrame{frame:Option<u64>},
    Set{node:String,field:Field,expected:RemoteValue,value:RemoteValue},
    ServiceSet{name:String,expected:i32,value:i32},
    NavigationQuery{start:[u8;2],goal:[u8;2]},
    AudioPlay{source:String,offset:f64},
    AudioStop{source:String},
    AudioBus{bus:String,gain_db:f64,mute:bool,solo:bool},
}
#[derive(Clone,Debug,Serialize)]
pub(crate) struct Request{pub session:String,pub sequence:u64,pub operation:Operation}
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct Edit{pub node:String,pub field:Field,pub value:RemoteValue}
#[derive(Default)]
struct State{pending:Option<(Request,bool)>,next:u64,report:Option<Arc<Report>>,edits:BTreeMap<(String,Field),Edit>,samples:VecDeque<Metrics>}
#[derive(Clone)]
pub(crate) struct DebugPort{session:GameSessionId,state:Arc<Mutex<State>>,wake:Option<Arc<dyn Fn()+Send+Sync>>}
impl DebugPort{
    pub fn new(session:GameSessionId)->Self{Self{session,state:Arc::default(),wake:None}}
    pub fn with_notify(mut self,w:impl Fn()+Send+Sync+'static)->Self{self.wake=Some(Arc::new(w));self}
    pub fn report(&self)->Option<Arc<Report>>{self.state.lock().ok()?.report.clone()}
    pub fn pending(&self)->bool{self.state.lock().map_or(true,|s|s.pending.is_some())}
    pub fn samples(&self)->Vec<Metrics>{self.state.lock().map(|s|s.samples.iter().cloned().collect()).unwrap_or_default()}
    pub fn edits(&self)->Vec<Edit>{self.state.lock().map(|s|s.edits.values().cloned().collect()).unwrap_or_default()}
    pub fn forget(&self,edits:&[Edit]){if let Ok(mut s)=self.state.lock(){for e in edits{if s.edits.get(&(e.node.clone(),e.field))==Some(e){s.edits.remove(&(e.node.clone(),e.field));}}}}
    pub fn submit(&self,op:Operation)->bool{
        let Ok(mut s)=self.state.lock()else{return false};
        let Some(r)=s.report.as_ref()else{return false};
        if s.pending.is_some(){return false}
        let valid=match &op{
            Operation::Pause=>!r.paused,Operation::Resume|Operation::Step=>r.paused,
            Operation::BreakFrame{frame}=>frame.is_none_or(|n|n>r.frame&&n<=SAFE),
            Operation::ServiceSet{name,expected,..}=>r.paused&&r.systems.as_ref().is_some_and(|s|s.services.iter().any(|v|v.name==*name&&v.value==*expected&&v.persistent)),
            Operation::NavigationQuery{start,goal}=>r.paused&&r.systems.as_ref().and_then(|s|s.navigation.as_ref()).is_some_and(|n|n.contains(*start)&&n.contains(*goal)),
            Operation::AudioPlay{source,offset}=>!r.paused&&r.audio.as_ref().is_some_and(|a|a.state=="running"&&a.sources.iter().any(|s|s.id==*source&&offset.is_finite()&&*offset>=0.&&*offset<s.duration)),
            Operation::AudioStop{source}=>r.audio.as_ref().is_some_and(|a|a.sources.iter().any(|s|s.id==*source&&s.playing)),
            Operation::AudioBus{bus,gain_db,solo,..}=>crate::domain::audio_mixer::gain_valid(*gain_db)&&!(bus=="Master"&&*solo)&&r.audio.as_ref().is_some_and(|a|a.buses.iter().any(|b|b.id==*bus)),
            Operation::Set{node,field,expected,value}=>r.paused&&value.valid(*field)&&expected.valid(*field)&&r.nodes.iter().any(|n|n.id==*node&&n.editable&&n.value(*field)==*expected)
        };
        if !valid||s.next>=SAFE{return false}
        s.next+=1;let sequence=s.next;s.pending=Some((Request{session:self.session.get().to_string(),sequence,operation:op},false));drop(s);
        if let Some(w)=&self.wake{w();}true
    }
    pub fn take_request(&self)->Option<Request>{let mut s=self.state.lock().ok()?;let (r,sent)=s.pending.as_mut()?;if *sent{return None}*sent=true;Some(r.clone())}
    pub fn publish(&self,r:Report)->bool{
        if !r.valid(self.session){return false}
        let Ok(mut s)=self.state.lock()else{return false};
        let old_ack=s.report.as_ref().map_or(0,|old|old.ack);
        if s.report.as_ref().is_some_and(|old|r.serial!=old.serial+1||r.frame<old.frame||r.ack<old.ack){return false}
        if s.report.is_none()&&r.serial!=1{return false}
        if r.ack!=old_ack{
            let Some((req,true))=s.pending.take()else{return false};
            if r.ack!=req.sequence{return false}
            if r.ok&&let Operation::Set{node,field,..}=req.operation{
                let Some(n)=r.nodes.iter().find(|n|n.id==node)else{return false};
                let value=n.value(field);if !value.valid(field){return false}
                s.edits.insert((node.clone(),field),Edit{node,field,value});
            }
        }
        if s.samples.back().is_none_or(|old|old.sample_frame!=r.metrics.sample_frame)&&r.metrics.sample_frame>0{
            if s.samples.len()>=120{s.samples.pop_front();}s.samples.push_back(r.metrics.clone());
        }
        s.report=Some(Arc::new(r));true
    }
}

#[derive(Clone)]
pub(crate) struct DebugSource{
    pub scene:Scene,pub url:Option<String>,pub namespace:String,pub epoch:Option<u64>,
}
impl DebugSource{
    pub fn capture(snapshot:&BuildSnapshot,ctx:&EditorContext,may_apply:bool)->Self{
        Self{scene:snapshot.scene.clone(),url:snapshot.scene_url.clone(),namespace:snapshot.scene_url.clone().unwrap_or_else(||format!("unsaved:{}",snapshot.scene.name)),epoch:may_apply.then(||ctx.scene_document_epoch())}
    }
    pub fn authored_id(&self,id:&str)->Option<NodeId>{self.scene.nodes().find(|n|n.id!=self.scene.root&&crate::domain::asset::runtime_scene_node_uuid(&self.namespace,n.id)==id).map(|n|n.id)}
    pub fn baseline(&self,e:&Edit)->Option<RemoteValue>{let n=self.scene.node(self.authored_id(&e.node)?)?;Some(node_value(n,e.field))}
    pub fn apply(ctx:&mut EditorContext,edits:&[Edit])->Result<usize,String>{
        if edits.is_empty(){return Err("Select runtime changes".into())}
        let source=ctx.debug_source.as_ref().ok_or("No managed Game session")?;
        if source.epoch!=Some(ctx.scene_document_epoch())||source.url!=ctx.scene_url||ctx.prefab_edit_url().is_some(){return Err("Active authored scene differs from launched document".into())}
        let port=ctx.game_debug.as_ref().ok_or("Runtime ended")?.clone();
        if port.pending()||!port.report().is_some_and(|r|r.paused){return Err("Pause and wait for acknowledgement before applying".into())}
        let available=port.edits();
        let mut commands:Vec<Box<dyn Command>>=vec![];let mut applied=vec![];let mut seen=BTreeSet::new();
        for e in edits{
            if !available.contains(e)||!e.value.valid(e.field)||!seen.insert((e.node.clone(),e.field)){return Err("Runtime diff is stale".into())}
            let id=source.authored_id(&e.node).ok_or("Runtime node has no authored identity")?;
            let old=source.scene.node(id).ok_or("No captured node")?;let now=ctx.scene.node(id).ok_or("Authored node removed")?;
            if ctx.editor_subtree_locked(id)||old.parent!=now.parent||node_value(old,e.field)!=node_value(now,e.field){return Err(format!("Authored conflict: {} {}",now.name,e.field.label()))}
            if node_value(now,e.field)!=e.value{
                commands.push(Box::new(SetNodeField::new(id,field_value(e.field,e.value)?)));applied.push((id,e.clone()));
            }
        }
        let count=commands.len();
        if count>0&&!ctx.execute(Box::new(Batch::new("Apply remote runtime values",commands))){return Err("Authored transaction rejected".into())}
        if let Some(source)=&mut ctx.debug_source{for (id,e) in applied{if let Some(n)=source.scene.node_mut(id){match (e.field,e.value){
            (Field::Position,RemoteValue::Vec(v))=>n.position=Vec3::new(v[0],v[1],v[2]),
            (Field::Rotation,RemoteValue::Vec(v))=>n.rotation=Vec3::new(v[0],v[1],v[2]),
            (Field::Scale,RemoteValue::Vec(v))=>n.scale=Vec3::new(v[0],v[1],v[2]),
            (Field::Active,RemoteValue::Bool(v))=>n.active=v,_=>{}
        }}}}
        port.forget(edits);Ok(count)
    }
}
fn node_value(n:&crate::domain::Node,f:Field)->RemoteValue{let v=match f{Field::Position=>n.position,Field::Rotation=>n.rotation,Field::Scale=>n.scale,Field::Active=>return RemoteValue::Bool(n.active)};RemoteValue::Vec([v.x,v.y,v.z])}
fn field_value(f:Field,v:RemoteValue)->Result<NodeField,String>{
    let vec=|v:[f64;3]|Vec3::new(v[0],v[1],v[2]);match(f,v){
        (Field::Position,RemoteValue::Vec(v))=>Ok(NodeField::Position(vec(v))),
        (Field::Rotation,RemoteValue::Vec(v))=>Ok(NodeField::Rotation(vec(v))),
        (Field::Scale,RemoteValue::Vec(v))=>Ok(NodeField::Scale(vec(v))),
        (Field::Active,RemoteValue::Bool(v))=>Ok(NodeField::Active(v)),_=>Err("Invalid typed runtime field".into())}
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::application::managed_game_lifecycle::ManagedGameLifecycle;
    fn report(id:GameSessionId,serial:u64,ack:u64,node:&str,position:[f64;3])->Report{
        Report{version:1,session:id.get().to_string(),serial,ack,ok:true,message:String::new(),paused:true,frame:10,breakpoint:None,break_hit:None,
            nodes:vec![RemoteNode{id:"root".into(),parent:None,name:"Scene".into(),authored:true,editable:false,active:true,position:[0.;3],rotation:[0.;3],scale:[1.;3],components:vec![]},
                RemoteNode{id:node.into(),parent:Some("root".into()),name:"Mesh".into(),authored:true,editable:true,active:true,position,rotation:[0.;3],scale:[1.;3],components:vec!["cc.MeshRenderer".into()]}],
            metrics:Metrics::default(),errors:vec![],controls:vec![],panels:vec![],texts:vec![],language:None,particles:vec![],rendering:None,systems:None,audio:None}
    }
    #[test]fn strict_report_ack_and_runtime_apply_conflict_one_undo(){
        let fixture=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=fixture.open();let before=fixture.bytes();
        let snapshot=ctx.capture_build_snapshot();let source=DebugSource::capture(&snapshot,&ctx,true);let node=NodeId(4);
        let uuid=crate::domain::asset::runtime_scene_node_uuid(&source.namespace,node);
        let start=ctx.scene.node(node).unwrap().position;let old=[start.x,start.y,start.z];
        let target=[start.x+2.,start.y,start.z];
        let id=ManagedGameLifecycle::default().begin().unwrap();let port=DebugPort::new(id);
        ctx.debug_source=Some(source);ctx.game_debug=Some(port.clone());
        let r=report(id,1,0,&uuid,old);assert!(port.publish(r.clone()));
        assert!(!port.publish(r));assert!(port.submit(Operation::Step));assert!(!port.submit(Operation::Resume));
        assert!(matches!(port.take_request().unwrap().operation,Operation::Step));let mut stepped=report(id,2,1,&uuid,old);stepped.frame=11;
        assert!(port.publish(stepped));
        let serial=port.report().unwrap().serial+1;let seq=port.report().unwrap().ack+1;
        assert!(port.submit(Operation::Set{node:uuid.clone(),field:Field::Position,expected:RemoteValue::Vec(old),value:RemoteValue::Vec(target)}));
        assert!(!port.submit(Operation::Resume));let req=port.take_request().unwrap();assert_eq!(req.sequence,seq);
        let mut observed=report(id,serial,seq,&uuid,target);observed.frame=11;assert!(port.publish(observed));
        let edits=port.edits();assert_eq!(edits.len(),1);assert_eq!(ctx.scene.node(node).unwrap().position,start);
        assert!(ctx.execute(Box::new(SetNodeField::new(node,NodeField::Position(Vec3::new(99.,0.,0.))))));
        assert!(DebugSource::apply(&mut ctx,&edits).is_err());ctx.undo();
        assert_eq!(DebugSource::apply(&mut ctx,&edits).unwrap(),1);assert_eq!(ctx.scene.node(node).unwrap().position,Vec3::new(target[0],target[1],target[2]));
        assert!(port.edits().is_empty());fixture.assert_unchanged(&before);ctx.undo();assert_eq!(ctx.scene.node(node).unwrap().position,start);
    }
    #[test]fn startup_scene_is_explicit_and_does_not_switch_current_document(){
        let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();
        let original=ctx.scene.clone();let url=ctx.scene_url.clone();assert!(ctx.game_snapshot(true).is_err());
        let other=Scene::new("Startup");let path=f.root().join("assets/scenes/startup.scene");std::fs::write(path,serde_json::to_vec(&other).unwrap()).unwrap();ctx.refresh_assets();
        ctx.profile.project.game_start_scene=Some(ctx.assets.iter().find(|a|a.url.ends_with("startup.scene")).unwrap().uuid.clone());
        let(s,apply)=ctx.game_snapshot(true).unwrap();assert!(!apply);assert_eq!(s.scene,other);assert_eq!(ctx.scene,original);assert_eq!(ctx.scene_url,url);
        let(s,apply)=ctx.game_snapshot(false).unwrap();assert!(apply);assert_eq!(s.scene,original);
    }
}

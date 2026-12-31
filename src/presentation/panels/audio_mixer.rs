//! Project mixer draft and explicit clip audition; runtime controls are
//! session-local and never overwrite the authored settings.
use egui::{Ui,Color32,Stroke,vec2};
use crate::{application::{Selection,UiRequest,game_debug::Operation},domain::audio_mixer::{Mixer,Bus,Effect,Send,Wav,MAX_WAV,MASTER},extension::api::{Panel,PanelEnv},infrastructure::audio_preview::Audition};
use std::collections::BTreeMap;

struct Clip {id:String,url:String,bytes:Vec<u8>,rate:u32,channels:u16,duration:f64,peaks:Vec<Vec<[f32;2]>>}
#[derive(Default)]
pub struct AudioMixerPanel{
    tab:u8,base:Option<Mixer>,draft:Mixer,clip:Option<Clip>,offset:f64,audition:Audition,status:String,selected:usize,
    live:BTreeMap<String,(f64,bool,bool)>,live_offsets:BTreeMap<String,f64>,session:Option<String>,
}
fn choice(ui:&mut Ui,salt:impl std::fmt::Debug+std::hash::Hash,current:&mut String,ids:&[String]){
    egui::ComboBox::from_id_salt(salt).selected_text(current.as_str()).show_ui(ui,|ui|{for id in ids{ui.selectable_value(current,id.clone(),id);}});
}
fn effect_ui(ui:&mut Ui,e:&mut Effect){
    let mut kind=match e{Effect::LowPass{..}=>0,Effect::HighPass{..}=>1,Effect::Compressor{..}=>2,Effect::Delay{..}=>3};
    let old=kind;
    egui::ComboBox::from_id_salt("effect-kind").selected_text(["Low Pass","High Pass","Compressor","Delay"][kind]).show_ui(ui,|ui|{for (i,l) in ["Low Pass","High Pass","Compressor","Delay"].into_iter().enumerate(){ui.selectable_value(&mut kind,i,l);}});
    if kind!=old{*e=match kind{0=>Effect::LowPass{frequency:1000.,q:0.707},1=>Effect::HighPass{frequency:200.,q:0.707},2=>Effect::Compressor{threshold:-24.,ratio:4.,attack:0.003,release:0.25},_=>Effect::Delay{seconds:0.25,wet:0.25}};}
    match e{
        Effect::LowPass{frequency,q}|Effect::HighPass{frequency,q}=>{
            ui.add(egui::Slider::new(frequency,20. ..=20000.).logarithmic(true).text("Hz"));ui.add(egui::Slider::new(q,0.1..=20.).text("Q"));
        },
        Effect::Compressor{threshold,ratio,attack,release}=>{
            ui.add(egui::Slider::new(threshold,-80. ..=0.).text("Threshold dB"));ui.add(egui::Slider::new(ratio,1. ..=20.).text("Ratio"));
            ui.add(egui::Slider::new(attack,0. ..=1.).text("Attack s"));ui.add(egui::Slider::new(release,0. ..=1.).text("Release s"));
        },
        Effect::Delay{seconds,wet}=>{ui.add(egui::Slider::new(seconds,0.01..=1.5).text("Delay s"));ui.add(egui::Slider::new(wet,0. ..=1.).text("Wet"));}
    }
}
impl AudioMixerPanel {
    fn reload(&mut self,env:&PanelEnv){let m=env.ctx.profile.project.audio_mixer.clone();self.base=Some(m.clone());self.draft=m;self.selected=0;self.status.clear();}
    fn load_clip(&mut self,env:&PanelEnv)->Result<(),String>{
        self.audition.stop();
        let Selection::Asset(url)=env.ctx.selection.current()else{return Err("Select a WAV in Assets".into())};
        let entries=env.ctx.assets_repo().scan()?;let a=entries.iter().find(|a|&a.url==url).ok_or("Audio asset missing")?;
        if a.asset_type!="audio"||a.is_dir||!a.url.to_ascii_lowercase().ends_with(".wav"){return Err("Select a PCM WAV; MP3 and OGG preview not yet supported".into())}
        let bytes=env.ctx.assets_repo().read_resource_bytes(&a.url,MAX_WAV)?;
        let (rate,channels,duration,peaks)={let w=Wav::parse(&bytes)?;(w.rate,w.channels,w.duration(),w.waveform(320))};
        self.clip=Some(Clip{id:a.uuid.clone(),url:a.url.clone(),bytes,rate,channels,duration,peaks});self.offset=0.;self.status.clear();Ok(())
    }
    fn clip_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv,busy:bool){
        if ui.button("Load selected WAV from Assets").clicked(){if let Err(e)=self.load_clip(env){self.status=e;}}
        if ui.button("Import / Reimport Queue").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("asset-import".into()));}
        let Some(c)=&self.clip else{ui.label("Select a PCM16 WAV in Assets and load. No sound is played automatically.");return};
        ui.label(&c.url);ui.label(format!("{} Hz · {} channels · {:.3} s · {} bytes",c.rate,c.channels,c.duration,c.bytes.len()));
        let (rect,r)=ui.allocate_exact_size(vec2(ui.available_width().max(220.),(c.channels.min(8) as f32*42.).max(90.)),egui::Sense::click());
        if r.clicked(){if let Some(pos)=r.interact_pointer_pos(){self.offset=(((pos.x-rect.min.x)/rect.width()).clamp(0.,0.999) as f64)*c.duration;}}
        let painter=ui.painter_at(rect);painter.rect_filled(rect,4.,Color32::from_rgb(20,31,46));
        let height=rect.height()/c.channels as f32;
        for (i,ch) in c.peaks.iter().enumerate(){
            let y=rect.top()+(i as f32+0.5)*height;
            painter.hline(rect.x_range(),y,Stroke::new(0.5,Color32::from_rgb(48,71,89)));
            for (j,p) in ch.iter().enumerate(){
                let x=rect.left()+(j as f32+0.5)*rect.width()/ch.len() as f32;
                painter.line_segment([egui::pos2(x,y-p[0]*height*0.46),egui::pos2(x,y-p[1]*height*0.46)],Stroke::new(1.,Color32::from_rgb(94,211,188)));
            }
        }
        painter.vline(rect.left()+rect.width()*(self.offset/c.duration) as f32,rect.y_range(),Stroke::new(1.5,Color32::LIGHT_YELLOW));
        let max=(c.duration-1./f64::from(c.rate)).max(0.);
        ui.add(egui::Slider::new(&mut self.offset,0. ..=max).text("Start s"));
        let supported=Wav::parse(&c.bytes).and_then(|w|w.managed()).is_ok();
        ui.horizontal(|ui|{
            if ui.add_enabled(!busy&&supported,egui::Button::new("▶ Audition (≤30 s)")).clicked(){if let Err(e)=self.audition.play(&c.bytes,self.offset){self.status=e;}}
            if ui.add_enabled(self.audition.playing(),egui::Button::new("Stop")).clicked(){self.audition.stop();}
            if self.audition.playing(){ui.label("Windows audition playing");}
        });
        if !supported{ui.colored_label(Color32::YELLOW,"Metadata only: managed playback requires mono/stereo PCM16 ≤96 kHz, ≤120 seconds, ≤8 MiB.");}
        ui.weak("Memory clip policy. Streaming/MP3/OGG and 3D spatial audio not qualified.");
        let ids=self.draft.buses.iter().map(|b|b.id.clone()).collect::<Vec<_>>();
        let mut bus=self.draft.bus_for(&c.id);
        ui.horizontal(|ui|{ui.label("Route clip →");choice(ui,"route",&mut bus,&ids);if ui.add_enabled(!busy&&supported,egui::Button::new("Add / Update route")).clicked(){self.draft.routes.insert(c.id.clone(),bus.clone());}if ui.button("Remove route").clicked(){self.draft.routes.remove(&c.id);}});
        ui.label("Create cc.AudioSource with this Clip, Loop, Play On Awake and Volume in Inspector. Explicit asset route selects bus; unassigned → Master.");
    }
    fn graph_ui(&mut self,ui:&mut Ui){
        let ids=self.draft.buses.iter().map(|b|b.id.clone()).collect::<Vec<_>>();
        ui.horizontal_wrapped(|ui|{
            for (i,b) in self.draft.buses.iter().enumerate(){if ui.selectable_label(self.selected==i,&b.label).clicked(){self.selected=i;}}
            if self.draft.buses.len()<16&&ui.button("+ Bus").clicked(){
                let n=(1..=17).find(|n|!ids.contains(&format!("Bus{n}"))).unwrap_or(17);self.draft.buses.push(Bus::new(&format!("Bus{n}")));self.selected=self.draft.buses.len()-1;
            }
        });
        ui.separator();ui.label("Signal flow (solid output, post-fader sends)");
        for b in &self.draft.buses{ui.horizontal_wrapped(|ui|{
            ui.strong(&b.label);ui.label(format!("→ {}",b.parent.as_deref().unwrap_or("Audio device")));
            for send in &b.sends{ui.weak(format!("⇢ {} ({:.1} dB)",send.target,send.gain_db));}
        });}
        if self.draft.buses.is_empty(){ui.label("Invalid empty mixer; Reload.");return}
        self.selected=self.selected.min(self.draft.buses.len()-1);
        let b=&mut self.draft.buses[self.selected];let id=b.id.clone();
        ui.horizontal(|ui|{ui.strong(&id);ui.label("Label");ui.text_edit_singleline(&mut b.label);});
        ui.add(egui::Slider::new(&mut b.gain_db,-80. ..=12.).text("Gain dB"));ui.horizontal(|ui|{ui.checkbox(&mut b.mute,"Mute");ui.add_enabled_ui(id!=MASTER,|ui|{ui.checkbox(&mut b.solo,"Solo");});});
        let choices=ids.into_iter().filter(|s|s!=&id).collect::<Vec<_>>();
        if id!=MASTER{
            if let Some(parent)=&mut b.parent{ui.horizontal(|ui|{ui.label("Output →");choice(ui,"output",parent,&choices);});}
            let mut remove=None;
            for (i,s) in b.sends.iter_mut().enumerate(){ui.push_id(("send",i),|ui|{ui.horizontal(|ui|{ui.label("Post fader send");choice(ui,"target",&mut s.target,&choices);ui.add(egui::DragValue::new(&mut s.gain_db).range(-80. ..=12.).suffix(" dB"));if ui.button("×").clicked(){remove=Some(i);}});});}
            if let Some(i)=remove{b.sends.remove(i);}
            if b.sends.len()<4&&ui.button("Add send").clicked(){if let Some(to)=choices.iter().find(|s|Some(*s)!=b.parent.as_ref()&&!b.sends.iter().any(|v|&v.target==*s)){b.sends.push(Send{target:to.clone(),gain_db:-12.});}}
        }else{ui.label("Master output → audio device");}
        ui.separator();ui.strong("Ordered effects");
        let mut edit=None;let len=b.effects.len();
        for (i,e) in b.effects.iter_mut().enumerate(){ui.push_id(("effect",i),|ui|{ui.group(|ui|{
            ui.horizontal(|ui|{ui.label(format!("#{}",i+1));if ui.add_enabled(i>0,egui::Button::new("↑")).clicked(){edit=Some((i,Some(i-1)));}if ui.add_enabled(i+1<len,egui::Button::new("↓")).clicked(){edit=Some((i,Some(i+1)));}if ui.button("Delete").clicked(){edit=Some((i,None));}});
            effect_ui(ui,e);
        });});}
        if let Some((i,j))=edit{if let Some(j)=j{b.effects.swap(i,j);}else{b.effects.remove(i);}}
        if b.effects.len()<4&&ui.button("Add effect").clicked(){b.effects.push(Effect::LowPass{frequency:1000.,q:0.707});}
        if id!=MASTER&&ui.button("Delete bus (reroute children/clips to Master)").clicked(){if let Err(e)=self.draft.remove_bus(&id){self.status=e;}self.selected=0;}
        ui.separator();ui.strong("Clip routes");
        let mut remove_route=None;for (clip,bus) in &mut self.draft.routes{ui.push_id(clip.as_str(),|ui|{ui.horizontal(|ui|{ui.label(clip.as_str());let ids=self.draft.buses.iter().map(|b|b.id.clone()).collect::<Vec<_>>();choice(ui,"bus",bus,&ids);if ui.button("×").clicked(){remove_route=Some(clip.clone());}});});}
        if let Some(r)=remove_route{self.draft.routes.remove(&r);}
    }
    fn runtime(&mut self,ui:&mut Ui,env:&PanelEnv){
        let Some(port)=&env.ctx.game_debug else{ui.label("F5/F6 Play; click visible Game View to unlock native audio.");return};
        let Some(report)=port.report()else{ui.label("Waiting for Game report");return};
        let Some(a)=&report.audio else{ui.label("No managed audio sources/mixer in launched snapshot");return};
        if self.session.as_ref()!=Some(&report.session){self.session=Some(report.session.clone());self.live.clear();self.live_offsets.clear();}
        ui.label(format!("AudioContext: {} · real post-fader analyser, mono downmix",a.state));ui.weak("Runtime only. Pause or Step stops playback; Resume requires explicit Play.");
        let ready=!port.pending();
        for b in &a.buses{
            ui.group(|ui|{
                ui.strong(&b.id);let sample=|v:Option<f64>|v.map_or_else(||"Unavailable".into(),|n|format!("{:.3}",n));
                ui.horizontal(|ui|{ui.label("Peak");ui.add(egui::ProgressBar::new(b.peak.unwrap_or(0.).min(1.) as f32).text(sample(b.peak)));});
                ui.horizontal(|ui|{ui.label("RMS");ui.add(egui::ProgressBar::new(b.rms.unwrap_or(0.).min(1.) as f32).text(sample(b.rms)));});
                for (i,db) in b.compressor_reduction_db.iter().enumerate(){ui.label(format!("Compressor {} gain reduction: {:.1} dB",i+1,db));}
                let draft=self.live.entry(b.id.clone()).or_insert((b.gain_db,b.mute,b.solo));
                ui.add(egui::Slider::new(&mut draft.0,-80. ..=12.).text("Gain dB"));ui.horizontal(|ui|{ui.checkbox(&mut draft.1,"Mute");ui.add_enabled_ui(b.id!=MASTER,|ui|{ui.checkbox(&mut draft.2,"Solo");});});
                if ui.add_enabled(ready,egui::Button::new("Apply live")).clicked(){port.submit(Operation::AudioBus{bus:b.id.clone(),gain_db:draft.0,mute:draft.1,solo:draft.2});}
            });
        }
        ui.strong("Runtime sources and auditions");
        for s in &a.sources{
            ui.push_id(s.id.as_str(),|ui|{
                let label=env.ctx.assets.iter().find(|x|x.uuid==s.clip).map_or(s.clip.as_str(),|x|x.name.as_str());
                ui.label(format!("{} → {} · {} / {:.2} s",label,s.bus,if s.owner.is_some(){"Scene source"}else{"Audition"},s.duration));
                let offset=self.live_offsets.entry(s.id.clone()).or_insert(0.);ui.add(egui::Slider::new(offset,0. ..=(s.duration-0.001).max(0.)).text("Start s"));
                ui.horizontal(|ui|{
                    if ui.add_enabled(ready&&!report.paused&&a.state=="running",egui::Button::new("▶ Play")).clicked(){port.submit(Operation::AudioPlay{source:s.id.clone(),offset:*offset});}
                    if ui.add_enabled(ready&&s.playing,egui::Button::new("Stop")).clicked(){port.submit(Operation::AudioStop{source:s.id.clone()});}
                    ui.label(format!("{:.2} / {:.2} s",s.position,s.duration));
                });
            });
        }
    }
}
impl Panel for AudioMixerPanel{
    fn on_hidden(&mut self){self.audition.stop();}
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if self.base.is_none(){self.reload(env);}
        let busy=env.ctx.runtime_reserved()||env.ctx.build_busy()||env.ctx.playing||env.ctx.packages_busy();
        if busy||!ui.input(|s|s.focused){self.audition.stop();}self.audition.tick();if self.audition.playing(){ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));}
        ui.heading("Audio Mixer · GD14");
        ui.horizontal(|ui|{for (i,l) in ["Clip Preview","Bus Graph","Runtime Mixer"].into_iter().enumerate(){if ui.selectable_label(self.tab==i as u8,l).clicked(){if self.tab!=i as u8{self.audition.stop();}self.tab=i as u8;}}});
        egui::ScrollArea::vertical().show(ui,|ui|{
            match self.tab{0=>self.clip_ui(ui,env,busy),1=>{ui.add_enabled_ui(!busy,|ui|self.graph_ui(ui));},_=>self.runtime(ui,env)}
            if self.tab!=2{
                let valid=self.draft.validate();if let Err(e)=&valid{ui.colored_label(Color32::LIGHT_RED,e);}
                ui.horizontal(|ui|{
                    if ui.add_enabled(!busy&&valid.is_ok(),egui::Button::new("Apply project mixer")).clicked(){match env.ctx.save_audio_mixer(self.base.as_ref().unwrap(),self.draft.clone()){Ok(())=>{self.reload(env);self.status="Saved; applies next Play".into()},Err(e)=>self.status=e}}
                    if ui.button("Reload / Cancel draft").clicked(){self.reload(env);}
                });
            }
            if !self.status.is_empty(){ui.label(&self.status);}
        });
    }
}

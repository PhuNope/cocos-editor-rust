//! Managed Game remote tools. Selection stays separate from authored hierarchy.
use std::collections::{BTreeMap,BTreeSet};
use egui::{Color32,Ui,Stroke,pos2};
use crate::{application::game_debug::{DebugSource,Field,Operation,RemoteValue,Metrics,RenderingReport},extension::api::{Panel,PanelEnv}};

#[derive(Default)]
pub struct RemoteInspectorPanel{
    session:String,selected:Option<String>,search:String,enabled:bool,field:Option<Field>,draft:Option<RemoteValue>,dirty:bool,
    checked:BTreeSet<(String,Field)>,status:Option<String>,
}
impl Panel for RemoteInspectorPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;ui.heading("Remote Inspector");
        let Some(port)=ctx.game_debug.clone()else{self.session.clear();self.selected=None;self.enabled=false;self.checked.clear();ui.weak("Launch managed Game via F5/F6.");return};
        let Some(report)=port.report()else{ui.spinner();return};
        if self.session!=report.session{self.session=report.session.clone();self.selected=None;self.enabled=false;self.field=None;self.draft=None;self.dirty=false;self.checked.clear();self.status=None;}
        ui.label(format!("Live hierarchy · {} nodes · Director #{}",report.nodes.len(),report.frame));
        ui.weak("Remote selection does not change authored selection. Camera-critical nodes are read-only.");
        ui.horizontal(|ui|{ui.label("Search");ui.text_edit_singleline(&mut self.search);});
        let search=self.search.to_lowercase();
        let mut depths=BTreeMap::<&str,usize>::new();
        egui::ScrollArea::vertical().id_salt("remote-tree").max_height(220.).show(ui,|ui|{
            for n in &report.nodes{
                let depth=n.parent.as_ref().and_then(|p|depths.get(p.as_str()).copied()).map_or(0,|d|d+1);depths.insert(&n.id,depth);
                if !search.is_empty()&&!n.name.to_lowercase().contains(&search)&&!n.id.to_lowercase().contains(&search)&&!n.components.iter().any(|c|c.to_lowercase().contains(&search)){continue}
                ui.horizontal(|ui|{
                    ui.add_space(12.*depth.min(16) as f32);
                    if ui.selectable_label(self.selected.as_deref()==Some(n.id.as_str()),format!("{} {}{}",if n.active{"●"}else{"○"},n.name,if n.authored{""}else{" [runtime]"})).clicked(){
                        self.selected=Some(n.id.clone());self.field=None;self.draft=None;self.dirty=false;
                    }
                });
            }
        });
        if let Some(n)=report.nodes.iter().find(|n|Some(n.id.as_str())==self.selected.as_deref()){
            ui.separator();ui.strong(&n.name);ui.monospace(&n.id);
            for field in [Field::Position,Field::Rotation,Field::Scale,Field::Active]{ui.label(format!("{}: {}",field.label(),n.value(field).display()));}
            ui.label(format!("Components: {}",n.components.join(", ")));
            if let Some(c)=report.controls.iter().find(|c|c.target==n.id){
                ui.separator();ui.strong("Managed UI Control (runtime only)");
                ui.label(format!("{:?} · {} · {}{}",c.kind,if c.enabled{"Enabled"}else{"Disabled"},if c.focused{"Focused"}else{"Unfocused"},if c.pressed{" · Pressed"}else{""}));
                ui.label(format!("Checked: {} · Value: {}% · Activations: {}",c.checked,c.value,c.activations));
            }
            if let Some(p)=report.panels.iter().find(|p|p.target==n.id){ui.separator();ui.strong("Managed Scroll Panel (runtime only)");ui.label(format!("Offset Y: {:.1} / {:.1}",p.offset,p.maximum));}
            if let Some(p)=report.particles.iter().find(|p|p.target==n.id){ui.separator();ui.strong("CPU Sprite Particles (runtime only)");ui.label(format!("Alive {}/{} · Emitted {} · Dropped {} · Fixed steps {}",p.alive,p.capacity,p.emitted,p.dropped,p.steps));}
            if let Some(t)=report.texts.iter().find(|t|t.target==n.id){ui.separator();ui.strong("Managed Text (runtime only)");ui.label(format!("{:?} · {}",t.kind,if t.focused{"Focused"}else{"Unfocused"}));ui.label(&t.value);ui.label(format!("Locale: {} · Submits: {}",report.language.as_deref().unwrap_or("en"),t.submits));}
            ui.checkbox(&mut self.enabled,"Enable scoped runtime edits (paused only; Step to redraw)");
            let editable=self.enabled&&report.paused&&n.editable&&!port.pending();
            if self.enabled&&!n.editable{ui.weak("Read-only: root or Camera-critical ancestor.");}
            ui.add_enabled_ui(editable,|ui|{
                let mut field=self.field.unwrap_or(Field::Position);
                ui.horizontal(|ui|for f in [Field::Position,Field::Rotation,Field::Scale,Field::Active]{ui.selectable_value(&mut field,f,f.label());});
                if self.field!=Some(field)||!self.dirty{self.field=Some(field);self.draft=Some(n.value(field));self.dirty=false;}
                if let Some(v)=&mut self.draft{match v{
                    RemoteValue::Bool(b)=>{self.dirty|=ui.checkbox(b,"Active").changed();},
                    RemoteValue::Vec(v)=>{ui.horizontal(|ui|{for (i,x) in v.iter_mut().enumerate(){ui.label(["X","Y","Z"][i]);self.dirty|=ui.add(egui::DragValue::new(x).speed(0.1)).changed();}});}
                }}
                if let Some(value)=self.draft{
                    if ui.add_enabled(self.dirty&&value.valid(field)&&value!=n.value(field),egui::Button::new("Set runtime value")).clicked(){
                        if port.submit(Operation::Set{node:n.id.clone(),field,expected:n.value(field),value}){self.dirty=false;self.status=None;}
                    }
                }
            });
        }
        if port.pending(){ui.spinner();ui.weak("Waiting for native acknowledgement");}
        if !report.ok{ui.colored_label(Color32::YELLOW,&report.message);}
        ui.separator();ui.strong("Apply runtime changes to authored scene");
        let edits=port.edits();
        self.checked.retain(|(id,f)|edits.iter().any(|e|e.node==*id&&e.field==*f));
        if edits.is_empty(){ui.weak("No explicitly edited runtime values.");}
        for e in &edits{
            let baseline=ctx.debug_source.as_ref().and_then(|s|s.baseline(e));
            let current=ctx.debug_source.as_ref().and_then(|s|s.authored_id(&e.node)).and_then(|id|ctx.scene.node(id)).map(|n|match e.field{
                Field::Position=>RemoteValue::Vec([n.position.x,n.position.y,n.position.z]),
                Field::Rotation=>RemoteValue::Vec([n.rotation.x,n.rotation.y,n.rotation.z]),
                Field::Scale=>RemoteValue::Vec([n.scale.x,n.scale.y,n.scale.z]),
                Field::Active=>RemoteValue::Bool(n.active),
            });
            let same_doc=ctx.debug_source.as_ref().is_some_and(|s|s.epoch==Some(ctx.scene_document_epoch())&&s.url==ctx.scene_url);
            let conflict=!same_doc||baseline.is_none()||baseline!=current;
            let key=(e.node.clone(),e.field);let mut checked=self.checked.contains(&key);
            let name=report.nodes.iter().find(|n|n.id==e.node).map_or(e.node.as_str(),|n|n.name.as_str());
            let label=format!("{name} {}: {} → {}{}",e.field.label(),baseline.map_or("runtime only".into(),|v|v.display()),e.value.display(),if conflict{" [conflict]"}else{""});
            if conflict{self.checked.remove(&key);checked=false;}
            if ui.add_enabled(!conflict,egui::Checkbox::new(&mut checked,label)).changed(){if checked{self.checked.insert(key);}else{self.checked.remove(&key);}}
        }
        let selected=edits.into_iter().filter(|e|self.checked.contains(&(e.node.clone(),e.field))).collect::<Vec<_>>();
        if ui.add_enabled(self.enabled&&report.paused&&!port.pending()&&!selected.is_empty(),egui::Button::new("Apply selected (one Undo; no Save)")).clicked(){
            self.status=Some(match DebugSource::apply(ctx,&selected){Ok(n)=>{self.checked.clear();format!("Applied {n} authored fields. Save Scene is separate.")},Err(e)=>e});
        }
        if let Some(s)=&self.status{ui.label(s);}
    }
}

#[derive(Default)]
pub struct GameProfilerPanel{session:String,break_frame:u64,trace:bool,frozen:Option<RenderingReport>,selected_pass:usize}
fn time(v:Option<f64>)->String{v.map_or("Unavailable".into(),|n|format!("{n:.2} ms"))}
fn count(v:Option<u64>)->String{v.map_or("Unavailable".into(),|n|n.to_string())}
fn memory(v:Option<u64>)->String{v.map_or("Unavailable".into(),|n|format!("{:.2} MiB",n as f64/1048576.))}
fn chart(ui:&mut Ui,samples:&[Metrics]){
    let (rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width().max(20.),110.),egui::Sense::hover());
    let p=ui.painter().with_clip_rect(rect);p.rect_filled(rect,4.,Color32::from_rgb(15,23,35));
    let max=samples.iter().flat_map(|s|[s.cpu_ms,s.draw_ms,s.gpu_ms]).flatten().fold(16.7f64,f64::max)*1.15;
    let series=[(Color32::from_rgb(101,194,255),0),(Color32::from_rgb(255,191,94),1),(Color32::from_rgb(125,228,157),2)];
    for (c,k) in series{let mut prev=None;for (i,m) in samples.iter().enumerate(){
        let v=[m.cpu_ms,m.draw_ms,m.gpu_ms][k];
        if let Some(v)=v{
            let q=pos2(rect.left()+rect.width()*i as f32/(samples.len().saturating_sub(1).max(1) as f32),rect.bottom()-rect.height()*(v/max) as f32);
            if let Some(p0)=prev{p.line_segment([p0,q],Stroke::new(1.5,c));}prev=Some(q);
        }else{prev=None}
    }}
    ui.weak("CPU frame (blue) · CPU draw submission (amber) · GPU elapsed (green), sampled frames");
}
impl Panel for GameProfilerPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.heading("Native Profiler / Frame Debugger");
        let Some(port)=env.ctx.game_debug.clone()else{self.session.clear();ui.weak("Launch managed Game via F5/F6.");return};
        let Some(r)=port.report()else{ui.spinner();return};
        if self.session!=r.session{self.session=r.session.clone();self.break_frame=r.frame.saturating_add(60);self.trace=false;self.frozen=None;self.selected_pass=0;}
        let m=&r.metrics;ui.label(format!("Director #{} · {} · sample #{}",r.frame,if r.paused{"Paused"}else{"Running"},m.sample_frame));
        egui::Grid::new("game-native-metrics").striped(true).show(ui,|ui|{
            for (label,value) in [("FPS (observed)",m.interval_ms.filter(|n|*n>0.).map_or("Unavailable".into(),|n|format!("{:.1}",1000./n))),
                ("CPU frame",time(m.cpu_ms)),("CPU update",time(m.update_ms)),("CPU render submission",time(m.draw_ms)),("GPU elapsed (timer)",time(m.gpu_ms)),
                ("Draw calls",count(m.draws)),("Triangles",count(m.triangles)),("Instances",count(m.instances)),
                ("GFX buffer",memory(m.buffer_bytes)),("GFX texture",memory(m.texture_bytes)),("JS heap (Chromium)",memory(m.heap_bytes))]{
                ui.label(label);ui.monospace(value);ui.end_row();
            }
        });
        chart(ui,&port.samples());
        ui.horizontal_wrapped(|ui|{
            ui.label("Frame breakpoint");
            ui.add(egui::DragValue::new(&mut self.break_frame).range(1..=(1u64<<53)-1));
            if ui.add_enabled(!port.pending()&&self.break_frame>r.frame,egui::Button::new("Break")).clicked(){port.submit(Operation::BreakFrame{frame:Some(self.break_frame)});}
            if ui.add_enabled(!port.pending()&&r.breakpoint.is_some(),egui::Button::new("Clear")).clicked(){port.submit(Operation::BreakFrame{frame:None});}
            if let Some(f)=r.breakpoint{ui.label(format!("Armed #{f}"));}
            if let Some(f)=r.break_hit{ui.colored_label(Color32::LIGHT_GREEN,format!("Hit #{f}"));}
        });
        ui.weak("Frame breakpoints observe actual Director frames; script breakpoints are not supported by the managed static profile.");
        ui.checkbox(&mut self.trace,"Frame debugger · native render command trace");
        if self.trace{
            if m.trace.is_empty(){ui.weak("No observed commands for this sample.");}
            egui::ScrollArea::vertical().id_salt("game-frame-trace").max_height(220.).show(ui,|ui|{
                for (i,op) in m.trace.iter().enumerate(){ui.monospace(format!("{:03} {op}",i+1));}
                if m.trace_truncated{ui.weak("Trace limited to 128 operations.");}
            });
        }
        ui.separator();ui.strong("Managed V2 Render Pass Debugger · actual submissions");
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(r.rendering.is_some(),egui::Button::new("Freeze render report")).clicked(){self.frozen=r.rendering.clone();self.selected_pass=0;}
            if ui.add_enabled(self.frozen.is_some(),egui::Button::new("Resume live report")).clicked(){self.frozen=None;self.selected_pass=0;}
            if let Some(report)=self.frozen.as_ref().or(r.rendering.as_ref()){if ui.button("Copy report JSON").clicked(){if let Ok(s)=serde_json::to_string_pretty(report){ui.ctx().copy_text(s);}}}
        });
        if let Some(report)=self.frozen.as_ref().or(r.rendering.as_ref()){
            ui.label(format!("{} frame #{} · Sprite program cache {} hits / {} misses · compile+link {:.2} ms (session)",if self.frozen.is_some(){"Frozen"}else{"Live"},report.frame,report.cache_hits,report.cache_misses,report.link_ms));
            ui.weak("Managed WebGL2 submissions only; device-wide native metrics remain above. Depth disabled for Sprite pass.");
            self.selected_pass=self.selected_pass.min(report.passes.len().saturating_sub(1));
            egui::ScrollArea::vertical().id_salt("managed-v2-passes").max_height(180.).show(ui,|ui|{
                for (i,p) in report.passes.iter().enumerate(){if ui.selectable_label(i==self.selected_pass,format!("{:02} {} · {} / {} · {} draws / {} quads",i+1,p.name,p.event,p.kind,p.draws,p.instances)).clicked(){self.selected_pass=i;}}
            });
            if let Some(p)=report.passes.get(self.selected_pass){
                ui.label(format!("Reason: {} · layer filter 0x{:08X} · writer mask 0x{:08X}",p.reason,p.filter,p.writer));
                ui.label(format!("Color: {} · Depth: {} · Stencil: {}",p.color,p.depth,p.stencil));
                ui.label(format!("Override mode: {} · Material: {} · Pass {}",p.override_mode,p.material_uuid.as_deref().unwrap_or("none"),p.material_pass.map_or("-".into(),|n|n.to_string())));
            }
        }else{ui.weak("No managed Sprite pass report for this scene.");}
        if !r.particles.is_empty(){ui.separator();ui.strong("CPU Particle counters");for p in &r.particles{ui.label(format!("{}: {}/{} alive, {} emitted, {} dropped, {} steps",p.target,p.alive,p.capacity,p.emitted,p.dropped,p.steps));}}
        ui.separator();ui.strong("Runtime errors (bounded)");
        if r.errors.is_empty(){ui.weak("No observed page runtime errors.");}
        for e in &r.errors{ui.colored_label(Color32::LIGHT_RED,e);}
        if !r.ok{ui.colored_label(Color32::YELLOW,&r.message);}
    }
}

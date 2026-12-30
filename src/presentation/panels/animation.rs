//! Timeline edits only a detached draft, never scrub the authored scene.
use crate::{application::animation,domain::{animation::{Animation,Clip,Track,Key,Property,Interpolation,Marker,Transition},Vec2,Vec3},extension::api::{Panel,PanelEnv}};
use egui::{Ui,Color32,Stroke,pos2,vec2};

#[derive(Default)]
pub struct AnimationPanel {
    epoch:Option<u64>, base:Animation, draft:Animation, clip:usize, cursor:f64,
    playing:bool, track:usize, key:usize, status:String, name:String, parameter:String,
    marker:String, auto_key:bool, record_value:Vec3,
    clip_import:Option<animation::ClipImport>, bindings:std::collections::BTreeMap<crate::domain::NodeId,crate::domain::NodeId>, import_name:String, asset_name:String, asset_search:String,
}
impl AnimationPanel {
    fn reload(&mut self,env:&PanelEnv){
        self.epoch=Some(env.ctx.scene_document_epoch()); self.base=env.ctx.scene.animation.clone();self.draft=self.base.clone();
        self.clip=0;self.cursor=0.;self.track=0;self.key=0;self.playing=false;self.clip_import=None;self.bindings.clear();
    }
    fn resources(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        egui::CollapsingHeader::new("Reusable clips / explicit retarget").default_open(true).show(ui,|ui|{
            if let Some(clip)=self.draft.clips.get(self.clip){
                ui.horizontal(|ui|{ui.label("New asset filename");ui.text_edit_singleline(&mut self.asset_name);
                    if ui.button("Save selected clip asset").clicked(){self.status=match animation::save_clip(env.ctx,clip,&self.asset_name){Ok(url)=>format!("Saved {url}; scene unchanged"),Err(e)=>e};}});
            }
            if let crate::application::Selection::Asset(url)=env.ctx.selection.current(){
                let selected=env.ctx.assets.iter().find(|a|&a.url==url&&!a.editor_only&&matches!(a.asset_type.as_str(),"animation"|"animation-clip")).map(|a|(a.url.clone(),a.uuid.clone()));
                if let Some((url,uuid))=selected && ui.button("Preview selected asset").clicked(){
                    match animation::load_clip(env.ctx,&url,&uuid){Ok(p)=>{self.import_name=p.source.clip.name.clone();self.clip_import=Some(p);self.bindings.clear();self.status="Bind each source slot explicitly".into();},Err(e)=>self.status=e}
                }
            }
            ui.horizontal(|ui|{ui.label("Find .animclip / native .anim");ui.text_edit_singleline(&mut self.asset_search);});
            let filter=self.asset_search.to_lowercase();
            let assets:Vec<_>=env.ctx.assets.iter().filter(|a|!a.is_dir&&!a.editor_only&&matches!(a.asset_type.as_str(),"animation"|"animation-clip")&&a.url.to_lowercase().contains(&filter)).map(|a|(a.url.clone(),a.uuid.clone())).collect();
            egui::ScrollArea::vertical().id_salt("clip_asset_list").max_height(130.).show(ui,|ui|{
                for (url,uuid) in assets{if ui.selectable_label(self.clip_import.as_ref().is_some_and(|p|p.url==url),&url).clicked(){
                    match animation::load_clip(env.ctx,&url,&uuid){Ok(p)=>{self.import_name=p.source.clip.name.clone();self.clip_import=Some(p);self.bindings.clear();self.status="Bind each source slot explicitly".into();},Err(e)=>{self.clip_import=None;self.status=e;}}
                }}
            });
            if let Some(review)=self.clip_import.as_ref(){
                ui.label(format!("{} · {:.2}s · {} tracks",review.url,review.source.clip.duration,review.source.clip.tracks.len()));
                ui.horizontal(|ui|{ui.label("Imported clip name");ui.text_edit_singleline(&mut self.import_name);});
                for (&slot,label) in &review.source.slots {
                    ui.horizontal(|ui|{
                        ui.label(label);
                        let selected=self.bindings.get(&slot).and_then(|id|env.ctx.scene.node(*id)).map(|n|format!("{} #{}",n.name,n.id.0)).unwrap_or_else(||"Choose target".into());
                        egui::ComboBox::from_id_salt(("clip-bind",slot.0)).selected_text(selected).show_ui(ui,|ui|{
                            for n in env.ctx.scene.nodes().filter(|n|n.id!=env.ctx.scene.root&&n.prefab.is_none()&&!env.ctx.editor_node_locked(n.id)){
                                if ui.selectable_label(self.bindings.get(&slot)==Some(&n.id),format!("{} #{}",n.name,n.id.0)).clicked(){self.bindings.insert(slot,n.id);}
                            }
                        });
                    });
                }
                if ui.button("Copy bound clip into draft").clicked(){
                    match animation::bind_clip(env.ctx,review,&self.bindings,&self.import_name,&self.draft){
                        Ok(next)=>{self.draft=next;self.clip=self.draft.clips.len()-1;self.cursor=0.;self.track=0;self.key=0;self.playing=false;self.status="Copied clip; Apply then Save Scene".into();},
                        Err(e)=>self.status=e,
                    }
                }
            }
        });
    }
    fn preview(ui:&mut Ui,draft:&Animation,scene:&crate::domain::Scene,c:&Clip,t:f64){
        let Ok(pose)=draft.preview(scene,&c.name,t)else{ui.label("Invalid or missing targets; fix draft to preview.");return};
        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width().max(80.),130.),egui::Sense::hover());let p=ui.painter_at(r);
        p.rect_filled(r,4.,Color32::from_gray(22));let ids:std::collections::BTreeSet<_>=c.tracks.iter().map(|t|t.target).collect();
        let points:Vec<_>=ids.iter().map(|&id|(id,scene.world_affine(id).apply(Vec2::default()),pose.world_affine(id).apply(Vec2::default()))).collect();
        let span=points.iter().flat_map(|(_,a,b)|[a.x.abs(),a.y.abs(),b.x.abs(),b.y.abs()]).fold(1.,f64::max);
        let scale=(f64::from(r.width().min(r.height()))*0.38/span) as f32;
        let project=|v:Vec2|r.center()+vec2(v.x as f32*scale,-v.y as f32*scale);
        for (id,original,sampled) in points {let a=project(original);let b=project(sampled);p.line_segment([a,b],Stroke::new(1.,Color32::GRAY));p.circle_stroke(a,5.,Stroke::new(1.,Color32::GRAY));p.circle_filled(b,4.,Color32::LIGHT_BLUE);
            if let Some(n)=pose.node(id){p.text(b+vec2(6.,-5.),egui::Align2::LEFT_CENTER,&n.name,egui::FontId::proportional(11.),Color32::WHITE);}}
        p.text(r.left_top()+vec2(6.,6.),egui::Align2::LEFT_TOP,"Detached XY pose • blue = sampled",egui::FontId::proportional(11.),Color32::LIGHT_GRAY);
    }
    fn timeline(ui:&mut Ui,c:&Clip,cursor:&mut f64,track:&mut usize,key:&mut usize){
        let width=ui.available_width().max(120.);let height=(c.tracks.len().max(1) as f32*21.+23.).min(300.);
        let (r,response)=ui.allocate_exact_size(vec2(width,height),egui::Sense::click_and_drag());let p=ui.painter_at(r);p.rect_filled(r,3.,Color32::from_gray(28));
        let left=r.left()+90.;let span=(r.right()-left-8.).max(1.);let dur=c.duration.max(0.01);
        let x=|t:f64|left+(t/dur).clamp(0.,1.) as f32*span;
        for i in 0..=10{let t=dur*i as f64/10.;let xx=x(t);p.line_segment([pos2(xx,r.top()+16.),pos2(xx,r.bottom())],Stroke::new(1.,Color32::from_gray(48)));p.text(pos2(xx,r.top()+2.),egui::Align2::CENTER_TOP,format!("{t:.1}"),egui::FontId::proportional(10.),Color32::GRAY);}
        for (i,t) in c.tracks.iter().enumerate(){let y=r.top()+25.+i as f32*21.;if y>r.bottom(){break}p.text(pos2(r.left()+3.,y),egui::Align2::LEFT_CENTER,format!("#{} {:?}",t.target.0,t.property),egui::FontId::proportional(10.),Color32::LIGHT_GRAY);
            for (j,k) in t.keys.iter().enumerate(){p.circle_filled(pos2(x(k.time),y),if i==*track&&j==*key{5.}else{3.},if i==*track&&j==*key{Color32::YELLOW}else{Color32::LIGHT_BLUE});}}
        for m in &c.markers{p.circle_filled(pos2(x(m.time),r.top()+12.),3.,Color32::LIGHT_GREEN);}
        p.line_segment([pos2(x(*cursor),r.top()),pos2(x(*cursor),r.bottom())],Stroke::new(1.5,Color32::LIGHT_RED));
        if (response.clicked()||response.dragged())&&let Some(pt)=response.interact_pointer_pos(){
            *cursor=(f64::from((pt.x-left)/span).clamp(0.,1.)*dur*60.).round()/60.;*cursor=cursor.min(dur);
            if response.clicked()&&pt.y>=r.top()+15.{let i=((pt.y-r.top()-15.)/21.) as usize;if let Some(t)=c.tracks.get(i){*track=i;if let Some((j,k))=t.keys.iter().enumerate().min_by(|(_,a),(_,b)|(a.time-*cursor).abs().total_cmp(&(b.time-*cursor).abs())){if (x(k.time)-pt.x).abs()<9.{*key=j;*cursor=k.time;}}}}
        }
    }
    fn curves(ui:&mut Ui,t:&Track,duration:f64){
        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width().max(100.),95.),egui::Sense::hover());let p=ui.painter_at(r);p.rect_filled(r,3.,Color32::from_gray(23));
        let max=t.keys.iter().flat_map(|k|[k.value.x.abs(),k.value.y.abs(),k.value.z.abs()]).fold(1.,f64::max);
        for (axis,color) in [Color32::LIGHT_RED,Color32::LIGHT_GREEN,Color32::LIGHT_BLUE].into_iter().enumerate(){let points=(0..=100).filter_map(|i|{let v=t.sample(duration*i as f64/100.)?;let v=[v.x,v.y,v.z][axis];Some(pos2(r.left()+r.width()*i as f32/100.,r.center().y-(v/max) as f32*r.height()*0.44))}).collect::<Vec<_>>();if points.len()>1{p.add(egui::Shape::line(points,Stroke::new(1.5,color)));}}
    }
}
impl Panel for AnimationPanel {
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if self.epoch!=Some(env.ctx.scene_document_epoch())||self.base!=env.ctx.scene.animation {self.reload(env);}
        ui.heading("Animation");
        if env.ctx.prefab_edit_url().is_some(){ui.label("Exit Prefab Stage to edit scene animation.");return}
        if env.ctx.asset_identity_busy(){self.playing=false;ui.label("Stop runtime/build before editing.");return}
        ui.horizontal(|ui|{
            if ui.add_enabled(self.base!=self.draft,egui::Button::new("Apply animation (Undo)")).clicked(){
                match animation::apply(env.ctx,self.epoch.unwrap_or_default(),&self.base,self.draft.clone()){Ok(())=>{self.base=self.draft.clone();self.status="Applied; Save Scene to persist".into();},Err(e)=>self.status=e}
            }
            if ui.button("Discard / Reset preview").clicked(){self.reload(env);}
            ui.label(&self.status);
        });
        egui::ScrollArea::vertical().id_salt("animation-timeline").show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{for (i,c) in self.draft.clips.iter().enumerate(){if ui.selectable_label(self.clip==i,&c.name).clicked(){self.clip=i;self.cursor=0.;self.track=0;self.key=0;self.playing=false;}}});
            ui.horizontal(|ui|{ui.text_edit_singleline(&mut self.name);if ui.button("Add clip").clicked(){let name=self.name.trim().to_owned();if !name.is_empty()&&!self.draft.clips.iter().any(|c|c.name==name){self.draft.clips.push(Clip{name:name.clone(),duration:2.,looping:true,tracks:vec![],markers:vec![]});if self.draft.start.is_empty(){self.draft.start=name;}self.clip=self.draft.clips.len()-1;self.cursor=0.;self.track=0;self.key=0;}}});
            self.resources(ui,env);
            if self.clip>=self.draft.clips.len(){return}
            if ui.button("Delete selected clip").clicked(){let name=self.draft.clips.remove(self.clip).name;self.draft.transitions.retain(|t|t.from!=name&&t.to!=name);if self.draft.start==name{self.draft.start=self.draft.clips.first().map_or(String::new(),|c|c.name.clone())}self.clip=0;self.cursor=0.;self.playing=false;return}
            let name=self.draft.clips[self.clip].name.clone();
            if ui.radio(self.draft.start==name,"Start clip").clicked(){self.draft.start=name.clone();}
            {
                let c=&mut self.draft.clips[self.clip];
                ui.horizontal(|ui|{ui.label("Duration (s)");ui.add(egui::DragValue::new(&mut c.duration).range(0.01..=600.).speed(0.05));ui.checkbox(&mut c.looping,"Loop");if ui.button(if self.playing{"Pause preview"}else{"Play preview"}).clicked(){self.playing=!self.playing}if ui.button("Reset").clicked(){self.cursor=0.;self.playing=false;}});
                if self.playing {self.cursor+=f64::from(ui.input(|i|i.stable_dt)).min(0.1);if self.cursor>=c.duration{if c.looping{self.cursor%=c.duration.max(0.01)}else{self.cursor=c.duration;self.playing=false;}}ui.ctx().request_repaint();}
                self.cursor=self.cursor.clamp(0.,c.duration.max(0.01));
                ui.add(egui::Slider::new(&mut self.cursor,0.0..=c.duration.max(0.01)).text("Playhead (s)"));
                Self::timeline(ui,c,&mut self.cursor,&mut self.track,&mut self.key);
                ui.horizontal_wrapped(|ui|{ui.label("Capture selected node(s) at playhead:");for property in Property::ALL {if ui.button(format!("{property:?}")).clicked(){for &id in env.ctx.selection.nodes(){if id==env.ctx.scene.root||env.ctx.editor_node_locked(id){continue}if let Some(node)=env.ctx.scene.node(id){let k=Key{time:self.cursor,value:property.get(node),interpolation:Interpolation::Linear};if let Some(t)=c.tracks.iter_mut().find(|t|t.target==id&&t.property==property){t.record(k);}else{c.tracks.push(Track{target:id,property,keys:vec![k]});}}}}}});
                ui.horizontal_wrapped(|ui|{for (i,t) in c.tracks.iter().enumerate(){if ui.selectable_label(self.track==i,format!("#{} {:?}",t.target.0,t.property)).clicked(){self.track=i;self.key=0;}}});
                if self.track<c.tracks.len(){
                    if ui.button("Remove track").clicked(){c.tracks.remove(self.track);self.track=0;self.key=0;}else{
                        let t=&mut c.tracks[self.track];
                        ui.checkbox(&mut self.auto_key,"Auto-key timeline value");
                        if ui.button("Sample value at cursor").clicked(){self.record_value=t.sample(self.cursor).unwrap_or_default();}
                        let mut value_changed=false;
                        ui.horizontal(|ui|{for (l,v) in [("X",&mut self.record_value.x),("Y",&mut self.record_value.y),("Z",&mut self.record_value.z)]{ui.label(l);value_changed|=ui.add(egui::DragValue::new(v).speed(0.1)).changed();}if ui.button("Set key at cursor").clicked(){t.record(Key{time:self.cursor,value:self.record_value,interpolation:Interpolation::Linear});}});
                        if value_changed&&self.auto_key{t.record(Key{time:self.cursor,value:self.record_value,interpolation:Interpolation::Linear});}
                        ui.horizontal_wrapped(|ui|{for (i,k) in t.keys.iter().enumerate(){if ui.selectable_label(self.key==i,format!("{:.2}s",k.time)).clicked(){self.key=i;self.cursor=k.time;self.record_value=k.value;}}});
                        let mut delete=false;let mut move_to=None;
                        if let Some(k)=t.keys.get_mut(self.key){ui.horizontal(|ui|{for mode in [Interpolation::Step,Interpolation::Linear,Interpolation::Smooth]{if ui.selectable_label(k.interpolation==mode,format!("{mode:?}")).clicked(){k.interpolation=mode;}}delete=ui.button("Delete key").clicked();if ui.button("Move key to cursor").clicked(){move_to=Some(Key{time:self.cursor,..k.clone()});}});}
                        if delete&&t.keys.len()>1{t.keys.remove(self.key);self.key=0;}
                        if let Some(k)=move_to{if !t.keys.iter().enumerate().any(|(i,x)|i!=self.key&&x.time==k.time){t.keys.remove(self.key);t.record(k);self.key=t.keys.iter().position(|k|k.time==self.cursor).unwrap_or(0);}}
                        Self::curves(ui,t,c.duration);
                    }
                }
                ui.horizontal(|ui|{ui.label("Event name");ui.text_edit_singleline(&mut self.marker);if ui.button("Add event at cursor").clicked(){c.markers.push(Marker{time:self.cursor,name:self.marker.trim().into()});c.markers.sort_by(|a,b|a.time.total_cmp(&b.time));}});
                let mut remove=None;for (i,m) in c.markers.iter_mut().enumerate(){ui.horizontal(|ui|{ui.label(format!("{:.2}s",m.time));ui.text_edit_singleline(&mut m.name);if ui.small_button("Remove event").clicked(){remove=Some(i);}});}if let Some(i)=remove{c.markers.remove(i);}
            }
            Self::preview(ui,&self.draft,&env.ctx.scene,&self.draft.clips[self.clip],self.cursor);
            ui.separator();ui.strong("State machine / transition graph");
            ui.horizontal(|ui|{ui.text_edit_singleline(&mut self.parameter);if ui.button("Add numeric parameter").clicked(){self.draft.parameters.entry(self.parameter.trim().into()).or_insert(0.);}});
            for (name,val) in &mut self.draft.parameters{ui.horizontal(|ui|{ui.label(name);ui.add(egui::DragValue::new(val).speed(0.1));});}
            let names:Vec<_>=self.draft.clips.iter().map(|c|c.name.clone()).collect();let parameters:Vec<_>=self.draft.parameters.keys().cloned().collect();
            if names.len()>1&&ui.button("Add transition from selected clip").clicked(){let to=names.iter().find(|n|**n!=name).cloned().unwrap_or_default();self.draft.transitions.push(Transition{from:name.clone(),to,exit_time:self.draft.clips[self.clip].duration,blend:0.2,parameter:String::new(),threshold:0.});}
            let mut remove=None;
            for (i,t) in self.draft.transitions.iter_mut().enumerate(){ui.push_id(i,|ui|{ui.horizontal_wrapped(|ui|{ui.label(&t.from);ui.label("→");egui::ComboBox::from_id_salt("to").selected_text(&t.to).show_ui(ui,|ui|{for n in &names{if n!=&t.from{ui.selectable_value(&mut t.to,n.clone(),n);}}});ui.label("Exit s");ui.add(egui::DragValue::new(&mut t.exit_time).speed(0.05));ui.label("Blend s");ui.add(egui::DragValue::new(&mut t.blend).speed(0.05).range(0.0..=10.));egui::ComboBox::from_id_salt("parameter").selected_text(if t.parameter.is_empty(){"Always"}else{&t.parameter}).show_ui(ui,|ui|{ui.selectable_value(&mut t.parameter,String::new(),"Always");for n in &parameters{ui.selectable_value(&mut t.parameter,n.clone(),n);}});ui.label("≥");ui.add(egui::DragValue::new(&mut t.threshold));if ui.small_button("Remove").clicked(){remove=Some(i);}});});}
            if let Some(i)=remove{self.draft.transitions.remove(i);}
            if let Err(e)=self.draft.validate_targets(&env.ctx.scene){ui.colored_label(Color32::LIGHT_RED,e);}
            ui.label("Events are runtime notifications. Native Vector3 clip import supports explicit slots; audio, quaternion and skinned skeletal clips are not qualified.");
        });
    }
}

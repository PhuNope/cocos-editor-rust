//! Detached project and user binding drafts; no implicit writes on Play.
use egui::{Ui,Color32,Stroke,StrokeKind,vec2};
use crate::{application::UiRequest,domain::runtime_systems::{self as model,Action,Config,Grid,Overrides,Service},extension::api::{Panel,PanelEnv}};

#[derive(Default)]
pub struct RuntimeSystemsPanel {tab:u8,base:Option<Config>,draft:Config,local_base:Overrides,local:Overrides,status:String,live_values:std::collections::BTreeMap<String,i32>,live_start:[u8;2],live_goal:[u8;2],physics_pair:[usize;2]}
fn binding_row(ui:&mut Ui,id:impl std::hash::Hash+std::fmt::Debug,bindings:&mut Vec<String>){
    let items=model::binding_options();let mut remove=None;
    for (i,b) in bindings.iter_mut().enumerate(){
        ui.push_id((&id,i),|ui|{ui.horizontal(|ui|{
            egui::ComboBox::from_id_salt("binding").selected_text(b.as_str()).show_ui(ui,|ui|{for item in &items{ui.selectable_value(b,item.clone(),item);}});
            if ui.button("×").clicked(){remove=Some(i)}
        });});
    }
    if let Some(i)=remove{bindings.remove(i);}
    if bindings.len()<4&&ui.button("Add binding").clicked(){bindings.push("Space".into());}
}
impl RuntimeSystemsPanel {
    fn reload(&mut self,env:&PanelEnv){
        let c=env.ctx.profile.project.runtime_systems.clone();self.base=Some(c.clone());self.draft=c;self.local_base=env.ctx.action_overrides.clone();self.local=self.local_base.clone();self.status.clear();
    }
    fn actions(&mut self,ui:&mut Ui){
        ui.label("Authored defaults · Keyboard and browser Gamepad. One physical binding belongs to one action.");
        let mut remove=None;
        for (i,a) in self.draft.actions.iter_mut().enumerate(){
            ui.push_id(i,|ui|{ui.group(|ui|{
                ui.horizontal(|ui|{ui.label("Action");ui.text_edit_singleline(&mut a.name);if ui.button("Delete").clicked(){remove=Some(i);}});
                ui.add(egui::Slider::new(&mut a.dead_zone,0.0..=0.95).text("Dead zone"));
                binding_row(ui,("action",i),&mut a.bindings);
            });});
        }
        if let Some(i)=remove{self.draft.actions.remove(i);}
        if self.draft.actions.len()<32&&ui.button("Add action").clicked(){let n=(1..=33).find(|n|!self.draft.actions.iter().any(|a|a.name==format!("Action{n}"))).unwrap_or(33);self.draft.actions.push(Action{name:format!("Action{n}"),dead_zone:0.2,bindings:vec!["Space".into()]});}
    }
    fn overrides(&mut self,ui:&mut Ui,env:&PanelEnv){
        ui.label("Local rebinds only. The authored project settings are never rewritten by this tab.");
        for (i,a) in env.ctx.profile.project.runtime_systems.actions.iter().enumerate(){
            ui.push_id(("override",i),|ui|{
                let mut enabled=self.local.contains_key(&a.name);
                if ui.checkbox(&mut enabled,format!("Override {}",a.name)).changed(){if enabled{self.local.insert(a.name.clone(),a.bindings.clone());}else{self.local.remove(&a.name);}}
                if let Some(values)=self.local.get_mut(&a.name){binding_row(ui,("local",i),values);}
                else{ui.label(a.bindings.join(", "));}
            });
        }
        // Stale names may be removed explicitly instead of silently applying changed IDs.
        self.local.retain(|name,_|env.ctx.profile.project.runtime_systems.actions.iter().any(|a|&a.name==name));
        if ui.button("Reset all to project defaults").clicked(){self.local.clear();}
    }
    fn services(&mut self,ui:&mut Ui){
        ui.label("Ordered built-in state roots (Director persistent nodes). No arbitrary script or prefab execution.");
        let mut change=None;
        let len=self.draft.services.len();
        for (i,s) in self.draft.services.iter_mut().enumerate(){
            ui.push_id(("service",i),|ui|{ui.horizontal(|ui|{
                ui.label(format!("{}",i+1));ui.text_edit_singleline(&mut s.name);ui.add(egui::DragValue::new(&mut s.initial).prefix("Initial "));
                if ui.add_enabled(i>0,egui::Button::new("↑")).clicked(){change=Some((i,Some(i-1)));}
                if ui.add_enabled(i+1<len,egui::Button::new("↓")).clicked(){change=Some((i,Some(i+1)));}
                if ui.button("×").clicked(){change=Some((i,None));}
            });});
        }
        if let Some((i,m))=change{if let Some(j)=m{self.draft.services.swap(i,j);}else{self.draft.services.remove(i);}}
        if len<16&&ui.button("Add startup service").clicked(){let n=(1..=17).find(|n|!self.draft.services.iter().any(|s|s.name==format!("Service{n}"))).unwrap_or(17);self.draft.services.push(Service{name:format!("Service{n}"),initial:0});}
        ui.label("Runtime API: director.getSystem('managed-editor-systems-v1').service(name). Read/write integer state.");
    }
    fn navigation(&mut self,ui:&mut Ui,env:&PanelEnv){
        let mut enabled=self.draft.navigation.is_some();
        if ui.checkbox(&mut enabled,"Enable 2D navigation grid").changed(){self.draft.navigation=enabled.then(Grid::default);}
        let Some(g)=self.draft.navigation.as_mut()else{return};
        if !(1..=32).contains(&g.width)||!(1..=32).contains(&g.height){
            ui.label("Invalid grid dimensions. Reset draft to recover.");
            if ui.button("Reset grid").clicked(){*g=Grid::default();}return
        }
        ui.label("Click a cell to toggle blocked. World origin (0,0), +Y up. Apply saves the explicit 4-neighbour grid; not a 3D navmesh.");
        ui.horizontal(|ui|{
            if ui.button("Bake selected static boxes").clicked(){match g.bake_static_boxes(&env.ctx.scene,env.ctx.selection.nodes()){Ok(n)=>self.status=format!("Added {n} obstacle cells to draft; Apply to save"),Err(e)=>self.status=e}}
            if ui.button("Clear obstacles").clicked(){g.blocked.clear();}
        });
        ui.weak("Box bake is additive and snapshots selected root axis-aligned BoxCollider2D bounds. Re-bake after edits.");
        let (mut w,mut h)=(g.width,g.height);
        ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut w).range(1..=32).prefix("W "));ui.add(egui::DragValue::new(&mut h).range(1..=32).prefix("H "));ui.add(egui::DragValue::new(&mut g.cell_size).range(1..=1024).prefix("Cell "));});
        if (w,h)!=(g.width,g.height){g.resize(w,h);}
        ui.horizontal(|ui|{ui.label("Start");ui.add(egui::DragValue::new(&mut g.start[0]).range(0..=w-1));ui.add(egui::DragValue::new(&mut g.start[1]).range(0..=h-1));ui.label("Goal");ui.add(egui::DragValue::new(&mut g.goal[0]).range(0..=w-1));ui.add(egui::DragValue::new(&mut g.goal[1]).range(0..=h-1));});
        let route=g.path(g.start,g.goal);let side=(ui.available_width()/f32::from(w)).clamp(9.,32.);
        let (area,response)=ui.allocate_exact_size(vec2(side*f32::from(w),side*f32::from(h)),egui::Sense::click());
        if response.clicked(){if let Some(pos)=response.interact_pointer_pos(){let x=((pos.x-area.min.x)/side).floor().max(0.) as u8;let row=((pos.y-area.min.y)/side).floor().max(0.) as u8;if row<h{g.toggle([x,h-1-row]);}}}
        let painter=ui.painter_at(area);
        for y in 0..h{for x in 0..w{let p=[x,y];let rect=egui::Rect::from_min_size(area.min+vec2(f32::from(x)*side,f32::from(h-1-y)*side),vec2(side,side));
            let blocked=g.blocked.binary_search(&g.index(p)).is_ok();
            let color=if blocked{Color32::from_rgb(120,57,63)}else if p==g.start{Color32::from_rgb(65,175,123)}else if p==g.goal{Color32::from_rgb(238,172,64)}else if route.as_ref().is_some_and(|r|r.contains(&p)){Color32::from_rgb(57,133,181)}else{Color32::from_rgb(37,49,63)};
            painter.rect_filled(rect,0.,color);painter.rect_stroke(rect,0.,Stroke::new(1.,Color32::from_rgb(23,30,41)),StrokeKind::Inside);
        }}
        ui.label(route.map_or_else(||"No path".into(),|r|format!("Shortest route: {} edges",r.len().saturating_sub(1))));
    }
}
impl Panel for RuntimeSystemsPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if self.base.is_none(){self.reload(env);}
        ui.heading("Runtime Systems · GD13");
        ui.label("Managed Windows Game View (F5/F6). Production export, general script services and 3D navmesh not enabled.");
        ui.horizontal_wrapped(|ui|{for (n,label) in ["Input Actions","User Rebinds","Startup Services","Navigation","Physics"].into_iter().enumerate(){ui.selectable_value(&mut self.tab,n as u8,label);}});
        let busy=env.ctx.runtime_reserved()||env.ctx.build_busy()||env.ctx.playing||env.ctx.packages_busy();
        egui::ScrollArea::vertical().show(ui,|ui|{
            ui.add_enabled_ui(!busy,|ui|match self.tab{0=>self.actions(ui),1=>self.overrides(ui,env),2=>self.services(ui),3=>self.navigation(ui,env),_=>{
                ui.label("Existing real Box2D backend, collision bit matrix, group authoring and Physics Preview. Not rendering layers.");
                for (label,panel) in [("Collision matrix","physics-matrix"),("Group names","physics-group-names"),("Physics Debugger","physics-debugger")]{if ui.button(label).clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel(panel.into()));}}
                ui.label("Use Physics Preview in the toolbar for the current authored physics scene.");
                if let Ok(Some(backend))=&env.ctx.physics_backend{
                    ui.label(format!("Backend: {}",backend.descriptor.label));
                    if let Some(matrix)=&backend.collision_matrix{
                        ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut self.physics_pair[0]).range(0..=31).prefix("Group bit A "));ui.add(egui::DragValue::new(&mut self.physics_pair[1]).range(0..=31).prefix("Group bit B "));});
                        let [a,b]=self.physics_pair;ui.label(match matrix.allows_pair(a,b){Some(true)=>"Mutual pair allowed",Some(false)=>"Pair blocked",None=>"Undeclared group"});
                        ui.weak("Matrix only: actual contact also depends on shapes and body types. Inspect the real solver in Physics Preview.");
                    }
                }
            }});
            if self.tab!=4{
                let result=if self.tab==1{env.ctx.profile.project.runtime_systems.effective(&self.local).map(|_|())}else{self.draft.effective(&env.ctx.action_overrides).map(|_|())};
                if let Err(e)=&result{ui.colored_label(Color32::LIGHT_RED,e);}
                ui.horizontal(|ui|{
                    if ui.add_enabled(!busy&&result.is_ok(),egui::Button::new(if self.tab==1{"Apply local rebinds"}else{"Apply project / Bake"})).clicked(){
                        let r=if self.tab==1{env.ctx.save_action_overrides(&self.local_base,self.local.clone())}else{env.ctx.save_runtime_systems(self.base.as_ref().unwrap(),self.draft.clone())};
                        match r{Ok(())=>{self.reload(env);self.status="Saved; applies on next Play".into()},Err(e)=>self.status=e}
                    }
                    if ui.button("Reload / Discard drafts").clicked(){self.reload(env);}
                });
            }
            if !self.status.is_empty(){ui.label(&self.status);}
            if let Some(report)=env.ctx.game_debug.as_ref().and_then(|p|p.report()).and_then(|r|r.systems.clone()){
                ui.separator();ui.heading("Live managed runtime");
                for a in report.actions{ui.label(format!("{}: {:.2} · press {} / release {}",a.name,a.strength,a.presses,a.releases));}
                use crate::application::game_debug::Operation;
                let port=env.ctx.game_debug.as_ref().unwrap().clone();
                let paused=port.report().is_some_and(|r|r.paused)&&!port.pending();
                for s in report.services{
                    ui.horizontal(|ui|{
                        ui.label(format!("{}: {} · persistent {}",s.name,s.value,s.persistent));
                        let value=self.live_values.entry(s.name.clone()).or_insert(s.value);
                        ui.add(egui::DragValue::new(value));
                        if ui.add_enabled(paused,egui::Button::new("Set live")).clicked(){port.submit(Operation::ServiceSet{name:s.name.clone(),expected:s.value,value:*value});}
                    });
                }
                if let Some(n)=report.navigation{
                    ui.label(format!("Native runtime route: {}",n.path.as_ref().map_or_else(||"No path".into(),|p|format!("{} cells",p.len()))));
                    ui.horizontal(|ui|{
                        ui.label("Live Start");ui.add(egui::DragValue::new(&mut self.live_start[0]).range(0..=n.width-1));ui.add(egui::DragValue::new(&mut self.live_start[1]).range(0..=n.height-1));
                        ui.label("Goal");ui.add(egui::DragValue::new(&mut self.live_goal[0]).range(0..=n.width-1));ui.add(egui::DragValue::new(&mut self.live_goal[1]).range(0..=n.height-1));
                        if ui.add_enabled(paused,egui::Button::new("Query live")).clicked(){port.submit(Operation::NavigationQuery{start:self.live_start,goal:self.live_goal});}
                    });
                }
                ui.label(format!("Browser gamepad connected: {} · capture {} · text focus {} · hidden {}",report.gamepad,report.captured,report.text_focused,report.hidden));
            }
        });
    }
}

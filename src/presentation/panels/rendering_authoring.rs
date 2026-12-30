use egui::{Color32,Ui,Stroke,Rect,vec2,pos2};
use crate::{application::{self,Selection,UiRequest,rendering_authoring as tools},domain::{Color,shader_graph::{Graph,Body,Node,Kind},particles::Emitter},extension::api::{Panel,PanelEnv}};
pub struct RenderingAuthoringPanel{
    tab:u8,graph:Graph,sub:Option<String>,selected:u16,kind:Kind,name:String,sub_name:String,
    emitter:Emitter,status:String,source:Option<String>,offset:egui::Vec2,
}
impl Default for RenderingAuthoringPanel{fn default()->Self{Self{tab:0,graph:Graph::default(),sub:None,selected:3,kind:Kind::Multiply,name:"Graph01".into(),sub_name:"ReusableTint".into(),emitter:Emitter::default(),status:String::new(),source:None,offset:egui::Vec2::ZERO}}}
fn color(ui:&mut Ui,label:&str,c:&mut Color){ui.label(label);let mut p=Color32::from_rgba_unmultiplied(c.r,c.g,c.b,c.a);if egui::color_picker::color_edit_button_srgba(ui,&mut p,egui::color_picker::Alpha::OnlyBlend).changed(){let [r,g,b,a]=p.to_srgba_unmultiplied();*c=Color::rgba(r,g,b,a);}}
fn canvas(ui:&mut Ui,body:&mut Body,selected:&mut u16,offset:&mut egui::Vec2){
    let (area,r)=ui.allocate_exact_size(vec2(ui.available_width().max(260.),300.),egui::Sense::drag());
    if r.dragged_by(egui::PointerButton::Middle){*offset+=ui.input(|i|i.pointer.delta());}
    let painter=ui.painter_at(area);painter.rect_filled(area,5.,Color32::from_rgb(15,23,35));
    let bounds=|n:&Node|Rect::from_min_size(area.min+*offset+vec2(n.position[0],n.position[1]),vec2(130.,54.));
    let rects=body.nodes.iter().map(|n|(n.id,bounds(n))).collect::<std::collections::BTreeMap<_,_>>();
    for n in &body.nodes{
        let Some(to)=rects.get(&n.id)else{continue};
        for (i,id) in n.inputs.iter().enumerate(){if let Some(from)=rects.get(id){painter.line_segment([from.right_center(),pos2(to.left(),to.top()+16.+i as f32*9.)],Stroke::new(2.,Color32::from_rgb(91,189,202)));}}
    }
    for n in &mut body.nodes{
        let rect=rects[&n.id];let hit=rect.intersect(area);
        if !hit.is_positive(){continue}
        let rr=ui.interact(hit,ui.id().with(("shader-card",n.id)),egui::Sense::click_and_drag());
        if rr.clicked()||rr.drag_started(){*selected=n.id;}
        if rr.dragged_by(egui::PointerButton::Primary){let d=ui.input(|i|i.pointer.delta());n.position[0]=(n.position[0]+d.x).clamp(-10000.,10000.);n.position[1]=(n.position[1]+d.y).clamp(-10000.,10000.);}
        painter.rect_filled(rect,5.,if *selected==n.id{Color32::from_rgb(42,97,112)}else{Color32::from_rgb(36,49,68)});
        painter.text(rect.center_top()+vec2(0.,6.),egui::Align2::CENTER_TOP,format!("#{} {}",n.id,n.kind.label()),egui::FontId::proportional(13.),Color32::WHITE);
        painter.text(rect.center_bottom()-vec2(0.,5.),egui::Align2::CENTER_BOTTOM,if n.id==body.output{"OUTPUT"}else if n.kind==Kind::Float{"Float"}else{"Color"},egui::FontId::proportional(11.),Color32::LIGHT_GREEN);
    }
}
impl Panel for RenderingAuthoringPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.heading("Rendering Authoring · GD12");
        ui.horizontal(|ui|{ui.selectable_value(&mut self.tab,0,"Visual Shader Graph");ui.selectable_value(&mut self.tab,1,"CPU Sprite Particles");if ui.button("Frame Debugger").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("game-profiler".into()));}});
        if let Selection::Asset(url)=env.ctx.selection.current().clone(){
            if ui.button(format!("Load selected {url}")).clicked(){
                match env.ctx.asset(&url).map(|a|a.asset_type.as_str()){
                    Some("shadergraph")=>match tools::load::<Graph>(env.ctx,&url,"shadergraph").and_then(|g|{g.compile()?;Ok(g)}){
                        Ok(g)=>{self.graph=g;self.sub=None;self.selected=self.graph.body.output;self.tab=0;self.source=None;self.status="Graph loaded".into();},Err(e)=>self.status=e},
                    Some("particle")=>match tools::load::<Emitter>(env.ctx,&url,"particle").and_then(|p|{p.validate()?;Ok(p)}){
                        Ok(p)=>{self.emitter=p;self.tab=1;self.status="Recipe loaded".into();},Err(e)=>self.status=e},
                    _=>self.status="Select a .shadergraph or .particle recipe".into()
                }
            }
        }
        egui::ScrollArea::vertical().show(ui,|ui|{
            if self.tab==0{self.graph_ui(ui,env);}else{self.particle_ui(ui,env);}
        });
        if !self.status.is_empty(){ui.label(&self.status);}
    }
}
impl RenderingAuthoringPanel{
    fn graph_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.weak("Typed Color / Float ports · drag node cards, middle drag to pan · choose input IDs below. Source preserves authored texture alpha once.");
        ui.horizontal_wrapped(|ui|{
            if ui.button("New graph").clicked(){self.graph=Graph::default();self.sub=None;self.selected=3;self.source=None;}
            ui.text_edit_singleline(&mut self.name);
            if ui.button("Save new graph").clicked(){self.status=tools::save_graph(env.ctx,&self.name,&self.graph).unwrap_or_else(|e|e);}
            if ui.button("Export Effect + Material").clicked(){
                match tools::export(env.ctx,&self.name,&self.graph){Ok(url)=>{env.ctx.selection.set(Selection::Asset(url.clone()));env.ctx.ui_requests.push(UiRequest::OpenPanel("inspector".into()));self.status=format!("Exported {url}; use Material Preview for real link.");},Err(e)=>self.status=e}
            }
        });
        ui.horizontal_wrapped(|ui|{
            egui::ComboBox::from_id_salt("graph-body").selected_text(self.sub.as_deref().unwrap_or("Main")).show_ui(ui,|ui|{
                ui.selectable_value(&mut self.sub,None,"Main");for key in self.graph.subgraphs.keys(){ui.selectable_value(&mut self.sub,Some(key.clone()),key);}
            });
            ui.text_edit_singleline(&mut self.sub_name);
            if ui.button("New subgraph").clicked()&&self.graph.subgraphs.len()<8&&!self.graph.subgraphs.contains_key(&self.sub_name){
                if !self.sub_name.is_empty()&&self.sub_name.len()<=32&&self.sub_name.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'){
                    self.graph.subgraphs.insert(self.sub_name.clone(),Body::default());self.sub=Some(self.sub_name.clone());
                }else{self.status="Invalid subgraph identifier".into();}
            }
            if ui.button("Import selected graph as subgraph").clicked(){
                if let Selection::Asset(url)=env.ctx.selection.current(){
                    match tools::load::<Graph>(env.ctx,url,"shadergraph").and_then(|g|{g.compile()?;if !g.subgraphs.is_empty(){return Err("Nested subgraphs not supported".into())}Ok(g.body)}){
                        Ok(b) if !self.sub_name.is_empty()&&self.sub_name.len()<=32&&self.sub_name.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_')&&self.graph.subgraphs.len()<8&&!self.graph.subgraphs.contains_key(&self.sub_name)=>{self.graph.subgraphs.insert(self.sub_name.clone(),b);self.sub=Some(self.sub_name.clone());},Ok(_)=>self.status="Choose an unused subgraph name".into(),Err(e)=>self.status=e
                    }
                }
            }
            if let Some(key)=self.sub.clone()&&ui.button("Remove subgraph").clicked(){self.graph.subgraphs.remove(&key);self.sub=None;}
        });
        let keys=self.graph.subgraphs.keys().cloned().collect::<Vec<_>>();
        let main=self.sub.is_none();
        let body=match &self.sub{Some(k)=>match self.graph.subgraphs.get_mut(k){Some(b)=>b,None=>return},None=>&mut self.graph.body};
        ui.horizontal(|ui|{
            egui::ComboBox::from_id_salt("graph-node-kind").selected_text(self.kind.label()).show_ui(ui,|ui|for k in Kind::ALL{if main||k!=Kind::Subgraph{ui.selectable_value(&mut self.kind,k,k.label());}});
            if ui.button("Add node").clicked()&&body.nodes.len()<64{
                if let Some(id)=(1..=u16::MAX).find(|id|!body.nodes.iter().any(|n|n.id==*id)){body.nodes.push(Node::new(id,self.kind));self.selected=id;}
            }
            if ui.button("Delete node").clicked()&&body.nodes.len()>1{body.nodes.retain(|n|n.id!=self.selected);}
            if ui.button("Reset pan").clicked(){self.offset=egui::Vec2::ZERO;}
        });
        canvas(ui,body,&mut self.selected,&mut self.offset);
        let options=body.nodes.iter().map(|n|(n.id,format!("#{} {}",n.id,n.kind.label()))).collect::<Vec<_>>();
        if let Some(n)=body.nodes.iter_mut().find(|n|n.id==self.selected){
            ui.strong(format!("#{} {}",n.id,n.kind.label()));
            let node_id=n.id;
            for (i,id) in n.inputs.iter_mut().enumerate(){
                egui::ComboBox::from_id_salt(("graph-input",node_id,i)).selected_text(format!("Input {} · #{}",i+1,id)).show_ui(ui,|ui|for (k,label) in &options{if *k!=node_id{ui.selectable_value(id,*k,label);}});
            }
            match n.kind{
                Kind::Color=>color(ui,"Constant Color",&mut n.color),
                Kind::Float=>{ui.add(egui::DragValue::new(&mut n.scalar).range(-16.0..=16.0).speed(0.01));},
                Kind::Subgraph=>{egui::ComboBox::from_id_salt("graph-sub-choice").selected_text(&n.subgraph).show_ui(ui,|ui|for k in keys{ui.selectable_value(&mut n.subgraph,k.clone(),k);});},
                _=>{}
            }
            if ui.button("Set output").clicked(){body.output=n.id;}
        }
        match self.graph.compile(){Ok(code)=>{ui.colored_label(Color32::LIGHT_GREEN,"Typed graph valid (GPU link requires preview)");if ui.button("Show generated Effect").clicked()||self.source.is_some(){self.source=Some(code);} },Err(e)=>{ui.colored_label(Color32::LIGHT_RED,e);self.source=None;}}
        if let Some(s)=&self.source{ui.horizontal(|ui|{if ui.button("Copy generated source").clicked(){ui.ctx().copy_text(s.clone());}});ui.monospace(s);}
    }
    fn particle_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.weak("Managed CPU unlit Sprite quads · Select root SIMPLE Sprite, apply recipe, F6 Play. Pause/Step/Stop uses native Director. No physics or GPU compute.");
        ui.horizontal_wrapped(|ui|{if ui.button("Load recipe from selected node").clicked(){if let Some(p)=env.ctx.selection.nodes().first().and_then(|id|env.ctx.scene.runtime_ui.particles.get(id)){self.emitter=p.clone();} }
            if ui.button("Reset draft").clicked(){self.emitter=Emitter::default();}
            ui.text_edit_singleline(&mut self.name);if ui.button("Save new .particle").clicked(){self.status=tools::save_emitter(env.ctx,&self.name,&self.emitter).unwrap_or_else(|e|e);}
        });
        let p=&mut self.emitter;
        ui.checkbox(&mut p.looped,"Continuous emission (off = burst only)");
        egui::Grid::new("particles-fields").striped(true).show(ui,|ui|{
            ui.label("Seed");ui.add(egui::DragValue::new(&mut p.seed));ui.end_row();
            ui.label("Capacity");ui.add(egui::DragValue::new(&mut p.capacity).range(1..=64));ui.end_row();
            ui.label("Burst");ui.add(egui::DragValue::new(&mut p.burst).range(0..=p.capacity));ui.end_row();
            for (label,v,lo,hi) in [("Rate / second",&mut p.rate,0.,120.),("Lifetime",&mut p.lifetime,0.1,10.),("Disk radius",&mut p.radius,0.,500.),("Direction °",&mut p.direction,-360.,360.),("Spread °",&mut p.spread,0.,360.),("Min speed",&mut p.speed_min,0.,500.),("Max speed",&mut p.speed_max,0.,500.),("Gravity Y",&mut p.gravity,-500.,500.),("Size start",&mut p.size_start,0.1,256.),("Size end",&mut p.size_end,0.,256.)]{
                ui.label(label);ui.add(egui::DragValue::new(v).range(lo..=hi).speed(0.2));ui.end_row();
            }
            color(ui,"Start color / alpha",&mut p.color_start);ui.end_row();color(ui,"End color / alpha",&mut p.color_end);ui.end_row();
        });
        let (rect,_)=ui.allocate_exact_size(vec2(ui.available_width().max(160.),70.),egui::Sense::hover());let painter=ui.painter_at(rect);
        painter.rect_filled(rect,4.,Color32::from_rgb(15,23,35));let max=p.size_start.max(p.size_end).max(1.) as f32;
        painter.line_segment([pos2(rect.left(),rect.bottom()-rect.height()*p.size_start as f32/max),pos2(rect.right(),rect.bottom()-rect.height()*p.size_end as f32/max)],Stroke::new(2.,Color32::LIGHT_GREEN));
        for i in 0..64{let t=i as f32/63.;let a=p.color_start;let b=p.color_end;let mix=|a:u8,b:u8|(a as f32+(b as f32-a as f32)*t).round() as u8;let r=Rect::from_min_max(pos2(rect.left()+rect.width()*i as f32/64.,rect.bottom()-12.),pos2(rect.left()+rect.width()*(i+1) as f32/64.,rect.bottom()));painter.rect_filled(r,0.,Color32::from_rgba_unmultiplied(mix(a.r,b.r),mix(a.g,b.g),mix(a.b,b.b),mix(a.a,b.a)));}
        ui.weak("Lifetime linear size curve (green) and color/alpha gradient");
        if let Err(e)=p.validate(){ui.colored_label(Color32::LIGHT_RED,e);}
        ui.horizontal_wrapped(|ui|{
            if ui.button("Apply to selected Sprite(s)").clicked(){self.status=application::ui_authoring::set_particles(env.ctx,Some(p.clone())).map(|n|format!("{n} history transaction(s); Save Scene explicitly.")).unwrap_or_else(|e|e);}
            if ui.button("Remove emitter").clicked(){self.status=application::ui_authoring::set_particles(env.ctx,None).map(|_|"Emitter removed".into()).unwrap_or_else(|e|e);}
            if ui.add_enabled(!env.ctx.runtime_reserved()&&!env.ctx.playing,egui::Button::new("Play Current")).clicked(){env.ctx.ui_requests.push(UiRequest::PlayGameDebug(false));ui.ctx().request_repaint();}
        });
    }
}

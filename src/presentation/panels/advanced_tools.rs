//! GD18 authoring panel: detached drafts and explicit publication. The
//! top-down geometry diagram is not Scene/Game View or a runtime renderer.
use crate::{application::{advanced_tools as app,UiRequest,Selection},domain::{advanced_tools as model,static_mesh::StaticMesh,NodeId,Vec3},extension::api::{Panel,PanelEnv}};
use egui::{Color32,Stroke,Vec2,Pos2};
struct Preview{mesh:StaticMesh,source:Option<app::MeshSource>,route:Vec<usize>}
pub struct AdvancedToolsPanel{
    tab:u8,grid:model::GridDraft,terrain:model::Terrain,path:model::PathDraft,turn:u8,erase:bool,sculpt:f64,flatten:bool,last_cell:Option<(u8,usize,usize)>,
    recipe:Option<app::LoadedRecipe>,recipe_name:String,source:Option<app::MeshSource>,preview:Option<Preview>,published:Option<app::MeshSource>,name:String,material:String,at:Vec3,status:String,
    slope:f64,start:usize,goal:usize,light:Vec3,ambient:f64,shadow:bool,probe_a:Vec3,probe_b:Vec3,
    ids:[u64;3],target:[f64;2],bend:bool,ik:Option<app::IkDraft>,
}
impl Default for AdvancedToolsPanel{
    fn default()->Self{Self{tab:0,grid:Default::default(),terrain:Default::default(),path:Default::default(),turn:0,erase:false,sculpt:0.5,flatten:false,last_cell:None,
        recipe:None,recipe_name:"AdvancedDraft".into(),source:None,preview:None,published:None,name:"GeneratedMesh".into(),material:String::new(),at:Vec3::ZERO,status:String::new(),
        slope:40.,start:0,goal:127,light:Vec3::new(0.5,1.,0.5),ambient:0.3,shadow:true,probe_a:Vec3::new(0.5,2.,0.5),probe_b:Vec3::new(0.5,-2.,0.5),
        ids:[0;3],target:[1.,1.],bend:true,ik:None}}
}
fn vec3(ui:&mut egui::Ui,label:&str,v:&mut Vec3)->bool{let mut change=false;ui.horizontal(|ui|{
    ui.label(label);for (axis,value) in [("X",&mut v.x),("Y",&mut v.y),("Z",&mut v.z)]{ui.label(axis);change|=ui.add(egui::DragValue::new(value).range(-10000.0..=10000.0).speed(0.1)).changed();}
});change}
fn grid_ui(ui:&mut egui::Ui,n:usize,colors:impl Fn(usize,usize)->(Color32,String))->Option<(usize,usize)>{
    let side=ui.available_width().clamp(150.,320.);let (rect,response)=ui.allocate_exact_size(Vec2::splat(side),egui::Sense::click_and_drag());
    let step=side/n as f32;let painter=ui.painter_at(rect);
    for z in 0..n{for x in 0..n{
        let (color,label)=colors(x,z);let bounds=egui::Rect::from_min_size(rect.min+Vec2::new(x as f32*step,z as f32*step),Vec2::splat(step)).shrink(1.);
        painter.rect_filled(bounds,2.,color);
        if !label.is_empty(){painter.text(bounds.center(),egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(10.),Color32::WHITE);}
    }}
    if response.is_pointer_button_down_on()||response.clicked()||response.dragged(){
        if let Some(pos)=response.interact_pointer_pos().filter(|p|rect.contains(*p)){let v=pos-rect.min;return Some(((v.x/step).floor() as usize,(v.y/step).floor() as usize)).filter(|(x,z)|*x<n&&*z<n)}
    }None
}
fn diagram(ui:&mut egui::Ui,v:&Preview){
    let (rect,_)=ui.allocate_exact_size(Vec2::new(ui.available_width().max(140.),200.),egui::Sense::hover());
    let painter=ui.painter_at(rect);painter.rect_filled(rect,3.,Color32::from_rgb(19,26,36));
    let mut min=[f64::INFINITY;2];let mut max=[f64::NEG_INFINITY;2];
    for &i in &v.mesh.indices{let p=model::vertex(&v.mesh,i as usize);for (j,n) in [p.x,p.z].into_iter().enumerate(){min[j]=min[j].min(n);max[j]=max[j].max(n);}}
    let scale=((rect.width()-16.)/(max[0]-min[0]).max(0.01) as f32).min((rect.height()-16.)/(max[1]-min[1]).max(0.01) as f32);
    let project=|p:Vec3|Pos2::new(rect.center().x+(p.x-(max[0]+min[0])*0.5) as f32*scale,rect.center().y+(p.z-(max[1]+min[1])*0.5) as f32*scale);
    for t in v.mesh.indices.chunks_exact(3){
        let points=t.iter().map(|i|project(model::vertex(&v.mesh,*i as usize))).collect::<Vec<_>>();
        let i=t[0] as usize*3;let col=Color32::from_rgba_unmultiplied(v.mesh.colors[i],v.mesh.colors[i+1],v.mesh.colors[i+2],110);
        painter.add(egui::Shape::convex_polygon(points,col,Stroke::new(0.5,Color32::GRAY)));
    }
    for pair in v.route.windows(2){painter.line_segment([project(model::centroid(&v.mesh,pair[0])),project(model::centroid(&v.mesh,pair[1]))],Stroke::new(2.5,Color32::LIGHT_GREEN));}
    ui.label(format!("Top XZ authoring diagram · {} vertices · {} triangles · {} route triangles",v.mesh.positions.len()/3,v.mesh.indices.len()/3,v.route.len()));
}
impl AdvancedToolsPanel{
    fn invalidate(&mut self){self.preview=None;}
    fn make_preview(&mut self,result:Result<StaticMesh,String>,source:Option<app::MeshSource>){
        match result{Ok(mesh)=>{self.preview=Some(Preview{mesh,source,route:vec![]});self.status="Detached geometry ready. Publish explicitly.".into();},Err(e)=>{self.preview=None;self.status=e;}}
    }
    fn current_recipe(&self,ctx:&crate::application::EditorContext)->Result<model::Recipe,String>{
        let body=match self.tab{
            0=>{let source=self.source.as_ref().filter(|s|s.current(ctx)).ok_or("Load current GridMap source first")?;model::RecipeBody::Grid{source_uuid:source.asset.uuid.clone(),source_sha256:source.digest(),draft:self.grid.clone()}},
            1=>model::RecipeBody::Terrain{draft:self.terrain.clone()},
            2=>model::RecipeBody::Ribbon{draft:self.path.clone()},
            _=>return Err("GridMap, Terrain and Path have editable recipes".into())
        };Ok(model::Recipe{version:1,body})
    }
    fn recipe_ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.horizontal_wrapped(|ui|{
            if ui.button("Open selected .advancedmesh").clicked(){
                let id=match env.ctx.selection.current(){Selection::Asset(url)=>env.ctx.asset(url).map(|a|a.uuid.clone()),_=>None};
                match id.ok_or("Select an editor-only recipe".into()).and_then(|id|app::load_recipe(env.ctx,&id)){
                    Ok((file,source))=>{
                        match &file.value.body{
                            model::RecipeBody::Grid{draft,..}=>{self.tab=0;self.grid=draft.clone();self.source=source;},
                            model::RecipeBody::Terrain{draft}=>{self.tab=1;self.terrain=draft.clone();},
                            model::RecipeBody::Ribbon{draft}=>{self.tab=2;self.path=draft.clone();}
                        }
                        self.recipe=Some(file);self.invalidate();self.ik=None;self.status="Editor-only recipe loaded".into();
                    },Err(e)=>self.status=e
                }
            }
            if self.tab<3{
                ui.text_edit_singleline(&mut self.recipe_name);
                if ui.button("Save new recipe").clicked(){
                    match self.current_recipe(env.ctx).and_then(|r|app::create_recipe(env.ctx,&self.recipe_name,&r)){
                        Ok(file)=>{self.recipe=Some(file);self.status="Saved editor-only recipe; no generated mesh yet".into();},Err(e)=>self.status=e
                    }
                }
                if let Some(old)=self.recipe.clone(){
                    let same=match (&old.value.body,self.tab){(model::RecipeBody::Grid{..},0)|(model::RecipeBody::Terrain{..},1)|(model::RecipeBody::Ribbon{..},2)=>true,_=>false};
                    ui.label(&old.url);
                    if ui.add_enabled(same,egui::Button::new("Save recipe changes (one Undo)")).clicked(){
                        match self.current_recipe(env.ctx).and_then(|r|app::save_recipe(env.ctx,&old,&r)){
                            Ok(file)=>{self.recipe=Some(file);self.status="Recipe updated with checked asset history".into();},Err(e)=>self.status=e
                        }
                    }
                    if ui.button("Detach recipe").clicked(){self.recipe=None;}
                }
            }
        });
    }
    fn source_ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.horizontal_wrapped(|ui|{
            if ui.button("Load selected .mesh").clicked(){
                let id=match env.ctx.selection.current(){Selection::Asset(url)=>env.ctx.asset(url).map(|a|a.uuid.clone()),_=>None};
                match id.ok_or("Select a managed .mesh in Assets".into()).and_then(|id|app::MeshSource::load(env.ctx,&id)){
                    Ok(s)=>{self.source=Some(s);self.invalidate();self.status="Managed indexed mesh loaded".into();},Err(e)=>self.status=e
                }
            }
            if let Some(s)=&self.source{ui.label(format!("{} · {} vertices / {} triangles",s.asset.name,s.mesh.positions.len()/3,s.mesh.indices.len()/3));}
        });
    }
    fn grid(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.weak("Paint or erase 8×8 XZ cells. Rotation is around Y; output merges exact source geometry into a native mesh asset.");
        self.source_ui(ui,env);
        ui.horizontal_wrapped(|ui|{ui.label("Spacing");if ui.add(egui::DragValue::new(&mut self.grid.spacing).range(0.1..=100.).speed(0.1)).changed(){self.invalidate()}
            ui.label("Quarter-turn");ui.add(egui::DragValue::new(&mut self.turn).range(0..=3));ui.checkbox(&mut self.erase,"Erase");
            if ui.button("Clear draft").clicked(){self.grid=Default::default();self.invalidate();}
        });
        let cell=grid_ui(ui,model::GRID,|x,z|match self.grid.cells[z][x]{Some(n)=>(Color32::from_rgb(42,100,132),format!("{}°",n as u32*90)),None=>(Color32::from_rgb(42,48,57),String::new())});
        if let Some((x,z))=cell{
            let next=if self.erase{None}else{Some(self.turn)};
            if self.grid.cells[z][x]!=next{let _=self.grid.paint(x,z,next);self.invalidate();}
        }
        if ui.button("Preview GridMap mesh").clicked(){
            let source=self.source.clone();
            let result=source.as_ref().ok_or("Load source mesh first".into()).and_then(|s|self.grid.bake(&s.mesh));
            self.make_preview(result,source);
        }
    }
    fn terrain(&mut self,ui:&mut egui::Ui){
        ui.weak("Raise/lower or flatten vertices in detached heightfield. Mesh contains upward triangles; slope navigation is an offline triangle query.");
        ui.horizontal_wrapped(|ui|{
            ui.label("Spacing");if ui.add(egui::DragValue::new(&mut self.terrain.spacing).range(0.1..=100.)).changed(){self.invalidate()}
            ui.label("Height delta / value");ui.add(egui::DragValue::new(&mut self.sculpt).range(-100.0..=100.0).speed(0.1));ui.checkbox(&mut self.flatten,"Flatten to value");
            if ui.color_edit_button_srgb(&mut self.terrain.color).changed(){self.invalidate()}
            if ui.button("Reset heightfield").clicked(){self.terrain=Default::default();self.invalidate();}
        });
        if let Some((x,z))=grid_ui(ui,model::HEIGHT,|x,z|{
            let h=self.terrain.heights[z][x];let value=(100.+h*8.).clamp(30.,220.) as u8;
            (Color32::from_rgb(value/2,value,value/2),format!("{h:.1}"))
        }){
            if self.last_cell!=Some((1,x,z)){match self.terrain.sculpt(x,z,self.sculpt,self.flatten){Ok(())=>self.invalidate(),Err(e)=>self.status=e}self.last_cell=Some((1,x,z));}
        }else{self.last_cell=None;}
        if ui.button("Preview terrain mesh").clicked(){let result=self.terrain.bake();self.make_preview(result,None);}
        ui.separator();ui.horizontal_wrapped(|ui|{
            ui.label("Max slope °");ui.add(egui::DragValue::new(&mut self.slope).range(0.0..=89.0));
            ui.label("Start triangle");ui.add(egui::DragValue::new(&mut self.start).range(0..=127));ui.label("Goal triangle");ui.add(egui::DragValue::new(&mut self.goal).range(0..=127));
        });
        if ui.button("Query terrain route").clicked(){
            match self.terrain.bake().and_then(|m|model::nav_route(&m,self.slope,self.start,self.goal).map(|r|(m,r))){
                Ok((mesh,route))=>{self.status=format!("Connected path: {} triangles (not a runtime NavMesh)",route.len());self.preview=Some(Preview{mesh,source:None,route});},Err(e)=>{self.status=e;if let Some(p)=&mut self.preview{p.route.clear();}}
            }
        }
    }
    fn path(&mut self,ui:&mut egui::Ui){
        ui.weak("Catmull–Rom XZ ribbon; bounded curve sampling, checked width and mesh vertices.");
        let mut changed=false;
        ui.horizontal_wrapped(|ui|{
            ui.label("Width");changed|=ui.add(egui::DragValue::new(&mut self.path.width).range(0.01..=100.)).changed();
            ui.label("Samples/segment");changed|=ui.add(egui::DragValue::new(&mut self.path.samples).range(1..=32)).changed();
            changed|=ui.color_edit_button_srgb(&mut self.path.color).changed();
            if ui.button("Append point").clicked()&&self.path.points.len()<32{let p=self.path.points.last().copied().unwrap_or_default();self.path.points.push([p[0]+1.,p[1]]);changed=true;}
            if ui.button("Reset curve").clicked(){self.path=Default::default();changed=true;}
        });
        let mut remove=None;let can_remove=self.path.points.len()>2;
        for (i,p) in self.path.points.iter_mut().enumerate(){ui.horizontal(|ui|{
            ui.label(format!("#{} X",i+1));changed|=ui.add(egui::DragValue::new(&mut p[0]).range(-5000.0..=5000.0)).changed();ui.label("Z");changed|=ui.add(egui::DragValue::new(&mut p[1]).range(-5000.0..=5000.0)).changed();
            if ui.add_enabled(can_remove,egui::Button::new("Remove")).clicked(){remove=Some(i);}
        });}
        if let Some(i)=remove{self.path.points.remove(i);changed=true;}if changed{self.invalidate()}
        if ui.button("Preview ribbon mesh").clicked(){let result=self.path.bake();self.make_preview(result,None);}
    }
    fn mesh_tools(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        self.source_ui(ui,env);ui.weak("Import supported indexed .mesh; weld exact position+color only; no glTF conversion or skinning.");
        if ui.button("Preview source").clicked(){let s=self.source.clone();self.make_preview(s.as_ref().map(|s|s.mesh.clone()).ok_or("Load source mesh".into()),s);}
        if ui.button("Preview welded mesh").clicked(){let s=self.source.clone();let r=s.as_ref().ok_or("Load source mesh".into()).and_then(|s|model::weld(&s.mesh));self.make_preview(r,s);}
        if ui.button("Open Asset Import / glTF inspection").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("asset-import".into()));}
    }
    fn light(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        self.source_ui(ui,env);
        ui.weak("Directional vertex color bake and static line-of-sight probe. Native lightmaps, GI, shadow maps and runtime occlusion culling are NOT enabled.");
        let mut changed=vec3(ui,"To light",&mut self.light);
        ui.horizontal(|ui|{ui.label("Ambient");changed|=ui.add(egui::DragValue::new(&mut self.ambient).range(0.0..=1.0)).changed();changed|=ui.checkbox(&mut self.shadow,"Self-shadow").changed();});
        if changed{self.invalidate()}
        if ui.button("Preview vertex-light bake").clicked(){let s=self.source.clone();let r=s.as_ref().ok_or("Load source mesh".into()).and_then(|s|model::vertex_light(&s.mesh,self.light,self.ambient,self.shadow));self.make_preview(r,s);}
        vec3(ui,"Probe from",&mut self.probe_a);vec3(ui,"Probe to",&mut self.probe_b);
        if ui.button("Check line of sight").clicked(){
            self.status=match self.source.as_ref().ok_or("Load source mesh".into()).and_then(|s|model::occluded(&s.mesh,self.probe_a,self.probe_b)){
                Ok(true)=>"Blocked by triangle within segment".into(),Ok(false)=>"Clear segment in source LOCAL geometry".into(),Err(e)=>e
            }
        }
    }
    fn ik(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.weak("Planar two-bone static pose. Root under scene. Middle and tip must have local +X translations, unit scales and no animation/physics/branches. Not skeletal skinning or runtime IK.");
        let mut changed=false;
        for i in 0..3{ui.horizontal(|ui|{
            ui.label(["Root","Middle","Tip"][i]);changed|=ui.add(egui::DragValue::new(&mut self.ids[i])).changed();
            if let Some(n)=env.ctx.scene.node(NodeId(self.ids[i])){ui.label(&n.name);}
            if ui.button("Use selected").clicked(){if let [id]=env.ctx.selection.nodes(){self.ids[i]=id.0;changed=true;}}
        });}
        ui.horizontal(|ui|{ui.label("Target X/Y (relative to root pivot)");for v in &mut self.target{changed|=ui.add(egui::DragValue::new(v).range(-10000.0..=10000.0)).changed();}changed|=ui.checkbox(&mut self.bend,"Positive bend").changed();});
        if changed{self.ik=None}
        if ui.button("Review IK pose").clicked(){
            match app::IkDraft::review(env.ctx,self.ids.map(NodeId),self.target,self.bend){Ok(d)=>{self.ik=Some(d);self.status="IK review ready, no edits yet".into();},Err(e)=>{self.ik=None;self.status=e;}}
        }
        if let Some(d)=&self.ik{
            ui.label(format!("Root Z {:.3}° · Middle Z {:.3}°",d.angles[0],d.angles[1]));
            let a=d.angles[0].to_radians();let b=(d.angles[0]+d.angles[1]).to_radians();
            let p=[d.lengths[0]*a.cos(),d.lengths[0]*a.sin()];let end=[p[0]+d.lengths[1]*b.cos(),p[1]+d.lengths[1]*b.sin()];
            let (r,_)=ui.allocate_exact_size(Vec2::new(ui.available_width().max(150.),150.),egui::Sense::hover());let k=(r.width().min(r.height())*0.42) as f64/(d.lengths[0]+d.lengths[1]);
            let to=|p:[f64;2]|r.center()+Vec2::new((p[0]*k) as f32,(-p[1]*k) as f32);
            let painter=ui.painter_at(r);painter.line_segment([to([0.,0.]),to(p)],Stroke::new(3.,Color32::LIGHT_BLUE));painter.line_segment([to(p),to(end)],Stroke::new(3.,Color32::LIGHT_GREEN));painter.circle_stroke(to(d.target),5.,Stroke::new(2.,Color32::YELLOW));
            if ui.button("Apply IK pose (one Undo)").clicked(){let d=self.ik.take().unwrap();self.status=d.apply(env.ctx).map(|_|"Authored pose applied; Save explicitly".into()).unwrap_or_else(|e|e);}
            if ui.button("Cancel IK review").clicked(){self.ik=None;}
        }
    }
    fn publish_ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        if let Some(p)=&self.preview{
            diagram(ui,p);ui.horizontal(|ui|{
                ui.text_edit_singleline(&mut self.name);
                let button=ui.button("Publish new .mesh");
                #[cfg(test)]ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("gd18-publish"),button.rect));
                if button.clicked(){match app::publish(env.ctx,&self.name,&p.mesh,p.source.as_ref()){
                    Ok(url)=>{self.status=format!("Published {url} (no scene edit)");self.published=env.ctx.asset(&url).and_then(|a|app::MeshSource::load(env.ctx,&a.uuid).ok());env.ctx.selection.set(Selection::Asset(url));},Err(e)=>self.status=e
                }}
            });
            if ui.button("Discard geometry preview").clicked(){self.preview=None;}
        }
        if let Some(s)=&self.published{
            ui.separator();ui.label(format!("Place persisted mesh: {}",s.asset.name));
            let materials=env.ctx.assets.iter().filter(|a|!a.is_dir&&!a.editor_only&&a.asset_type=="material"&&a.url.ends_with(".mtl")).take(256).map(|a|(a.uuid.clone(),a.name.clone())).collect::<Vec<_>>();
            egui::ComboBox::from_id_salt("gd18-material").selected_text(materials.iter().find(|(id,_)|id==&self.material).map_or("Choose opaque managed .mtl",|(_,n)|n.as_str())).show_ui(ui,|ui|{
                for (id,name) in materials{ui.selectable_value(&mut self.material,id,name);}
            });
            vec3(ui,"Position",&mut self.at);
            if ui.button("Place persisted mesh (one Undo)").clicked(){self.status=app::place(env.ctx,s,&self.material,self.at).map(|id|format!("Placed node #{}; open Scene 3D and Save explicitly",id.0)).unwrap_or_else(|e|e);}
            if ui.button("Open Scene 3D").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("scene-3d".into()));}
        }
    }
}
impl Panel for AdvancedToolsPanel{
    fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        ui.heading("Advanced Authoring · GD18");
        ui.horizontal_wrapped(|ui|{
            for (id,name) in ["GridMap","Terrain / Nav","Curve / Path","Mesh Tools","Lighting / Occlusion","Planar IK"].into_iter().enumerate(){
                if ui.selectable_value(&mut self.tab,id as u8,name).changed(){self.invalidate();self.ik=None;self.last_cell=None;}
            }
        });
        ui.horizontal_wrapped(|ui|{
            if ui.button("Tile terrain tools").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("tile-authoring".into()));}
            if ui.button("Shader / Particle tools").clicked(){env.ctx.ui_requests.push(UiRequest::OpenPanel("rendering-authoring".into()));}
        });
        self.recipe_ui(ui,env);
        egui::ScrollArea::vertical().show(ui,|ui|{
            match self.tab{0=>self.grid(ui,env),1=>self.terrain(ui),2=>self.path(ui),3=>self.mesh_tools(ui,env),4=>self.light(ui,env),_=>self.ik(ui,env)}
            if self.tab<5{self.publish_ui(ui,env);}
            if !self.status.is_empty(){ui.label(&self.status);}
        });
    }
}

#[cfg(test)]
#[test]fn gd18_native_publish_button_writes_asset_not_scene(){
    use crate::{infrastructure::layout_save_fixture::LayoutSaveFixture,extension::registry::Registries};
    let f=LayoutSaveFixture::new();let mut ctx=f.open();let saved=f.bytes();let original=ctx.scene.clone();let reg=Registries::default();
    let gui=egui::Context::default();let mut panel=AdvancedToolsPanel::default();panel.tab=1;panel.name="gd18_native".into();panel.make_preview(panel.terrain.bake(),None);
    let frame=|ctx:&mut crate::application::EditorContext,panel:&mut AdvancedToolsPanel,events:Vec<egui::Event>|{
        let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1100.,1000.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    let pos=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("gd18-publish"))).unwrap().center();
    frame(&mut ctx,&mut panel,vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);}
    assert!(panel.published.is_some(), "{}",panel.status);
    assert_eq!(ctx.scene,original);assert!(ctx.history.is_empty());f.assert_unchanged(&saved);
}

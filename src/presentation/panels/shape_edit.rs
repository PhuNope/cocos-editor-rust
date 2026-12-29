//! One explicit point-array authoring session, detached preview and history commit.
use egui::{Color32,Painter,Pos2,Response,Stroke,Ui,PointerButton,Align2,FontId,vec2};
use crate::application::{EditorContext,inspector_properties::{self,PropertySnapshot,EditMode}};
use crate::domain::{Affine2,ComponentId,NodeId,PropertySchema,Scene,Value,ValueKind,Vec2,Vec3};
use crate::domain::shape_edit::{self as geometry,Topology};

#[derive(Clone,Debug,PartialEq,Eq)]
struct Target{node:NodeId,component:ComponentId,field:String}
#[derive(Clone,Debug,PartialEq)]
struct Binding{
    target:Target,prop:PropertySchema,snapshot:PropertySnapshot,points:Vec<Vec3>,
    frame:Affine2,topology:Topology,kind:ValueKind,revision:u64,
}
struct Drag{binding:Binding,scene:Scene,index:usize,press:Vec2,viewport:[Pos2;2],draft:Option<Vec<Vec3>>}
#[derive(Default)]
pub(super) struct ShapeEdit{
    pub(super) enabled:bool,target:Option<Target>,closed:bool,selected:Option<usize>,
    drag:Option<Drag>,status:Option<String>,selected_source:Option<Binding>,
}
fn eligible(p:&PropertySchema)->bool{
    p.kind==ValueKind::Array&&matches!(p.element_kind,Some(ValueKind::Vec2|ValueKind::Vec3))
        &&!p.hidden&&!p.readonly&&p.ui.is_none()
}
fn local_frame(ctx:&EditorContext,id:NodeId)->Option<Affine2>{
    let mut next=Some(id);let mut chain=vec![];
    for _ in 0..ctx.scene.len(){
        let cur=next?;let n=ctx.scene.node(cur)?;
        if cur==ctx.scene.root&&ctx.prefab_edit_url().is_none(){break}
        if n.rotation.x!=0.||n.rotation.y!=0.||!n.rotation.z.is_finite()||!n.scale.z.is_finite(){return None}
        chain.push(n.local_affine());
        if cur==ctx.scene.root{break}next=n.parent;
    }
    let frame=chain.iter().rev().fold(Affine2::IDENTITY,|a,b|a.mul(b));
    geometry::inverse(frame)?;Some(frame)
}
impl Binding{
    fn capture(ctx:&EditorContext,target:&Target,closed:bool)->Result<Self,String>{
        if ctx.selection.nodes()!=[target.node]||!ctx.editor_can_select(target.node){return Err("Select one editable node".into())}
        let n=ctx.scene.node(target.node).ok_or("Missing node")?;
        let c=n.component_by_id(target.component).ok_or("Missing component")?;
        let schema=ctx.schemas.get(&c.type_id).ok_or("Missing schema")?;
        let prop=schema.property(&target.field).filter(|p|eligible(p)).ok_or("No editable vector array")?;
        let nth=n.components.iter().filter(|x|x.type_id==c.type_id).position(|x|x.id==c.id).ok_or("Missing component instance")?;
        let snapshot=inspector_properties::component_snapshot(ctx,&[target.node],schema,nth,prop)?;
        let kind=prop.element_kind.ok_or("Missing point type")?;
        let points=geometry::decode(&snapshot.first,kind)?;
        let polygon=c.type_id=="cc.PolygonCollider2D"&&prop.name=="points";
        let line=c.type_id=="cc.Line"&&prop.name=="positions";
        let value=|name:&str|c.get(name).cloned().or_else(||schema.property(name).map(|p|p.default_value()));
        let mut frame=if line&&value("worldSpace")==Some(Value::Bool(true)){Affine2::IDENTITY}else{local_frame(ctx,target.node).ok_or("Non-planar or singular transform")?};
        if polygon{
            let offset=value("offset").and_then(|v|v.as_vec2()).ok_or("Invalid polygon offset")?;
            frame=frame.mul(&Affine2::from_trs(offset,0.,Vec2::new(1.,1.)));
        }
        geometry::inverse(frame).ok_or("Invalid projection")?;
        let topology=if polygon||!line&&closed{Topology::Closed}else{Topology::Open};
        Ok(Self{target:target.clone(),prop:prop.clone(),snapshot,points,frame,topology,kind,revision:ctx.editor_node_state_revision()})
    }
    fn value(&self,points:&[Vec3])->Result<Value,String>{
        geometry::validate(points,self.topology)?;
        Ok(geometry::encode(points,self.kind))
    }
    fn commit(&self,ctx:&mut EditorContext,points:&[Vec3])->Result<bool,String>{
        let value=self.value(points)?;
        inspector_properties::apply_component(ctx,&self.snapshot,&self.prop,value,EditMode::Replace,None)
    }
    fn screen_points(&self,points:&[Vec3],to_screen:&dyn Fn(Vec2)->Pos2)->Option<Vec<Pos2>>{
        points.iter().map(|p|{let p=to_screen(self.frame.apply(geometry::xy(*p)));(p.x.is_finite()&&p.y.is_finite()).then_some(p)}).collect()
    }
}
fn candidates(ctx:&EditorContext)->Vec<(Target,String)>{
    let [id]=ctx.selection.nodes()else{return vec![]};
    if !ctx.editor_can_select(*id){return vec![]}
    let Some(n)=ctx.scene.node(*id)else{return vec![]};
    let mut out=vec![];
    for c in &n.components{
        let Some(schema)=ctx.schemas.get(&c.type_id)else{continue};
        for p in schema.properties.iter().filter(|p|eligible(p)){
            out.push((Target{node:*id,component:c.id,field:p.name.clone()},format!("{} #{} · {}",c.type_id.trim_start_matches("cc."),c.id.0,p.label())));
        }
    }
    out
}
fn nearest(points:&[Pos2],pos:Pos2,radius:f32)->Option<usize>{
    points.iter().enumerate().filter_map(|(i,p)|{let d=p.distance(pos);(d<=radius).then_some((i,d))}).min_by(|a,b|a.1.total_cmp(&b.1)).map(|v|v.0)
}
fn nearest_edge(points:&[Pos2],topology:Topology,pos:Pos2)->Option<(usize,f64)>{
    geometry::edges(points.len(),topology).filter_map(|(i,j)|{
        let a=points[i];let d=points[j]-a;let len=d.length_sq();
        if !len.is_finite()||len<=1e-6{return None}
        let t=((pos-a).dot(d)/len).clamp(0.,1.);let distance=(a+d*t).distance(pos);
        (distance<=10.&&t>0.02&&t<0.98).then_some((i,f64::from(t),distance))
    }).min_by(|a,b|a.2.total_cmp(&b.2)).map(|(i,t,_)|(i,t))
}
impl ShapeEdit{
    pub(super) fn dragging(&self)->bool{self.drag.is_some()}
    pub(super) fn cancel(&mut self){self.drag=None;}
    fn current(&self,ctx:&EditorContext)->Result<Binding,String>{Binding::capture(ctx,self.target.as_ref().ok_or("Select an editable point array")?,self.closed)}
    fn apply_result(&mut self,result:Result<bool,String>){self.status=match result{Ok(true)=>None,Ok(false)=>Some("No change".into()),Err(e)=>Some(e)};}
    pub(super) fn toolbar(&mut self,ui:&mut Ui,ctx:&mut EditorContext,busy:bool){
        ui.add_enabled_ui(!busy&&!self.dragging(),|ui|{ui.toggle_value(&mut self.enabled,"Edit Shape").on_hover_text("Edit a typed XY polygon, line or path; Shift-click edge to insert; Shift-click empty space to append open path; Remove selected point.");});
        if !self.enabled{self.cancel();return}
        let choices=candidates(ctx);
        if !choices.iter().any(|(t,_)|self.target.as_ref()==Some(t)){
            self.target=choices.first().map(|(t,_)|t.clone());self.selected=None;self.selected_source=None;self.cancel();
        }
        ui.add_enabled_ui(!self.dragging(),|ui|{
            let title=choices.iter().find(|(t,_)|self.target.as_ref()==Some(t)).map(|(_,s)|s.as_str()).unwrap_or("Select point array");
            egui::ComboBox::from_id_salt("shape-edit-field").selected_text(title).show_ui(ui,|ui|{
                for (t,s) in &choices{if ui.selectable_value(&mut self.target,Some(t.clone()),s.as_str()).changed(){self.selected=None;self.selected_source=None;self.status=None;}}
            });
            let native=self.target.as_ref().and_then(|t|ctx.scene.node(t.node)?.component_by_id(t.component))
                .is_some_and(|c|matches!(c.type_id.as_str(),"cc.PolygonCollider2D"|"cc.Line"));
            if !native{ui.checkbox(&mut self.closed,"Closed");}
            if let Ok(b)=self.current(ctx){
                if self.selected_source.as_ref()!=Some(&b)&&!self.dragging(){self.selected=None;self.selected_source=None;}
                ui.label(format!("{} pts · {}",b.points.len(),if b.topology==Topology::Closed{"Polygon"}else{"Path"}));
                if let Err(e)=geometry::validate(&b.points,b.topology){ui.label(egui::RichText::new(e).small().weak());}
                if b.points.is_empty()&&ui.button("Initialize").clicked(){
                    let points=if b.topology==Topology::Closed{vec![Vec3::new(-50.,-50.,0.),Vec3::new(50.,-50.,0.),Vec3::new(50.,50.,0.),Vec3::new(-50.,50.,0.)]}else{vec![Vec3::ZERO,Vec3::new(100.,0.,0.)]};
                    self.apply_result(b.commit(ctx,&points));self.selected=None;
                }
                let min=if b.topology==Topology::Closed{3}else{2};
                if ui.add_enabled(b.points.len()>min&&self.selected_source.as_ref()==Some(&b)&&self.selected.is_some_and(|i|i<b.points.len()),egui::Button::new("Remove point")).clicked(){
                    let mut points=b.points.clone();points.remove(self.selected.unwrap());self.apply_result(b.commit(ctx,&points));self.selected=None;
                }
                if native{ui.label(egui::RichText::new("Authoring only · V2 runtime unsupported").small().weak());}
            }else if let Err(e)=self.current(ctx){ui.label(egui::RichText::new(e).small().weak());}
            if let Some(e)=&self.status{ui.label(egui::RichText::new(e).small().color(Color32::LIGHT_RED));}
        });
    }
    pub(super) fn paint(&self,painter:&Painter,ctx:&EditorContext,to_screen:&dyn Fn(Vec2)->Pos2){
        if !self.enabled{return}
        let Ok(b)=self.current(ctx)else{return};
        let points=self.drag.as_ref().filter(|d|d.binding==b&&d.scene==ctx.scene).and_then(|d|d.draft.as_ref()).unwrap_or(&b.points);
        let Some(screen)=b.screen_points(points,to_screen)else{return};
        let valid=geometry::validate(points,b.topology).is_ok();
        let color=if valid{Color32::from_rgb(99,229,211)}else{Color32::LIGHT_RED};
        for (i,j) in geometry::edges(screen.len(),b.topology){painter.line_segment([screen[i],screen[j]],Stroke::new(2.,color));}
        for (i,p) in screen.iter().enumerate(){
            painter.circle_filled(*p,if self.selected==Some(i){5.5}else{4.},if self.selected==Some(i){Color32::YELLOW}else{color});
            painter.text(*p+vec2(7.,-6.),Align2::LEFT_BOTTOM,i.to_string(),FontId::proportional(10.),color);
        }
    }
    pub(super) fn input(&mut self,ui:&Ui,resp:&Response,ctx:&mut EditorContext,to_screen:&dyn Fn(Vec2)->Pos2,to_world:&dyn Fn(Pos2)->Vec2)->bool{
        if !self.enabled{self.cancel();return false}
        if ui.input(|i|!i.focused||i.key_pressed(egui::Key::Escape)||i.events.iter().any(|e|matches!(e,egui::Event::PointerGone))){self.cancel();return true}
        let viewport=[to_screen(Vec2::default()),to_screen(Vec2::new(1.,1.))];
        let current=self.current(ctx).ok();
        if self.drag.as_ref().is_some_and(|d|Some(&d.binding)!=current.as_ref()||d.scene!=ctx.scene||d.viewport!=viewport){self.cancel();}
        let Some(b)=current else{return true};
        let Some(screen)=b.screen_points(&b.points,to_screen)else{return true};
        let mouse=ui.ctx().pointer_interact_pos().or_else(||ui.input(|i|i.pointer.latest_pos()));
        let shift=ui.input(|i|i.modifiers.shift);
        if resp.clicked_by(PointerButton::Primary)&&let Some(p)=mouse{
            if let Some(i)=nearest(&screen,p,10.){self.selected=Some(i);self.selected_source=Some(b.clone());}
            else if shift&&let Some((edge,t))=nearest_edge(&screen,b.topology,p){
                if let Some(next)=geometry::insert(&b.points,edge,t,b.topology){self.apply_result(b.commit(ctx,&next));self.selected=None;self.selected_source=None;}
            }else if shift&&b.topology==Topology::Open&&b.points.len()>=2&&b.points.len()<geometry::MAX_POINTS{
                if let Some(inv)=geometry::inverse(b.frame){
                    let q=inv.apply(to_world(p));let mut points=b.points.clone();
                    let z=points.last().unwrap().z;
                    points.push(Vec3::new(q.x,q.y,z));self.apply_result(b.commit(ctx,&points));
                }
                self.selected=None;self.selected_source=None;
            }else{self.selected=None;self.selected_source=None;}
        }
        if resp.drag_started_by(PointerButton::Primary)&&!shift
            &&let Some(press)=ui.input(|i|i.pointer.press_origin())
            &&let Some(index)=nearest(&screen,press,10.){
            self.selected=Some(index);self.selected_source=Some(b.clone());self.status=None;
            self.drag=Some(Drag{binding:b,scene:ctx.scene.clone(),index,press:to_world(press),viewport,draft:None});
        }
        let stopped=resp.drag_stopped_by(PointerButton::Primary);
        if resp.dragged_by(PointerButton::Primary)||stopped{
            if let Some(d)=&mut self.drag{
                d.draft=mouse.and_then(|p|{
                    let now=to_world(p);
                    if now==d.press{return None}
                    let start=d.binding.frame.apply(geometry::xy(d.binding.points[d.index]));
                    let mut target=Vec2::new(start.x+now.x-d.press.x,start.y+now.y-d.press.y);
                    let step=f64::from(ctx.profile.scene.snap_step);
                    if (ui.input(|i|i.modifiers.ctrl)||ctx.scene_guides().grid_snap)&&step.is_finite()&&step>0.{
                        target=Vec2::new((target.x/step).round()*step,(target.y/step).round()*step);
                    }
                    geometry::move_point(&d.binding.points,d.index,d.binding.frame,target)
                });
                ui.ctx().request_repaint();
            }
        }
        if stopped{
            if let Some(d)=self.drag.take(){
                if ui.input(|i|i.pointer.button_released(PointerButton::Primary))&&let Some(points)=d.draft{
                    self.apply_result(d.binding.commit(ctx,&points));
                }
            }
        }else if !ui.input(|i|i.pointer.primary_down()){self.cancel();}
        true
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::application::{profile::EditorProfile,commands::SetProperty};
    use crate::domain::{Component,ComponentSchema};
    use crate::infrastructure::fs_repos::{FsSceneRepository,FsAssetRepository,ProjectPaths};
    use egui::{Event,RawInput,Rect,pos2,Modifiers,Sense};

    struct Harness{egui:egui::Context,ctx:EditorContext,edit:ShapeEdit,target:Target,origin:Pos2}
    impl Harness{
        fn new(class:&str,kind:ValueKind,points:Vec<Vec3>,closed:bool)->Self{
            let paths=ProjectPaths{root:std::env::temp_dir()};
            let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),
                Box::new(FsAssetRepository{paths,types:Default::default(),max_entries:0}));
            let field=if class=="cc.Line"{"positions"}else{"points"};
            let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":class,"properties":[
                {"name":field,"kind":"array","element_kind":kind,"default":[]},
                {"name":"worldSpace","kind":"bool","default":false},{"name":"offset","kind":"vec2","default":[0,0]}
            ]})).unwrap();
            ctx.schemas.register(schema);
            let node=ctx.scene.create_node(ctx.scene.root,"Shape",None).unwrap();
            let component=ComponentId(ctx.scene.alloc_id());
            ctx.scene.node_mut(node).unwrap().components.push(Component{id:component,type_id:class.into(),enabled:true,
                props:[(field.into(),geometry::encode(&points,kind))].into_iter().collect()});
            ctx.selection.select_node(node);
            let target=Target{node,component,field:field.into()};
            let mut h=Self{egui:egui::Context::default(),ctx,edit:ShapeEdit{enabled:true,target:Some(target.clone()),closed,..Default::default()},target,origin:pos2(200.,200.)};
            h.frame(vec![],Modifiers::default());h
        }
        fn line()->Self{Self::new("cc.Line",ValueKind::Vec3,vec![Vec3::new(20.,0.,7.),Vec3::new(80.,0.,11.)],false)}
        fn frame(&mut self,mut events:Vec<Event>,modifiers:Modifiers){
            events.insert(0,Event::ModifiersChanged(modifiers));
            let origin=self.origin;let ctx=&mut self.ctx;let edit=&mut self.edit;
            let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(500.,500.))),events,focused:true,..Default::default()};
            let mut output=self.egui.run_ui(input,|ui|{
                let (_,resp)=ui.allocate_exact_size(vec2(450.,450.),Sense::click_and_drag());
                edit.input(ui,&resp,ctx,&|p|origin+vec2(p.x as f32,-p.y as f32),&|p|Vec2::new(f64::from(p.x-origin.x),f64::from(origin.y-p.y)));
            });output.textures_delta.clear();
        }
        fn button_mod(&mut self,p:Pos2,pressed:bool,m:Modifiers){
            self.frame(vec![Event::PointerMoved(p),Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:m}],m);
        }
        fn button(&mut self,p:Pos2,pressed:bool){self.button_mod(p,pressed,Modifiers::default())}
        fn go(&mut self,p:Pos2){self.frame(vec![Event::PointerMoved(p)],Modifiers::default())}
        fn press(&mut self,p:Pos2){self.go(p);self.button(p,true);}
        fn points(&self)->Vec<Vec3>{
            let c=self.ctx.scene.node(self.target.node).unwrap().component_by_id(self.target.component).unwrap();
            let kind=self.ctx.schemas.get(&c.type_id).unwrap().property(&self.target.field).unwrap().element_kind.unwrap();
            geometry::decode(c.get(&self.target.field).unwrap(),kind).unwrap()
        }
    }
    #[test]fn actual_pointer_preview_release_undo_and_z_preservation(){
        let mut h=Harness::line();let original=h.points();
        h.press(pos2(220.,200.));h.go(pos2(240.,180.));
        assert!(h.edit.dragging());assert_eq!(h.points(),original);assert_eq!(h.ctx.history.len(),0);
        assert_eq!(h.edit.drag.as_ref().unwrap().draft.as_ref().unwrap()[0],Vec3::new(40.,20.,7.));
        h.button(pos2(250.,170.),false);
        assert_eq!(h.points()[0],Vec3::new(50.,30.,7.));assert_eq!(h.ctx.history.len(),1);
        h.ctx.undo();assert_eq!(h.points(),original);
        h.ctx.redo();assert_eq!(h.points()[0],Vec3::new(50.,30.,7.));
    }
    #[test]fn actual_shift_click_inserts_then_appends_with_z(){
        let mut h=Harness::line();let shift=Modifiers{shift:true,..Default::default()};
        h.go(pos2(250.,200.));h.button_mod(pos2(250.,200.),true,shift);h.button_mod(pos2(250.,200.),false,shift);
        assert_eq!(h.points()[1],Vec3::new(50.,0.,9.));assert_eq!(h.ctx.history.len(),1);
        h.go(pos2(320.,180.));h.button_mod(pos2(320.,180.),true,shift);h.button_mod(pos2(320.,180.),false,shift);
        assert_eq!(h.points()[3],Vec3::new(120.,20.,11.));assert_eq!(h.ctx.history.len(),2);
    }
    #[test]fn invalid_polygon_or_stale_scene_never_commits(){
        let square=vec![Vec3::new(0.,0.,0.),Vec3::new(80.,0.,0.),Vec3::new(80.,80.,0.),Vec3::new(0.,80.,0.)];
        let mut h=Harness::new("cc.PolygonCollider2D",ValueKind::Vec2,square.clone(),true);
        h.press(pos2(200.,200.));h.go(pos2(300.,160.));h.button(pos2(300.,160.),false);
        assert_eq!(h.points(),square);assert_eq!(h.ctx.history.len(),0);
        h.press(pos2(200.,200.));h.go(pos2(180.,220.));assert!(h.edit.dragging());
        h.ctx.execute(Box::new(SetProperty::new(h.target.node,h.target.component,"offset",Value::Vec2(Vec2::new(4.,5.)))));
        h.button(pos2(170.,230.),false);
        assert_eq!(h.points(),square);assert_eq!(h.ctx.history.len(),1);
    }
    #[test]fn focus_loss_readonly_and_world_space(){
        let mut h=Harness::line();h.ctx.scene.node_mut(h.target.node).unwrap().position=Vec3::new(100.,50.,0.);
        h.ctx.scene.node_mut(h.target.node).unwrap().component_by_id_mut(h.target.component).unwrap().props.insert("worldSpace".into(),Value::Bool(true));
        assert_eq!(h.edit.current(&h.ctx).unwrap().frame,Affine2::IDENTITY);
        h.press(pos2(220.,200.));h.go(pos2(240.,180.));assert!(h.edit.dragging());
        h.frame(vec![Event::PointerGone],Modifiers::default());h.button(pos2(240.,180.),false);
        assert_eq!(h.ctx.history.len(),0);
        let mut schema=h.ctx.schemas.get("cc.Line").unwrap().clone();schema.properties[0].readonly=true;h.ctx.schemas.register(schema);
        assert!(h.edit.current(&h.ctx).is_err());
    }
}

//! Explicit single-component physics authoring tool. Preview is ephemeral;
//! one SetProperty is committed on primary release, never per frame.
use egui::{Align2,Color32,FontId,Painter,Pos2,Response,Stroke,Ui,PointerButton,vec2};
use crate::application::{EditorContext,commands::SetProperty};
use crate::domain::{ComponentId,NodeId,Vec2,Value,Scene};
use crate::domain::physics::gizmos::{self,Gizmo,Outline,JointTarget,editing::{self,EditHandle,EditKind}};

#[derive(Default)]
pub(super) struct PhysicsEdit{
    pub(super) enabled:bool,
    target:Option<(NodeId,ComponentId)>,
    kind:Option<EditKind>,
    drag:Option<Drag>,
}
struct Drag{
    target:(NodeId,ComponentId),
    handle:EditHandle,
    press:Vec2,
    version:u64,
    epoch:u64,
    revision:u64,
    scene:Scene,
    viewport:[Pos2;2],
    draft:Option<Value>,
}
impl PhysicsEdit{
    pub(super) fn cancel_authoring_gesture(&mut self){self.drag=None;}
    fn current(&self,ctx:&EditorContext)->Option<((NodeId,ComponentId),EditHandle)>{
        let target=self.target?;
        if ctx.selection.nodes()!=[target.0]||!ctx.editor_can_select(target.0){return None;}
        if ctx.asset_identity_busy(){return None;}
        let c=ctx.scene.node(target.0)?.component_by_id(target.1)?;
        let kind=self.kind?;
        if let Some(p)=ctx.schemas.get(&c.type_id).and_then(|s|s.property(kind.property())){
            if p.readonly||p.hidden{return None;}
        }
        let handle=editing::handle(&ctx.scene,target.0,c,ctx.schemas.get(&c.type_id),self.kind?)?;
        Some((target,handle))
    }
    pub(super) fn dragging(&self)->bool{self.drag.is_some()}
    pub(super) fn toolbar(&mut self,ui:&mut Ui,ctx:&EditorContext,transform_drag:bool){
        ui.add_enabled_ui(!transform_drag&&!self.dragging(),|ui|{
            ui.toggle_value(&mut self.enabled,"Edit Physics")
                .on_hover_text("Edit one collider or joint property. Drag handle; release to commit; Esc cancels.");
        });
        if !self.enabled{self.drag=None;return;}
        let candidates=match ctx.selection.nodes(){
            [id] if ctx.editor_can_select(*id)=>ctx.scene.node(*id).map(|n|n.components.iter().filter(|c|!editing::kinds(&c.type_id).is_empty())
                .map(|c|((*id,c.id),c.type_id.as_str())).collect::<Vec<_>>()).unwrap_or_default(),
            _=>vec![],
        };
        if !candidates.iter().any(|(id,_)|Some(*id)==self.target){self.target=candidates.first().map(|(id,_)|*id);self.kind=None;self.drag=None;}
        ui.add_enabled_ui(!self.dragging(),|ui|{
            let title=candidates.iter().find(|(id,_)|Some(*id)==self.target).map(|(_,name)|name.trim_start_matches("cc.")).unwrap_or("Select a physics component");
            egui::ComboBox::from_id_salt("physics-edit-component").selected_text(title).show_ui(ui,|ui|{
                for (id,name) in &candidates{
                    if ui.selectable_value(&mut self.target,Some(*id),format!("{} #{}",name.trim_start_matches("cc."),id.1.0)).changed(){self.kind=None;}
                }
            });
            if let Some((_,name))=candidates.iter().find(|(id,_)|Some(*id)==self.target){
                let kinds=editing::kinds(name);
                if !self.kind.is_some_and(|k|kinds.contains(&k)){self.kind=kinds.first().copied();}
                for &kind in kinds{ui.selectable_value(&mut self.kind,Some(kind),kind.property());}
            }
        });
        if self.current(ctx).is_none(){ui.label(egui::RichText::new("No editable planar handle").small().weak());}
    }
    pub(super) fn paint(&self,painter:&Painter,ctx:&EditorContext,to_screen:&dyn Fn(Vec2)->Pos2){
        if !self.enabled{return;}
        let Some((target,handle))=self.current(ctx)else{return;};
        let color=Color32::from_rgb(100,220,255);
        let stroke=Stroke::new(1.8,color);
        let screen=|p:Vec2|{let p=to_screen(p);(p.x.is_finite()&&p.y.is_finite()).then_some(p)};
        let mut point=handle.position;
        if let Some(d)=&self.drag{
            if d.target==target&&d.version==ctx.history.version()&&d.handle==handle&&d.epoch==ctx.scene_document_epoch()&&d.revision==ctx.editor_node_state_revision()&&d.scene==ctx.scene {
                if let Some(value)=&d.draft{
                    if let Some(c)=ctx.scene.node(target.0).and_then(|n|n.component_by_id(target.1)){
                        let mut draft=c.clone();
                        draft.props.insert(handle.kind.property().into(),value.clone());
                        let schema=ctx.schemas.get(&c.type_id);
                        if let Some(h)=editing::handle(&ctx.scene,target.0,&draft,schema,handle.kind){point=h.position;}
                        let line=|points:Vec<Vec2>|{
                            if let Some(points)=points.into_iter().map(screen).collect::<Option<Vec<_>>>() {
                                painter.add(egui::Shape::closed_line(points,stroke));
                            }
                        };
                        match gizmos::project(&ctx.scene,target.0,&draft,schema){
                            Some(Gizmo::Collider{outline:Outline::Box{corners,..},..})=>line(corners.to_vec()),
                            Some(Gizmo::Collider{outline:Outline::Circle{center,radius},..})=>line((0..64).map(|i|{
                                let a=i as f64*std::f64::consts::TAU/64.;
                                Vec2::new(center.x+radius*a.cos(),center.y+radius*a.sin())
                            }).collect()),
                            Some(Gizmo::Joint{anchor,target:JointTarget::Body(other)|JointTarget::World(other),..})=>{
                                if let (Some(a),Some(b))=(screen(anchor),screen(other)){painter.line_segment([a,b],stroke);}
                            }
                            _=>{}
                        }
                    }
                }
            }
        }
        if let Some(p)=screen(point){
            painter.rect_filled(egui::Rect::from_center_size(p,vec2(11.,11.)),2.,color);
            painter.text(p+vec2(9.,-8.),Align2::LEFT_BOTTOM,handle.kind.property(),FontId::proportional(11.),color);
        }
    }
    /// Consume primary drag events in edit mode; never fall through to the
    /// transform tool. Click selection and pan/zoom retain normal behavior.
    pub(super) fn input(&mut self,ui:&Ui,resp:&Response,ctx:&mut EditorContext,
        to_screen:&dyn Fn(Vec2)->Pos2,to_world:&dyn Fn(Pos2)->Vec2)->bool{
        if !self.enabled{self.drag=None;return false;}
        // Lost capture/focus is cancellation, not a successful release.
        if ui.input(|i|!i.focused||i.key_pressed(egui::Key::Escape)
            ||i.events.iter().any(|event|matches!(event,egui::Event::PointerGone))){
            self.drag=None;
            return true;
        }
        let current=self.current(ctx);
        let viewport=[to_screen(Vec2::default()),to_screen(Vec2::new(1.,1.))];
        if self.drag.as_ref().is_some_and(|d|d.version!=ctx.history.version()
            ||d.epoch!=ctx.scene_document_epoch()||d.revision!=ctx.editor_node_state_revision()||d.scene!=ctx.scene
            ||current!=Some((d.target,d.handle))||d.viewport!=viewport){
            self.drag=None;
        }
        let started=resp.drag_started_by(PointerButton::Primary);
        let dragged=resp.dragged_by(PointerButton::Primary);
        let stopped=resp.drag_stopped_by(PointerButton::Primary);
        if started{
            if let (Some((target,handle)),Some(press))=(current,ui.input(|i|i.pointer.press_origin())){
                let p=to_screen(handle.position);
                if p.x.is_finite()&&p.y.is_finite()&&p.distance(press)<=10.0{
                    self.drag=Some(Drag{target,handle,press:to_world(press),version:ctx.history.version(),epoch:ctx.scene_document_epoch(),revision:ctx.editor_node_state_revision(),scene:ctx.scene.clone(),viewport,draft:None});
                }
            }
        }
        if dragged||stopped{
            if let Some(d)=&mut self.drag{
                if let Some(p)=ui.ctx().pointer_interact_pos(){
                    let now=to_world(p);
                    d.draft=if now==d.press{None}else{d.handle.value_at(Vec2::new(d.handle.position.x+now.x-d.press.x,
                        d.handle.position.y+now.y-d.press.y))};
                }else{d.draft=None;}
                ui.ctx().request_repaint();
            }
        }
        if stopped{
            if let Some(d)=self.drag.take(){
                if let Some(value)=d.draft.filter(|_|ui.input(|i|i.pointer.button_released(PointerButton::Primary))){
                    let original=d.handle.value_at(d.handle.position);
                    if original.as_ref()!=Some(&value){
                        ctx.execute(Box::new(SetProperty::new(d.target.0,d.target.1,d.handle.kind.property(),value)));
                    }
                }
            }
        }else if !ui.input(|i|i.pointer.button_down(PointerButton::Primary)){self.drag=None;}
        started||dragged||stopped
    }
}


#[cfg(test)]
mod input_tests {
    use super::*;
    use crate::application::profile::EditorProfile;
    use crate::domain::{Component,Vec3};
    use crate::infrastructure::fs_repos::{FsSceneRepository,FsAssetRepository,ProjectPaths};
    use egui::{Event,RawInput,Rect,pos2,Modifiers,Sense};

    // Drive the actual egui Response and production PhysicsEdit input handler
    // in a windowless frame. No simulated commands stand in for pointer input.
    struct Harness {
        egui:egui::Context,
        ctx:EditorContext,
        edit:PhysicsEdit,
        node:NodeId,
        component:ComponentId,
        origin:Pos2,
    }
    impl Harness {
        fn new(class:&str,kind:EditKind,props:impl IntoIterator<Item=(&'static str,Value)>)->Self{
            let paths=ProjectPaths{root:std::env::temp_dir()};
            let mut ctx=EditorContext::new(EditorProfile::default(),
                Box::new(FsSceneRepository{paths:paths.clone()}),
                Box::new(FsAssetRepository{paths,types:Default::default(),max_entries:0}));
            let node=ctx.scene.create_node(ctx.scene.root,"Physics",None).unwrap();
            let component=ComponentId(ctx.scene.alloc_id());
            ctx.scene.node_mut(node).unwrap().components.push(Component{
                id:component,type_id:class.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()
            });
            ctx.selection.select_node(node);
            let mut h=Self{egui:egui::Context::default(),ctx,edit:PhysicsEdit{
                enabled:true,target:Some((node,component)),kind:Some(kind),drag:None
            },node,component,origin:pos2(200.,200.)};
            h.frame(vec![]);
            h
        }
        fn frame(&mut self,events:Vec<Event>){
            let origin=self.origin;
            let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(500.,500.))),
                events,focused:true,..Default::default()};
            let ctx=&mut self.ctx;let edit=&mut self.edit;
            let mut output=self.egui.run_ui(input,|ui|{
                let (_,response)=ui.allocate_exact_size(vec2(450.,450.),Sense::click_and_drag());
                edit.input(ui,&response,ctx,&|p|origin+vec2(p.x as f32,-p.y as f32),
                    &|p|Vec2::new(f64::from(p.x-origin.x),f64::from(origin.y-p.y)));
            });
            // This fixture has no painter/texture backend: explicitly discard
            // texture uploads rather than dropping an unapplied TexturesDelta.
            output.textures_delta.clear();
        }
        fn button(&mut self,p:Pos2,pressed:bool){
            self.frame(vec![Event::PointerMoved(p),Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::default()}]);
        }
        fn move_to(&mut self,p:Pos2){self.frame(vec![Event::PointerMoved(p)]);}
        fn start(&mut self,p:Pos2){self.move_to(p);self.button(p,true);}
        fn escape(&mut self){
            self.frame(vec![Event::Key{key:egui::Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::default()}]);
            self.frame(vec![Event::Key{key:egui::Key::Escape,physical_key:None,pressed:false,repeat:false,modifiers:Modifiers::default()}]);
        }
        fn property(&self,name:&str)->Option<Value>{
            self.ctx.scene.node(self.node).unwrap().component_by_id(self.component).unwrap().get(name).cloned()
        }
        fn radius()->Self{Self::new("cc.CircleCollider2D",EditKind::Radius,[("radius",Value::Float(20.))])}
    }

    #[test]
    fn pointer_drag_previews_then_commits_exactly_one_undo_step(){
        let mut h=Harness::radius();
        h.start(pos2(220.,200.));
        h.move_to(pos2(230.,200.));
        assert!(h.edit.dragging(),"actual egui primary drag must capture handle");
        assert_eq!(h.property("radius"),Some(Value::Float(20.)));
        assert_eq!(h.ctx.history.len(),0);
        assert_eq!(h.edit.drag.as_ref().unwrap().draft,Some(Value::Float(30.)));
        h.move_to(pos2(240.,200.));
        h.button(pos2(250.,200.),false);
        assert!(!h.edit.dragging());
        assert_eq!(h.property("radius"),Some(Value::Float(50.)));
        assert_eq!(h.ctx.history.len(),1);
        assert_eq!(h.ctx.scene.node(h.node).unwrap().position,Vec3::ZERO);
        h.ctx.undo();assert_eq!(h.property("radius"),Some(Value::Float(20.)));
        h.ctx.redo();assert_eq!(h.property("radius"),Some(Value::Float(50.)));
    }

    #[test]
    fn escape_pointer_loss_and_viewport_change_discard_preview(){
        for cancel in 0..3{
            let mut h=Harness::radius();
            h.start(pos2(220.,200.));h.move_to(pos2(240.,200.));
            assert!(h.edit.dragging());
            match cancel{
                0=>h.escape(),
                1=>h.frame(vec![Event::PointerGone]),
                _=>{h.origin=pos2(210.,200.);h.frame(vec![]);}
            }
            assert!(!h.edit.dragging(),"cancel case {cancel}");
            h.button(pos2(250.,200.),false);
            assert_eq!(h.property("radius"),Some(Value::Float(20.)));
            assert_eq!(h.ctx.history.len(),0);
        }
    }

    #[test]
    fn stale_history_or_selection_never_commits_captured_value(){
        for selection_changed in [false,true]{
            let mut h=Harness::radius();
            h.start(pos2(220.,200.));h.move_to(pos2(240.,200.));
            assert!(h.edit.dragging());
            if selection_changed{h.ctx.selection.clear();}
            else{h.ctx.execute(Box::new(SetProperty::new(h.node,h.component,"radius",Value::Float(35.))));}
            h.button(pos2(250.,200.),false);
            assert!(!h.edit.dragging());
            assert_eq!(h.property("radius"),Some(Value::Float(if selection_changed{20.}else{35.})));
            assert_eq!(h.ctx.history.len(),usize::from(!selection_changed));
        }
    }

    #[test]
    fn invalid_extent_and_off_handle_drag_do_not_write_history(){
        let mut h=Harness::new("cc.BoxCollider2D",EditKind::Size,[("size",Value::Vec2(Vec2::new(40.,40.)))]);
        h.start(pos2(220.,180.));h.move_to(pos2(180.,220.));
        assert!(h.edit.dragging());
        assert!(h.edit.drag.as_ref().unwrap().draft.is_none());
        h.button(pos2(180.,220.),false);
        assert_eq!(h.property("size"),Some(Value::Vec2(Vec2::new(40.,40.))));
        h.start(pos2(300.,300.));h.move_to(pos2(350.,350.));
        assert!(!h.edit.dragging());h.button(pos2(350.,350.),false);
        assert_eq!(h.ctx.history.len(),0);
    }

    #[test]
    fn connected_world_anchor_commits_property_not_node_transform(){
        let mut h=Harness::new("cc.SpringJoint2D",EditKind::ConnectedAnchor,[("connectedAnchor",Value::Vec2(Vec2::new(20.,10.)))]);
        let id=ComponentId(h.ctx.scene.alloc_id());
        h.ctx.scene.node_mut(h.node).unwrap().components.push(Component{id,type_id:"cc.RigidBody2D".into(),enabled:true,props:Default::default()});
        h.start(pos2(220.,190.));h.move_to(pos2(240.,170.));
        assert!(h.edit.dragging());
        assert_eq!(h.property("connectedAnchor"),Some(Value::Vec2(Vec2::new(20.,10.))));
        h.button(pos2(250.,160.),false);
        assert_eq!(h.property("connectedAnchor"),Some(Value::Vec2(Vec2::new(50.,40.))));
        assert_eq!(h.ctx.history.len(),1);
        assert_eq!(h.ctx.scene.node(h.node).unwrap().position,Vec3::ZERO);
        h.ctx.undo();assert_eq!(h.property("connectedAnchor"),Some(Value::Vec2(Vec2::new(20.,10.))));
    }
}

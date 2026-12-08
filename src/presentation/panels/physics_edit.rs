//! Explicit single-component physics authoring tool. Preview is ephemeral;
//! one SetProperty is committed on primary release, never per frame.
use egui::{Align2,Color32,FontId,Painter,Pos2,Response,Stroke,Ui,PointerButton,vec2};
use crate::application::{EditorContext,commands::SetProperty};
use crate::domain::{ComponentId,NodeId,Vec2,Value};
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
    draft:Option<Value>,
}
impl PhysicsEdit{
    fn current(&self,ctx:&EditorContext)->Option<((NodeId,ComponentId),EditHandle)>{
        let target=self.target?;
        if ctx.selection.nodes()!=[target.0]{return None;}
        let c=ctx.scene.node(target.0)?.component_by_id(target.1)?;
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
            [id]=>ctx.scene.node(*id).map(|n|n.components.iter().filter(|c|!editing::kinds(&c.type_id).is_empty())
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
            if d.target==target&&d.version==ctx.history.version()&&d.handle==handle {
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
        if ui.input(|i|i.key_pressed(egui::Key::Escape)){
            self.drag=None;
            return true;
        }
        let current=self.current(ctx);
        if self.drag.as_ref().is_some_and(|d|d.version!=ctx.history.version()||current!=Some((d.target,d.handle))){
            self.drag=None;
        }
        let started=resp.drag_started_by(PointerButton::Primary);
        let dragged=resp.dragged_by(PointerButton::Primary);
        let stopped=resp.drag_stopped_by(PointerButton::Primary);
        if started{
            if let (Some((target,handle)),Some(press))=(current,ui.input(|i|i.pointer.press_origin())){
                let p=to_screen(handle.position);
                if p.x.is_finite()&&p.y.is_finite()&&p.distance(press)<=10.0{
                    self.drag=Some(Drag{target,handle,press:to_world(press),version:ctx.history.version(),draft:None});
                }
            }
        }
        if dragged||stopped{
            if let Some(d)=&mut self.drag{
                if let Some(p)=ui.ctx().pointer_interact_pos(){
                    let now=to_world(p);
                    d.draft=d.handle.value_at(Vec2::new(d.handle.position.x+now.x-d.press.x,
                        d.handle.position.y+now.y-d.press.y));
                }else{d.draft=None;}
                ui.ctx().request_repaint();
            }
        }
        if stopped{
            if let Some(d)=self.drag.take(){
                if let Some(value)=d.draft{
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

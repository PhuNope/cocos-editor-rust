//! Scene-only physics overlay. Pure authoring geometry comes from Domain.
use egui::{Align2,Color32,FontId,Painter,Pos2,Stroke,vec2};
use crate::domain::{Scene,SchemaRegistry,NodeId,Vec2};
use crate::domain::physics::gizmos::{self,Gizmo,Outline,JointTarget};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) enum PhysicsGizmoMode { Off, #[default] Selected, All }
impl PhysicsGizmoMode{
    pub(super) fn label(self)->&'static str{match self{Self::Off=>"Off",Self::Selected=>"Selected",Self::All=>"All"}}
}

pub(super) fn draw(painter:&Painter,scene:&Scene,schemas:&SchemaRegistry,ids:&[NodeId],
    selected:impl Fn(NodeId)->bool,mode:PhysicsGizmoMode,to_screen:&dyn Fn(Vec2)->Pos2,zoom:f32){
    if mode==PhysicsGizmoMode::Off{return;}
    let screen=|p:Vec2|{let s=to_screen(p);(s.x.is_finite()&&s.y.is_finite()).then_some(s)};
    for id in ids {
        let is_selected=selected(*id);
        if mode==PhysicsGizmoMode::Selected&&!is_selected{continue;}
        let Some(node)=scene.node(*id)else{continue};
        let active=scene.active_in_hierarchy(*id);
        for c in &node.components{
            if !gizmos::COMPONENTS.contains(&c.type_id.as_str()){continue;}
            if (!active||!c.enabled)&&!is_selected{continue;}
            let Some(g)=gizmos::project(scene,*id,c,schemas.get(&c.type_id))else{continue};
            let tint=|color:Color32|if active&&c.enabled{color}else{color.gamma_multiply(0.35)};
            let stroke=|color|Stroke::new(if is_selected{1.8}else{1.0},tint(color));
            let green=Color32::from_rgb(75,210,145);let gold=Color32::from_rgb(240,190,80);
            let blue=Color32::from_rgb(100,180,255);let red=Color32::from_rgb(245,100,90);
            let marker=|p:Pos2,color|{painter.circle_stroke(p,4.0,stroke(color));};
            let segment=|a:Vec2,b:Vec2,color|{if let (Some(a),Some(b))=(screen(a),screen(b)){painter.line_segment([a,b],stroke(color));}};
            let caption=|p:Pos2,text:&str,color|{painter.text(p+vec2(7.0,-7.0),Align2::LEFT_BOTTOM,text,FontId::proportional(10.0),tint(color));};
            match g{
                Gizmo::Body{origin,kind}=>if let Some(p)=screen(origin){
                    painter.line_segment([p-vec2(5.,0.),p+vec2(5.,0.)],stroke(blue));
                    painter.line_segment([p-vec2(0.,5.),p+vec2(0.,5.)],stroke(blue));
                    if is_selected{caption(p,match kind{0=>"Static",1=>"Kinematic",2=>"Dynamic",3=>"Animated",_=>"Body"},blue);}
                },
                Gizmo::Collider{outline,origin,sensor}=>{
                    let color=if sensor{gold}else{green};
                    let center=match outline{
                        Outline::Box{corners,center}=>{
                            let points=corners.into_iter().map(screen).collect::<Option<Vec<_>>>();
                            if let Some(points)=points{painter.add(egui::Shape::closed_line(points,stroke(color)));}
                            center
                        }
                        Outline::Circle{center,radius}=>{
                            let r=radius as f32*zoom;
                            // A bounded polyline avoids asking tessellator to
                            // subdivide arbitrarily huge authored circles.
                            if r.is_finite()&&r>0.0{
                                let points=(0..64).map(|i|{
                                    let a=i as f64*std::f64::consts::TAU/64.;
                                    screen(Vec2::new(center.x+radius*a.cos(),center.y+radius*a.sin()))
                                }).collect::<Option<Vec<_>>>();
                                if let Some(points)=points{painter.add(egui::Shape::closed_line(points,stroke(color)));}
                            }
                            center
                        }
                    };
                    if is_selected{
                        segment(origin,center,color);
                        if let Some(p)=screen(center){marker(p,color);if sensor{caption(p,"Sensor",color);}}
                    }
                }
                Gizmo::Joint{anchor,target,axis,limits}=>{
                    if let Some(p)=screen(anchor){
                        marker(p,gold);
                        match target{
                            JointTarget::Body(point)|JointTarget::World(point)=>{
                                segment(anchor,point,gold);
                                if let Some(q)=screen(point){marker(q,gold);}
                                if is_selected&&matches!(target,JointTarget::World(_)){if let Some(q)=screen(point){caption(q,"World anchor",gold);}}
                            }
                            JointTarget::Missing=>caption(p,"Missing joint endpoint",red),
                        }
                        if let Some(axis)=axis{
                            let axis_point=|distance:f64|Vec2::new(anchor.x+axis.x*distance,anchor.y+axis.y*distance);
                            if let Some([lo,hi])=limits{
                                segment(axis_point(lo),axis_point(hi),blue);
                                for t in [lo,hi]{if let Some(q)=screen(axis_point(t)){marker(q,blue);}}
                            }else if zoom.is_finite()&&zoom>0.0{
                                let len=40.0/f64::from(zoom);segment(axis_point(-len),axis_point(len),blue);
                            }
                        }
                        if is_selected{caption(p,c.type_id.trim_start_matches("cc."),gold);}
                    }
                }
                Gizmo::Mouse{origin}=>if let Some(p)=screen(origin){marker(p,gold);if is_selected{caption(p,"MouseJoint (runtime target)",gold);}},
                Gizmo::Unprojectable{origin}=>if let Some(p)=screen(origin){marker(p,red);if is_selected{caption(p,"Physics projection unavailable",red);}},
            }
        }
    }
}

//! Read-only planar authoring geometry. No renderer or native handles.
//! Rigid pose deliberately excludes world scale from joint anchors.
use crate::domain::{Affine2,Component,ComponentSchema,NodeId,Scene,Value,Vec2};
use super::PERSISTENT_JOINTS;

pub const COMPONENTS:&[&str]=&["cc.RigidBody2D","cc.BoxCollider2D","cc.CircleCollider2D",
    "cc.DistanceJoint2D","cc.SpringJoint2D","cc.FixedJoint2D","cc.HingeJoint2D",
    "cc.SliderJoint2D","cc.WheelJoint2D","cc.RelativeJoint2D","cc.MouseJoint2D"];

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Outline{
    Box{corners:[Vec2;4],center:Vec2},
    Circle{center:Vec2,radius:f64},
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum JointTarget { Body(Vec2), World(Vec2), Missing }
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Gizmo {
    Body{origin:Vec2,kind:i64},
    Collider{outline:Outline,origin:Vec2,sensor:bool},
    Joint{anchor:Vec2,target:JointTarget,axis:Option<Vec2>,limits:Option<[f64;2]>},
    Mouse{origin:Vec2},
    Unprojectable{origin:Vec2},
}

#[derive(Clone,Copy,Debug,PartialEq)]
struct Pose { origin:Vec2, angle:f64, scale:Vec2 }
impl Pose {
    fn from_world(w:Affine2)->Option<Self>{
        let sx=w.a.hypot(w.b);let sy=w.c.hypot(w.d);
        if ![sx,sy,w.tx,w.ty].iter().all(|v|v.is_finite())||sx<=1e-12||sy<=1e-12{return None;}
        let dot=w.a/sx*w.c/sy+w.b/sx*w.d/sy;
        // Engine decomposition of a sheared matrix is not a rigid planar
        // transform. Refuse to depict it as an exact native solver shape.
        if !dot.is_finite()||dot.abs()>1e-7{return None;}
        let det=w.a/sx*w.d/sy-w.b/sx*w.c/sy;
        let sign=if det<0.0{-1.0}else{1.0};
        Some(Self{origin:Vec2::new(w.tx,w.ty),angle:(w.b*sign).atan2(w.a*sign),scale:Vec2::new(sx,sy)})
    }
    fn point(self,p:Vec2)->Vec2{
        let (s,c)=self.angle.sin_cos();
        Vec2::new(self.origin.x+c*p.x-s*p.y,self.origin.y+s*p.x+c*p.y)
    }
}
fn planar_pose(scene:&Scene,id:NodeId)->Option<Pose>{
    let mut current=id;
    let mut chain=Vec::new();
    for _ in 0..scene.len(){
        if current==scene.root {
            let world=chain.iter().rev().fold(Affine2::IDENTITY,|w,m:&Affine2|w.mul(m));
            return Pose::from_world(world);
        }
        let n=scene.node(current)?;
        if n.rotation.x!=0.0||n.rotation.y!=0.0||!n.rotation.z.is_finite()
            ||!n.scale.z.is_finite()||n.scale.z<=0.0{return None;}
        chain.push(n.local_affine());
        current=n.parent?;
    }
    None
}
fn prop(c:&Component,s:Option<&ComponentSchema>,name:&str)->Option<Value>{
    c.get(name).cloned().or_else(||s.and_then(|s|s.property(name)).map(|p|p.default_value()))
}
fn number(c:&Component,s:Option<&ComponentSchema>,name:&str,default:f64)->f64{
    prop(c,s,name).and_then(|v|v.as_f64()).unwrap_or(default)
}
fn vector(c:&Component,s:Option<&ComponentSchema>,name:&str,default:Vec2)->Vec2{
    prop(c,s,name).and_then(|v|v.as_vec2()).unwrap_or(default)
}
fn flag(c:&Component,s:Option<&ComponentSchema>,name:&str,default:bool)->bool{
    prop(c,s,name).and_then(|v|v.as_bool()).unwrap_or(default)
}
fn finite(p:Vec2)->bool{p.x.is_finite()&&p.y.is_finite()}
fn collider(pose:Pose,c:&Component,s:Option<&ComponentSchema>)->Option<Gizmo>{
    let offset=vector(c,s,"offset",Vec2::default());
    let offset=Vec2::new(offset.x*pose.scale.x,offset.y*pose.scale.y);
    let center=pose.point(offset);
    if !finite(center){return None;}
    let outline=if c.type_id=="cc.CircleCollider2D" {
        let radius=number(c,s,"radius",1.0)*pose.scale.x;
        if !radius.is_finite()||radius<=0.0{return None;}
        Outline::Circle{center,radius}
    }else{
        let size=vector(c,s,"size",Vec2::new(1.0,1.0));
        let x=size.x*pose.scale.x/2.0;let y=size.y*pose.scale.y/2.0;
        if !x.is_finite()||!y.is_finite()||x<=0.0||y<=0.0{return None;}
        let corners=[(-x,-y),(x,-y),(x,y),(-x,y)].map(|(x,y)|pose.point(Vec2::new(offset.x+x,offset.y+y)));
        if !corners.iter().all(|p|finite(*p)){return None;}
        Outline::Box{corners,center}
    };
    Some(Gizmo::Collider{outline,origin:pose.origin,sensor:flag(c,s,"sensor",false)})
}

/// Returns an authoring preview only; runtime physics state and arbitrary
/// plugin transforms are not simulated here.
pub fn project(scene:&Scene,id:NodeId,c:&Component,s:Option<&ComponentSchema>)->Option<Gizmo>{
    let class=c.type_id.as_str();
    if !COMPONENTS.contains(&class){return None;}
    let node=scene.node(id)?;
    let fallback=scene.world_affine(id).apply(Vec2::default());
    let Some(pose)=planar_pose(scene,id) else {
        return finite(fallback).then_some(Gizmo::Unprojectable{origin:fallback});
    };
    match class{
        "cc.RigidBody2D"=>Some(Gizmo::Body{origin:pose.origin,kind:number(c,s,"type",2.0) as i64}),
        "cc.BoxCollider2D"|"cc.CircleCollider2D"=>collider(pose,c,s).or(Some(Gizmo::Unprojectable{origin:pose.origin})),
        "cc.MouseJoint2D"=>Some(Gizmo::Mouse{origin:pose.origin}),
        _ if PERSISTENT_JOINTS.contains(&class)=>{
            let relative=class=="cc.RelativeJoint2D";
            let anchor=pose.point(if relative{Vec2::default()}else{vector(c,s,"anchor",Vec2::default())});
            if !finite(anchor){return Some(Gizmo::Unprojectable{origin:pose.origin});}
            let connected=if relative{Vec2::default()}else{vector(c,s,"connectedAnchor",Vec2::default())};
            let body_count=|id|scene.node(id).map(|n|n.components.iter().filter(|c|c.type_id=="cc.RigidBody2D").count()).unwrap_or(0);
            let target=if body_count(id)!=1{JointTarget::Missing}else{
                match prop(c,s,"connectedBody"){
                    None|Some(Value::Null)|Some(Value::Node(None)) if finite(connected)=>JointTarget::World(connected),
                    Some(Value::Node(Some(other))) if other!=node.id&&body_count(other)==1=>
                        planar_pose(scene,other).map(|p|p.point(connected)).filter(|p|finite(*p)).map(JointTarget::Body).unwrap_or(JointTarget::Missing),
                    _=>JointTarget::Missing,
                }
            };
            let axis=if matches!(class,"cc.SliderJoint2D"|"cc.WheelJoint2D"){
                let angle=number(c,s,"angle",if class=="cc.WheelJoint2D"{90.0}else{0.0}).to_radians()+pose.angle;
                angle.is_finite().then(||Vec2::new(angle.cos(),angle.sin()))
            }else{None};
            let limits=if class=="cc.SliderJoint2D"&&flag(c,s,"enableLimit",false){
                let a=number(c,s,"lowerLimit",0.0);let b=number(c,s,"upperLimit",0.0);
                (a.is_finite()&&b.is_finite()&&a<=b).then_some([a,b])
            }else{None};
            Some(Gizmo::Joint{anchor,target,axis,limits})
        }
        _=>None,
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::domain::{ComponentId,Vec3};
    fn component(kind:&str,props:impl IntoIterator<Item=(&'static str,Value)>)->Component{
        Component{id:ComponentId(99),type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()}
    }
    fn near(a:Vec2,b:Vec2){assert!((a.x-b.x).abs()<1e-8&&(a.y-b.y).abs()<1e-8,"{a:?} != {b:?}");}
    #[test]
    fn circle_remains_circle_and_offset_rotates_after_absolute_scale(){
        let mut scene=Scene::new("Test");
        let n=scene.create_node(scene.root,"N",None).unwrap();
        let node=scene.node_mut(n).unwrap();
        node.position=Vec3::new(10.,20.,0.);node.rotation.z=90.;node.scale=Vec3::new(-2.,3.,1.);
        let c=component("cc.CircleCollider2D",[("radius",Value::Float(4.)),("offset",Value::Vec2(Vec2::new(1.,2.)))]);
        let Some(Gizmo::Collider{outline:Outline::Circle{center,radius},..})=project(&scene,n,&c,None) else {panic!("expected circle")};
        near(center,Vec2::new(4.,22.));assert_eq!(radius,8.);
    }
    #[test]
    fn box_uses_scaled_half_extents_and_rotated_center(){
        let mut scene=Scene::new("Test");let n=scene.create_node(scene.root,"N",None).unwrap();
        let node=scene.node_mut(n).unwrap();node.scale=Vec3::new(2.,3.,1.);
        let c=component("cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(4.,6.))),("offset",Value::Vec2(Vec2::new(1.,2.)))]);
        let Some(Gizmo::Collider{outline:Outline::Box{corners,center},..})=project(&scene,n,&c,None) else {panic!("expected box")};
        near(center,Vec2::new(2.,6.));near(corners[0],Vec2::new(-2.,-3.));near(corners[2],Vec2::new(6.,15.));
    }
    #[test]
    fn joint_anchors_do_not_inherit_scale_and_missing_target_is_not_origin(){
        let mut scene=Scene::new("Test");let n=scene.create_node(scene.root,"N",None).unwrap();
        let node=scene.node_mut(n).unwrap();node.scale=Vec3::new(4.,5.,1.);node.rotation.z=90.;
        node.components.push(component("cc.RigidBody2D",[]));
        let mut c=component("cc.SliderJoint2D",[("anchor",Value::Vec2(Vec2::new(2.,0.))),("connectedAnchor",Value::Vec2(Vec2::new(3.,4.)))]);
        let Some(Gizmo::Joint{anchor,target,..})=project(&scene,n,&c,None) else {panic!("expected joint")};
        near(anchor,Vec2::new(0.,2.));assert_eq!(target,JointTarget::World(Vec2::new(3.,4.)));
        c.props.insert("connectedBody".into(),Value::Node(Some(NodeId(999))));
        assert!(matches!(project(&scene,n,&c,None),Some(Gizmo::Joint{target:JointTarget::Missing,..})));
    }
    #[test]
    fn shear_and_nonplanar_transforms_are_not_drawn_as_native_geometry(){
        let mut scene=Scene::new("Test");let p=scene.create_node(scene.root,"P",None).unwrap();let n=scene.create_node(p,"N",None).unwrap();
        scene.node_mut(p).unwrap().scale=Vec3::new(2.,3.,1.);
        scene.node_mut(n).unwrap().rotation.z=45.;
        let c=component("cc.CircleCollider2D",[]);
        assert!(matches!(project(&scene,n,&c,None),Some(Gizmo::Unprojectable{..})));
        scene.node_mut(n).unwrap().rotation=Vec3::new(30.,0.,0.);
        assert!(matches!(project(&scene,n,&c,None),Some(Gizmo::Unprojectable{..})));
    }
}

pub mod editing;

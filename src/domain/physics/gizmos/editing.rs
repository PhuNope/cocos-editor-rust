//! Pure authoring edit handles; no scene mutation or UI dependency.
use super::{Pose,planar_pose,project,prop,finite,Gizmo,Outline,JointTarget};
use crate::domain::{Component,ComponentSchema,NodeId,Scene,Value,Vec2};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EditKind { Offset, Size, Radius, Anchor, ConnectedAnchor }
impl EditKind {
    pub fn property(self)->&'static str {match self{
        Self::Offset=>"offset",Self::Size=>"size",Self::Radius=>"radius",
        Self::Anchor=>"anchor",Self::ConnectedAnchor=>"connectedAnchor",
    }}
}
pub fn kinds(class:&str)->&'static [EditKind] {
    use EditKind::*;
    match class {
        "cc.BoxCollider2D"=>&[Offset,Size],
        "cc.CircleCollider2D"=>&[Offset,Radius],
        "cc.DistanceJoint2D"|"cc.SpringJoint2D"|"cc.FixedJoint2D"|"cc.HingeJoint2D"|
        "cc.SliderJoint2D"|"cc.WheelJoint2D"=>&[Anchor,ConnectedAnchor],
        _=>&[],
    }
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct EditHandle{
    pub kind:EditKind,
    pub position:Vec2,
    frame:Pose,
}
impl EditHandle{
    /// Convert a world point back into the authored property. Size is the
    /// positive local corner about a fixed center. Radius uses circle X
    /// scale; anchors use unit scale. Invalid/negative extents are rejected.
    pub fn value_at(self,world:Vec2)->Option<Value>{
        if !finite(world){return None;}
        let x=world.x-self.frame.origin.x;
        let y=world.y-self.frame.origin.y;
        let (s,c)=self.frame.angle.sin_cos();
        let p=Vec2::new((c*x+s*y)/self.frame.scale.x,(-s*x+c*y)/self.frame.scale.y);
        if !finite(p){return None;}
        match self.kind{
            EditKind::Size=>{
                let size=Vec2::new(p.x*2.,p.y*2.);
                (finite(size)&&size.x>0.&&size.y>0.).then_some(Value::Vec2(size))
            }
            EditKind::Radius=>{
                let radius=p.x.hypot(p.y);
                (radius.is_finite()&&radius>0.).then_some(Value::Float(radius))
            }
            _=>Some(Value::Vec2(p)),
        }
    }
}
pub fn handle(scene:&Scene,node:NodeId,c:&Component,schema:Option<&ComponentSchema>,kind:EditKind)->Option<EditHandle>{
    if !kinds(&c.type_id).contains(&kind){return None;}
    let mut frame=planar_pose(scene,node)?;
    let position=match (kind,project(scene,node,c,schema)?){
        (EditKind::Offset,Gizmo::Collider{outline,..})=>match outline{
            Outline::Box{center,..}|Outline::Circle{center,..}=>center,
        },
        (EditKind::Size,Gizmo::Collider{outline:Outline::Box{corners,center},..})=>{
            frame.origin=center;corners[2]
        }
        (EditKind::Radius,Gizmo::Collider{outline:Outline::Circle{center,radius},..})=>{
            frame.origin=center;frame.angle=0.;frame.scale.y=frame.scale.x;
            Vec2::new(center.x+radius,center.y)
        }
        (EditKind::Anchor,Gizmo::Joint{anchor,target,..}) if target!=JointTarget::Missing=>{
            frame.scale=Vec2::new(1.,1.);anchor
        }
        (EditKind::ConnectedAnchor,Gizmo::Joint{target,..})=>{
            frame=match target{
                JointTarget::World(_)=>Pose{origin:Vec2::default(),angle:0.,scale:Vec2::new(1.,1.)},
                JointTarget::Body(_)=>match prop(c,schema,"connectedBody"){
                    Some(Value::Node(Some(other)))=>planar_pose(scene,other)?,
                    _=>return None,
                },
                JointTarget::Missing=>return None,
            };
            frame.scale=Vec2::new(1.,1.);
            match target{JointTarget::World(p)|JointTarget::Body(p)=>p,JointTarget::Missing=>return None}
        }
        _=>return None,
    };
    finite(position).then_some(EditHandle{kind,position,frame})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::domain::{ComponentId,Vec3};
    fn comp(kind:&str,props:impl IntoIterator<Item=(&'static str,Value)>)->Component{
        Component{id:ComponentId(99),type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()}
    }
    fn near(v:Value,x:f64,y:f64){
        let p=v.as_vec2().unwrap();assert!((p.x-x).abs()<1e-8&&(p.y-y).abs()<1e-8,"{p:?}");
    }
    #[test]
    fn offset_and_size_inverse_use_rotated_absolute_scale(){
        let mut scene=Scene::new("Test");let n=scene.create_node(scene.root,"N",None).unwrap();
        let node=scene.node_mut(n).unwrap();node.position=Vec3::new(10.,20.,0.);
        node.scale=Vec3::new(-2.,3.,1.);node.rotation.z=90.;
        let c=comp("cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(4.,6.))),("offset",Value::Vec2(Vec2::new(1.,2.)))]);
        let offset=handle(&scene,n,&c,None,EditKind::Offset).unwrap();
        near(offset.value_at(offset.position).unwrap(),1.,2.);
        near(offset.value_at(Vec2::new(1.,24.)).unwrap(),2.,3.);
        let size=handle(&scene,n,&c,None,EditKind::Size).unwrap();
        near(size.value_at(size.position).unwrap(),4.,6.);
        near(size.value_at(Vec2::new(-8.,28.)).unwrap(),6.,8.);
        assert!(size.value_at(Vec2::new(4.,22.)).is_none());
    }
    #[test]
    fn radius_uses_uniform_x_projection(){
        let mut scene=Scene::new("Test");let n=scene.create_node(scene.root,"N",None).unwrap();
        scene.node_mut(n).unwrap().scale=Vec3::new(2.,5.,1.);
        let c=comp("cc.CircleCollider2D",[("radius",Value::Float(4.))]);
        let h=handle(&scene,n,&c,None,EditKind::Radius).unwrap();
        assert_eq!(h.value_at(Vec2::new(0.,12.)),Some(Value::Float(6.)));
        assert!(h.value_at(Vec2::default()).is_none());
    }
    #[test]
    fn connected_anchor_uses_target_pose_not_owner_scale(){
        let mut scene=Scene::new("Test");let a=scene.create_node(scene.root,"A",None).unwrap();
        let b=scene.create_node(scene.root,"B",None).unwrap();
        scene.node_mut(a).unwrap().components.push(comp("cc.RigidBody2D",[]));
        let node=scene.node_mut(b).unwrap();node.position=Vec3::new(20.,10.,0.);
        node.scale=Vec3::new(4.,5.,1.);node.rotation.z=90.;
        node.components.push(comp("cc.RigidBody2D",[]));
        let mut c=comp("cc.SpringJoint2D",[("connectedBody",Value::Node(Some(b)))]);
        let h=handle(&scene,a,&c,None,EditKind::ConnectedAnchor).unwrap();
        near(h.value_at(Vec2::new(17.,12.)).unwrap(),2.,3.);
        c.props.insert("connectedBody".into(),Value::Node(None));
        let h=handle(&scene,a,&c,None,EditKind::ConnectedAnchor).unwrap();
        near(h.value_at(Vec2::new(17.,12.)).unwrap(),17.,12.);
        c.props.insert("connectedBody".into(),Value::Node(Some(NodeId(999))));
        assert!(handle(&scene,a,&c,None,EditKind::ConnectedAnchor).is_none());
    }
}

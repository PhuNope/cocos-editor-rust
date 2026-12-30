//! Frame-aligned CPU picking and detached editor-only transform drafts.
//! V2 root static meshes use the same indexed positions and Euler convention
//! as scene_export; no bounding-box hits or arbitrary runtime commands.
use super::{EditorContext,scene3d::{ViewSession,Projection},scene_navigation::{Navigation,FOV},commands::{SetNodeField,NodeField}};
use crate::domain::{Node,NodeId,Vec3,static_mesh::StaticMesh};
use std::sync::Arc;

pub(crate) fn add(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x+b.x,a.y+b.y,a.z+b.z)}
pub(crate) fn sub(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x-b.x,a.y-b.y,a.z-b.z)}
pub(crate) fn mul(a:Vec3,s:f64)->Vec3{Vec3::new(a.x*s,a.y*s,a.z*s)}
fn dot(a:Vec3,b:Vec3)->f64{a.x*b.x+a.y*b.y+a.z*b.z}
fn cross(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x)}
fn unit(a:Vec3)->Option<Vec3>{let n=dot(a,a).sqrt();(n.is_finite()&&n>1e-10).then(||mul(a,1./n))}
fn component(a:Vec3,i:usize)->f64{[a.x,a.y,a.z][i]}
fn axis(i:usize)->Vec3{[Vec3::new(1.,0.,0.),Vec3::new(0.,1.,0.),Vec3::new(0.,0.,1.)][i]}
fn finite(a:Vec3,limit:f64)->bool{[a.x,a.y,a.z].into_iter().all(|v|v.is_finite()&&v.abs()<=limit)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Transform{pub position:Vec3,pub rotation:Vec3,pub scale:Vec3}
impl Transform{
    pub fn from_node(n:&Node)->Self{Self{position:n.position,rotation:n.rotation,scale:n.scale}}
    pub fn point(self,p:Vec3)->Vec3{add(self.position,rotate(self.rotation,Vec3::new(p.x*self.scale.x,p.y*self.scale.y,p.z*self.scale.z)))}
}
// Cocos Quat.fromEuler / serializer: Y * Z * X (degrees).
fn rotate(e:Vec3,p:Vec3)->Vec3{
    let (sx,cx)=e.x.to_radians().sin_cos();let (sy,cy)=e.y.to_radians().sin_cos();let(sz,cz)=e.z.to_radians().sin_cos();
    let a=Vec3::new(p.x,cx*p.y-sx*p.z,sx*p.y+cx*p.z);
    let b=Vec3::new(cz*a.x-sz*a.y,sz*a.x+cz*a.y,a.z);
    Vec3::new(cy*b.x+sy*b.z,b.y,-sy*b.x+cy*b.z)
}
fn compose(e:Vec3,axis:usize,angle:f64,local:bool)->Option<Vec3>{
    let turn=mul(self::axis(axis),angle);
    let f=|v|if local{rotate(e,rotate(turn,v))}else{rotate(turn,rotate(e,v))};
    let x=f(self::axis(0));let y=f(self::axis(1));let z=f(self::axis(2));
    // YZX decomposition. At gimbal lock choose x=0, absorb into Y.
    let rz=x.y.clamp(-1.,1.).asin();
    let (rx,ry)=if rz.cos().abs()>1e-7{((-z.y).atan2(y.y),(-x.z).atan2(x.x))}
        else{(0.,z.x.atan2(z.z))};
    let next=Vec3::new(rx.to_degrees(),ry.to_degrees(),rz.to_degrees());
    finite(next,36000.).then_some(next)
}
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct Owner{pub id:NodeId,pub uuid:String,pub url:String,pub mesh:Arc<StaticMesh>,pub transform:Transform}
impl Owner{
    fn vertex(&self,i:u16)->Vec3{let n=usize::from(i)*3;Vec3::new(self.mesh.positions[n] as f64,self.mesh.positions[n+1] as f64,self.mesh.positions[n+2] as f64)}
    pub fn triangles(&self,t:Transform)->impl Iterator<Item=[Vec3;3]>+'_{
        self.mesh.indices.chunks_exact(3).map(move |i|[t.point(self.vertex(i[0])),t.point(self.vertex(i[1])),t.point(self.vertex(i[2]))])
    }
    fn bytes_current(&self,ctx:&EditorContext)->bool{
        ctx.assets_repo().read_mesh_bytes(&self.url).ok().and_then(|b|StaticMesh::parse(&b).ok()).is_some_and(|m|m==*self.mesh)
    }
    pub fn current(&self,ctx:&EditorContext)->bool{geometry_current(std::slice::from_ref(self),ctx)}
}
pub(crate) fn geometry_current(owners:&[Owner],ctx:&EditorContext)->bool{
    let Ok(assets)=ctx.assets_repo().scan()else{return false};
    let mut seen=std::collections::BTreeSet::new();
    owners.iter().all(|o|{
        if !seen.insert(o.uuid.as_str()){return true}
        let mut found=assets.iter().filter(|a|a.uuid==o.uuid);
        found.next().is_some_and(|a|a.url==o.url&&!a.is_dir&&!a.editor_only&&a.asset_type=="model")&&found.next().is_none()&&o.bytes_current(ctx)
    })
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Viewport{pub nav:Navigation,pub aspect:f64}
impl Viewport{
    pub fn new(nav:Navigation,frame:[usize;2])->Option<Self>{let aspect=frame[0] as f64/frame[1] as f64;
        (frame[0]>0&&frame[1]>0&&aspect.is_finite()&&aspect>0.&&nav.pose().is_some()).then_some(Self{nav,aspect})}
    /// Normalized complete render-surface coordinates (top-left origin).
    pub fn project(self,p:Vec3)->Option<[f64;2]>{
        let (r,u,b)=self.nav.basis();let delta=sub(p,self.nav.position());let depth=-dot(delta,b);let pose=self.nav.pose()?;
        if depth<pose.near||depth>pose.far{return None}
        let h=if self.nav.projection==Projection::Perspective{depth*(FOV/2.).to_radians().tan()}else{self.nav.ortho_height};
        Some([0.5+dot(delta,r)/(2.*h*self.aspect),0.5-dot(delta,u)/(2.*h)])
    }
    fn ray(self,p:[f64;2])->Option<(Vec3,Vec3)>{
        if !p.into_iter().all(|v|(0. ..=1.).contains(&v)){return None}
        let (r,u,b)=self.nav.basis();let xy=add(mul(r,(p[0]*2.-1.)*self.aspect),mul(u,1.-p[1]*2.));
        let pos=self.nav.position();
        if self.nav.projection==Projection::Perspective{Some((pos,unit(add(mul(b,-1.),mul(xy,(FOV/2.).to_radians().tan())))?))}
        else{Some((add(pos,mul(xy,self.nav.ortho_height)),mul(b,-1.)))}
    }
}
fn hit(origin:Vec3,dir:Vec3,[a,b,c]:[Vec3;3])->Option<f64>{
    let e1=sub(b,a);let e2=sub(c,a);let p=cross(dir,e2);let d=dot(e1,p);
    if d.abs()<1e-10{return None}
    let t=sub(origin,a);let u=dot(t,p)/d;if !(0. ..=1.).contains(&u){return None}
    let q=cross(t,e1);let v=dot(dir,q)/d;if v<0.||u+v>1.{return None}
    let distance=dot(e2,q)/d;(distance.is_finite()&&distance>=0.).then_some(distance)
}
pub(crate) fn pick(owners:&[Owner],view:Viewport,p:[f64;2])->Option<NodeId>{
    let (origin,dir)=view.ray(p)?;let pose=view.nav.pose()?;let back=view.nav.basis().2;
    let mut nearest:Option<(NodeId,f64)>=None;
    for owner in owners{
        for triangle in owner.triangles(owner.transform){
            let Some(t)=hit(origin,dir,triangle)else{continue};
            let depth=-dot(sub(add(origin,mul(dir,t)),view.nav.position()),back);
            if depth>=pose.near&&depth<=pose.far&&nearest.is_none_or(|(_,old)|t<old){nearest=Some((owner.id,t));}
        }
    }
    nearest.map(|(id,_)|id)
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) enum Tool{#[default]Select,Move,Rotate,Scale}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) enum Space{#[default]World,Local}
pub(crate) fn direction(t:Transform,i:usize,space:Space)->Vec3{if space==Space::Local{rotate(t.rotation,axis(i))}else{axis(i)}}
pub(crate) fn handles(t:Transform,tool:Tool,space:Space,i:usize)->bool{
    // World non-uniform scaling on a rotated object may require shear.
    tool!=Tool::Scale||space==Space::Local||t.rotation==Vec3::ZERO
        || (dot(rotate(t.rotation,axis(i)),axis(i)).abs()-1.).abs()<1e-7
}
pub(crate) fn draft(t:Transform,tool:Tool,space:Space,i:usize,amount:f64,snap:bool)->Option<Transform>{
    if !amount.is_finite()||i>=3||!handles(t,tool,space,i){return None}
    let round=|a:f64,step:f64|if snap{(a/step).round()*step}else{a};
    let mut n=t;
    match tool{
        Tool::Select=>return None,
        Tool::Move=>n.position=add(t.position,mul(direction(t,i,space),round(amount,0.5))),
        Tool::Rotate=>{let a=round(amount,15.);if a!=0.{n.rotation=compose(t.rotation,i,a,space==Space::Local)?;}},
        Tool::Scale=>{let factor=round(1.+amount,0.1).clamp(0.01,100.);n.scale=add(t.scale,mul(axis(i),component(t.scale,i)*(factor-1.)));},
    }
    (finite(n.position,1e5)&&finite(n.rotation,36000.)&&finite(n.scale,1e5)&&[n.scale.x,n.scale.y,n.scale.z].into_iter().all(|s|s.abs()>=1e-5)).then_some(n)
}
pub(crate) fn apply(ctx:&mut EditorContext,id:NodeId,session:u64,revision:u64,start:Transform,next:Transform,tool:Tool)->bool{
    let valid=ctx.scene3d.as_ref().is_some_and(|s:&ViewSession|s.session.get()==session&&s.revision==revision&&s.pick_ready(ctx)
        &&s.capture.geometry.iter().any(|o|o.id==id&&o.transform==start&&o.current(ctx)));
    if !valid||ctx.selection.nodes()!=[id]||!ctx.editor_can_select(id)||ctx.editor_subtree_locked(id)
        ||ctx.scene.node(id).is_none_or(|n|Transform::from_node(n)!=start)||next==start{return false}
    if !finite(next.position,1e5)||!finite(next.rotation,36000.)||!finite(next.scale,1e5)||[next.scale.x,next.scale.y,next.scale.z].into_iter().any(|s|s.abs()<1e-5){return false}
    let field=match tool{Tool::Move=>NodeField::Position(next.position),Tool::Rotate=>NodeField::Rotation(next.rotation),Tool::Scale=>NodeField::Scale(next.scale),Tool::Select=>return false};
    ctx.execute(Box::new(SetNodeField::new(id,field)))
}
#[cfg(test)]mod tests{
    use super::*;use crate::application::scene_navigation::{Bounds,Axis};
    fn camera(p:Projection)->Viewport{let mut n=Navigation::fitted(Bounds{center:Vec3::ZERO,radius:3.},p).unwrap().axis(Axis::Front).unwrap();n=n.switch(p).unwrap();Viewport::new(n,[800,600]).unwrap()}
    fn mesh(id:u64,z:f64,quad:bool)->Owner{
        let positions=if quad{vec![-1.,-1.,0.,1.,-1.,0.,-1.,1.,0.,1.,1.,0.]}else{vec![-1.,-1.,0.,1.,-1.,0.,-1.,1.,0.]};
        let colors=vec![0;positions.len()];Owner{id:NodeId(id),uuid:"x".into(),url:"x".into(),mesh:Arc::new(StaticMesh{positions,colors,indices:if quad{vec![0,1,2,2,1,3]}else{vec![0,1,2]}}),transform:Transform{position:Vec3::new(0.,0.,z),rotation:Vec3::ZERO,scale:Vec3::ONE}}
    }
    #[test]fn depth_triangle_not_aabb_in_both_projections(){
        let owners=[mesh(1,2.,false),mesh(2,0.,true)];
        for p in [Projection::Perspective,Projection::Orthographic]{let v=camera(p);
            assert_eq!(pick(&owners,v,v.project(Vec3::new(-0.5,-0.5,2.)).unwrap()),Some(NodeId(1)));
            assert_eq!(pick(&owners,v,v.project(Vec3::new(0.6,0.6,0.)).unwrap()),Some(NodeId(2)));
            assert_eq!(pick(&owners,v,[-0.1,0.5]),None);
        }
    }
    #[test]fn guarded_commit_and_undo_on_real_fixture(){
        use crate::application::{scene3d::{prepare,ViewSession},managed_game_lifecycle::{ManagedGameLifecycle,CameraFrame,GameRuntimePhase}};
        let fixture=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=fixture.open();let before=ctx.scene.clone();let bytes=fixture.bytes();
        let (_,capture)=prepare(&ctx,Projection::Perspective).unwrap();let nav=capture.initial;
        let id=ManagedGameLifecycle::default().begin().unwrap();let owner=NodeId(4);
        let start=capture.geometry.iter().find(|o|o.id==owner).unwrap().transform;
        ctx.scene3d=Some(ViewSession{session:id,capture,phase:GameRuntimePhase::Running,frame:Some(Arc::new(CameraFrame{session:id,director_frame:1,size:[1,1],rgba:Arc::new(vec![0;4]),scene_pose_revision:Some(0),projection:None})),stale:false,navigation:nav,revision:0,input:None});
        ctx.selection.select_node(owner);let next=draft(start,Tool::Move,Space::World,0,0.7,true).unwrap();
        assert!(!apply(&mut ctx,owner,id.get(),1,start,next,Tool::Move));
        ctx.selection.select_node(NodeId(6));assert!(!apply(&mut ctx,owner,id.get(),0,start,next,Tool::Move));ctx.selection.select_node(owner);
        ctx.scene3d.as_mut().unwrap().revision=1;
        assert!(!apply(&mut ctx,owner,id.get(),1,start,next,Tool::Move));
        ctx.scene3d.as_mut().unwrap().revision=0;
        assert!(apply(&mut ctx,owner,id.get(),0,start,next,Tool::Move));
        assert_eq!(ctx.history.len(),1);assert_eq!(ctx.scene.node(owner).unwrap().position,next.position);
        assert!(!apply(&mut ctx,owner,id.get(),0,start,next,Tool::Move));
        ctx.undo();assert_eq!(ctx.scene,before);fixture.assert_unchanged(&bytes);
    }
    #[test]fn local_axis_snap_and_euler_composition(){
        let t=Transform{position:Vec3::ZERO,rotation:Vec3::new(0.,0.,90.),scale:Vec3::ONE};
        let m=draft(t,Tool::Move,Space::Local,0,0.76,true).unwrap();
        assert!(m.position.x.abs()<1e-8&&(m.position.y-1.).abs()<1e-8);
        let r=draft(t,Tool::Rotate,Space::World,1,46.,true).unwrap();
        let expected=rotate(Vec3::new(0.,45.,0.),rotate(t.rotation,axis(2)));
        assert!(dot(sub(rotate(r.rotation,axis(2)),expected),sub(rotate(r.rotation,axis(2)),expected))<1e-12);
        assert!(draft(t,Tool::Scale,Space::World,0,1.,false).is_none());
        let scale=draft(t,Tool::Scale,Space::Local,0,0.24,true).unwrap().scale;assert!((scale.x-1.2).abs()<1e-9&&scale.y==1.&&scale.z==1.);
    }
}

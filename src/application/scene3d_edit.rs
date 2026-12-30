//! Frame-aligned CPU picking and detached editor-only transform drafts.
//! V2/V3 static meshes use the same indexed positions and Euler convention
//! as scene_export; no bounding-box hits or arbitrary runtime commands.
use super::{EditorContext,scene3d::{ViewSession,Projection},scene_navigation::{Navigation,FOV},commands::{SetNodeField,NodeField}};
use crate::domain::{Node,NodeId,Scene,Vec3,static_mesh::StaticMesh};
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
    pub(crate) fn valid(self)->bool{finite(self.position,1e5)&&finite(self.rotation,36000.)&&finite(self.scale,1e5)&&[self.scale.x,self.scale.y,self.scale.z].into_iter().all(|s|s.abs()>=1e-5)}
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
    euler_from_basis(f(self::axis(0)),f(self::axis(1)),f(self::axis(2)))
}
fn euler_from_basis(x:Vec3,y:Vec3,z:Vec3)->Option<Vec3>{
    // YZX decomposition. At gimbal lock choose x=0, absorb into Y.
    let rz=x.y.clamp(-1.,1.).asin();
    let (rx,ry)=if rz.cos().abs()>1e-7{((-z.y).atan2(y.y),(-x.z).atan2(x.x))}
        else{(0.,z.x.atan2(z.z))};
    let next=Vec3::new(rx.to_degrees(),ry.to_degrees(),rz.to_degrees());
    finite(next,36000.).then_some(next)
}
/// Exact affine world chain, including shear produced by nested nonuniform
/// scale and rotation. Authoring remains local TRS, no decomposition on pick.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Affine3{pub p:Vec3,pub columns:[Vec3;3]}
impl Affine3{
    pub const IDENTITY:Self=Self{p:Vec3::ZERO,columns:[Vec3::new(1.,0.,0.),Vec3::new(0.,1.,0.),Vec3::new(0.,0.,1.)]};
    pub(crate) fn from_trs(t:Transform)->Self{Self{p:t.position,columns:[0,1,2].map(|i|mul(rotate(t.rotation,axis(i)),component(t.scale,i)))}}
    pub fn vector(self,v:Vec3)->Vec3{add(add(mul(self.columns[0],v.x),mul(self.columns[1],v.y)),mul(self.columns[2],v.z))}
    pub fn point(self,v:Vec3)->Vec3{add(self.p,self.vector(v))}
    pub(crate) fn then(self,b:Self)->Self{Self{p:self.point(b.p),columns:b.columns.map(|v|self.vector(v))}}
    fn det(self)->f64{dot(self.columns[0],cross(self.columns[1],self.columns[2]))}
    fn valid(self)->bool{
        let scale=self.columns.map(|v|dot(v,v).sqrt());let volume=scale[0]*scale[1]*scale[2];
        finite(self.p,1e5)&&self.columns.into_iter().all(|v|finite(v,1e5))&&scale.into_iter().all(|s|s>1e-8)
            &&self.det().abs()>volume*1e-8
    }
    pub fn inverse_vector(self,v:Vec3)->Option<Vec3>{
        if !self.valid(){return None}
        let [a,b,c]=self.columns;let d=self.det();
        let result=Vec3::new(dot(v,cross(b,c))/d,dot(v,cross(c,a))/d,dot(v,cross(a,b))/d);
        finite(result,1e5).then_some(result)
    }
    fn similarity(self)->bool{
        let [a,b,c]=self.columns;let a2=dot(a,a);let b2=dot(b,b);let c2=dot(c,c);
        self.valid()&&self.det()>0.&&[b2,c2].into_iter().all(|n|(n-a2).abs()<=a2*1e-6)
            &&[dot(a,b),dot(a,c),dot(b,c)].into_iter().all(|n|n.abs()<=a2*1e-6)
    }
}
pub(crate) fn parent_world(scene:&Scene,id:NodeId,changed:Option<(NodeId,Transform)>)->Option<Affine3>{
    let path=scene.root_path(id)?;let mut current=scene.root;let mut matrix=Affine3::IDENTITY;
    for i in path.iter().take(path.len()-1){
        current=*scene.node(current)?.children.get(*i)?;
        let n=scene.node(current)?;let t=changed.filter(|(id,_)|*id==current).map_or(Transform::from_node(n),|(_,t)|t);
        if !t.valid(){return None}
        matrix=matrix.then(Affine3::from_trs(t));if !matrix.valid(){return None}
    }Some(matrix)
}
pub(crate) fn world_frames(scene:&Scene,id:NodeId)->Option<(Affine3,Affine3)>{
    let path=scene.root_path(id)?;let n=scene.node(id)?;
    let parent=parent_world(scene,id,None)?;let t=Transform::from_node(n);
    if !t.valid(){return None}
    let world=parent.then(Affine3::from_trs(t));
    let mut rigid=Affine3::IDENTITY;let mut current=scene.root;
    for i in path{
        current=*scene.node(current)?.children.get(i)?;
        let n=scene.node(current)?;let t=Transform::from_node(n);
        if !t.valid(){return None}
        rigid=rigid.then(Affine3::from_trs(Transform{position:Vec3::ZERO,rotation:t.rotation,scale:Vec3::ONE}));
    }
    rigid.p=world.p;Some((world,rigid))
}
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct Owner{pub id:NodeId,pub uuid:String,pub url:String,pub mesh:Arc<StaticMesh>,pub transform:Transform,pub parent:Affine3,pub path:Vec<usize>}
impl Owner{
    pub fn world_pivot(&self,t:Transform)->Vec3{self.parent.point(t.position)}
    pub fn world_point(&self,t:Transform,v:Vec3)->Vec3{self.parent.point(t.point(v))}
    fn vertex(&self,i:u16)->Vec3{let n=usize::from(i)*3;Vec3::new(self.mesh.positions[n] as f64,self.mesh.positions[n+1] as f64,self.mesh.positions[n+2] as f64)}
    pub fn triangles(&self,t:Transform)->impl Iterator<Item=[Vec3;3]>+'_{
        self.mesh.indices.chunks_exact(3).map(move |i|[self.world_point(t,self.vertex(i[0])),self.world_point(t,self.vertex(i[1])),self.world_point(t,self.vertex(i[2]))])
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
pub(crate) fn hit_world(owners:&[Owner],view:Viewport,p:[f64;2])->Option<(NodeId,Vec3)>{
    let (origin,dir)=view.ray(p)?;let pose=view.nav.pose()?;let back=view.nav.basis().2;
    let mut nearest:Option<(NodeId,f64)>=None;
    for owner in owners{
        for triangle in owner.triangles(owner.transform){
            let Some(t)=hit(origin,dir,triangle)else{continue};
            let depth=-dot(sub(add(origin,mul(dir,t)),view.nav.position()),back);
            if depth>=pose.near&&depth<=pose.far&&nearest.is_none_or(|(_,old)|t<old){nearest=Some((owner.id,t));}
        }
    }
    nearest.map(|(id,t)|(id,add(origin,mul(dir,t))))
}
pub(crate) fn pick(owners:&[Owner],view:Viewport,p:[f64;2])->Option<NodeId>{hit_world(owners,view,p).map(|(id,_)|id)}
pub(crate) fn ground(view:Viewport,p:[f64;2])->Option<Vec3>{
    let (origin,dir)=view.ray(p)?;if dir.y.abs()<1e-9{return None}
    let t=-origin.y/dir.y;if !t.is_finite()||t<0.{return None}
    let point=add(origin,mul(dir,t));(finite(point,1e5)&&view.project(point).is_some()).then_some(point)
}
/// Clip in camera depth before projecting; then clip normalized screen
/// coordinates. Never pass enormous offscreen endpoints to the UI painter.
pub(crate) fn project_segment(view:Viewport,a:Vec3,b:Vec3)->Option<[[f64;2];2]>{
    if !finite(a,2e6)||!finite(b,2e6){return None}
    let pose=view.nav.pose()?;let(r,u,back)=view.nav.basis();let pos=view.nav.position();
    let depth=|p| -dot(sub(p,pos),back);let (da,db)=(depth(a),depth(b));
    let mut t0=0f64;let mut t1=1f64;let slope=db-da;
    if slope.abs()<1e-12{if da<pose.near||da>pose.far{return None}}
    else{let n=(pose.near-da)/slope;let f=(pose.far-da)/slope;t0=t0.max(n.min(f));t1=t1.min(n.max(f));if t0>t1{return None}}
    let project=|t|{let v=sub(add(a,mul(sub(b,a),t)),pos);let d=-dot(v,back);
        let h=if view.nav.projection==Projection::Perspective{d*(FOV/2.).to_radians().tan()}else{view.nav.ortho_height};
        [0.5+dot(v,r)/(2.*h*view.aspect),0.5-dot(v,u)/(2.*h)]};
    let a=project(t0);let b=project(t1);if !a.into_iter().chain(b).all(f64::is_finite){return None}
    let mut lo=0f64;let mut hi=1f64;
    for i in 0..2{let d=b[i]-a[i];if d.abs()<1e-12{if !(0. ..=1.).contains(&a[i]){return None}}
        else{let x=-a[i]/d;let y=(1.-a[i])/d;lo=lo.max(x.min(y));hi=hi.min(x.max(y));}}
    if lo>hi{return None}
    let p=|t:f64|[a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t];Some([p(lo),p(hi)])
}
/// Topological boundary and front/back-facing silhouette edges. Deduplicate
/// coincident positions (mesh assets may duplicate vertices per face/color).
/// This is an editor x-ray outline, not an occlusion/depth post-effect.
pub(crate) fn outline(owner:&Owner,view:Viewport,t:Transform)->Vec<[Vec3;2]>{
    let mut edges=std::collections::BTreeMap::<([u64;3],[u64;3]),(Vec3,Vec3,u32,bool,bool)>::new();
    let key=|p:Vec3|[p.x,p.y,p.z].map(|v|if v==0.{0}else{v.to_bits()});
    for [a,b,c] in owner.triangles(t){
        let normal=cross(sub(b,a),sub(c,a));if dot(normal,normal)<1e-16{continue}
        let to_camera=if view.nav.projection==Projection::Perspective{sub(view.nav.position(),a)}else{view.nav.basis().2};
        let front=dot(normal,to_camera)>=0.;
        for [p,q] in [[a,b],[b,c],[c,a]]{let (kp,kq)=(key(p),key(q));if kp==kq{continue}
            let k=if kp<kq{(kp,kq)}else{(kq,kp)};
            let e=edges.entry(k).or_insert((p,q,0,false,false));e.2+=1;e.3|=front;e.4|=!front;}
    }
    edges.into_values().filter(|(_,_,n,f,b)|*n==1||(*f&&*b)||*n>2).map(|(a,b,_,_,_)|[a,b]).collect()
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
/// Gizmo directions use the real parent linear map; length is measured
/// in world space. Rotation/scale edits only admit representable local TRS.
pub(crate) fn world_direction(parent:Affine3,t:Transform,i:usize,space:Space)->Option<Vec3>{
    if space==Space::World{Some(axis(i))}else{unit(parent.vector(rotate(t.rotation,axis(i))))}
}
pub(crate) fn owner_handles(parent:Affine3,t:Transform,tool:Tool,space:Space,i:usize)->bool{
    if space==Space::Local||tool==Tool::Move||tool==Tool::Select{return true}
    if tool==Tool::Rotate{return parent.similarity()}
    let a=[0,1,2].map(|i|world_direction(parent,t,i,Space::Local));
    let [Some(x),Some(y),Some(z)]=a else{return false};
    [dot(x,y),dot(x,z),dot(y,z)].into_iter().all(|n|n.abs()<1e-6)
        &&(dot([x,y,z][i],axis(i)).abs()-1.).abs()<1e-6
}
pub(crate) fn owner_draft(parent:Affine3,t:Transform,tool:Tool,space:Space,i:usize,amount:f64,snap:bool)->Option<Transform>{
    if i>=3||!amount.is_finite()||!owner_handles(parent,t,tool,space,i){return None}
    let round=|a:f64,step:f64|if snap{(a/step).round()*step}else{a};
    let mut n=t;
    match tool{
        Tool::Move=>{
            let world=mul(world_direction(parent,t,i,space)?,round(amount,0.5));
            n.position=add(t.position,parent.inverse_vector(world)?);
        }
        Tool::Rotate if space==Space::World=>{
            let angle=round(amount,15.);if angle!=0.{
                let local=unit(parent.inverse_vector(axis(i))?)?;
                let(s,c)=angle.to_radians().sin_cos();
                let f=|p|{let v=rotate(t.rotation,p);add(add(mul(v,c),mul(cross(local,v),s)),mul(local,dot(local,v)*(1.-c)))};
                n.rotation=euler_from_basis(f(axis(0)),f(axis(1)),f(axis(2)))?;
            }
        }
        Tool::Rotate|Tool::Scale=>return draft(t,tool,Space::Local,i,amount,snap),
        Tool::Select=>return None,
    }
    n.valid().then_some(n)
}
fn matches_field(start:Transform,next:Transform,tool:Tool)->bool{
    match tool{
        Tool::Move=>start.rotation==next.rotation&&start.scale==next.scale,
        Tool::Rotate=>start.position==next.position&&start.scale==next.scale,
        Tool::Scale=>start.position==next.position&&start.rotation==next.rotation,
        Tool::Select=>false,
    }
}
pub(crate) fn apply(ctx:&mut EditorContext,id:NodeId,session:u64,revision:u64,start:Transform,next:Transform,tool:Tool)->bool{
    let valid=ctx.scene3d.as_ref().is_some_and(|s:&ViewSession|s.session.get()==session&&s.revision==revision&&s.acknowledged(ctx)&&s.preview.is_none_or(|p|p.id==id&&p.start==start&&p.desired==next&&p.stage==PreviewStage::Commit(tool))
        &&s.capture.geometry.iter().any(|o|o.id==id&&o.transform==start&&o.current(ctx)));
    if !valid||ctx.selection.nodes()!=[id]||!ctx.editor_can_select(id)||ctx.editor_subtree_locked(id)
        ||ctx.scene.node(id).is_none_or(|n|Transform::from_node(n)!=start)||next==start||!matches_field(start,next,tool){return false}
    if !finite(next.position,1e5)||!finite(next.rotation,36000.)||!finite(next.scale,1e5)||[next.scale.x,next.scale.y,next.scale.z].into_iter().any(|s|s.abs()<1e-5){return false}
    let field=match tool{Tool::Move=>NodeField::Position(next.position),Tool::Rotate=>NodeField::Rotation(next.rotation),Tool::Scale=>NodeField::Scale(next.scale),Tool::Select=>return false};
    ctx.execute(Box::new(SetNodeField::new(id,field)))
}
/// Only the one selected static mesh can be changed in the isolated host.
/// A monotonic revision acknowledges both camera and mesh state. The authored
/// graph stays unchanged until the final requested image is acknowledged.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum PreviewStage{Draft,Restore,Commit(Tool)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Preview{pub id:NodeId,pub start:Transform,pub desired:Transform,pub stage:PreviewStage}
pub(crate) fn preview(ctx:&mut EditorContext,id:NodeId,session:u64,start:Transform,next:Transform,commit:Option<Tool>)->bool{
    let valid=ctx.scene3d.as_ref().is_some_and(|s|s.session.get()==session&&s.accepted_frame(ctx).is_some()
        &&s.capture.geometry.iter().any(|o|o.id==id&&o.transform==start)
        &&match s.preview{None=>s.pick_ready(ctx)&&s.capture.geometry.iter().any(|o|o.id==id&&o.current(ctx)),
            Some(p)=>p.id==id&&p.start==start&&p.stage==PreviewStage::Draft});
    if !valid||ctx.selection.nodes()!=[id]||!ctx.editor_can_select(id)||ctx.editor_subtree_locked(id)||!next.valid()||commit.is_some_and(|tool|!matches_field(start,next,tool)){return false}
    let s=ctx.scene3d.as_mut().unwrap();
    if s.preview.is_none()&&start==next{return true}
    if s.preview.is_none_or(|p|p.desired!=next)&&!s.send_transform(id,next){return false}
    let stage=match commit{Some(_) if next==start=>PreviewStage::Restore,Some(t)=>PreviewStage::Commit(t),None=>PreviewStage::Draft};
    s.preview=Some(Preview{id,start,desired:next,stage});true
}
pub(crate) fn cancel(ctx:&mut EditorContext){
    let Some(s)=&mut ctx.scene3d else{return};
    let Some(p)=s.preview else{return};
    if p.stage==PreviewStage::Restore{return}
    if p.desired!=p.start&&!s.send_transform(p.id,p.start){
        // No proof the native preview was restored: hide and stop, never
        // allow an uncertain frame to become a new editing base.
        s.stale=true;s.frame=None;
        ctx.ui_requests.push(super::UiRequest::StopScene3d(s.session));return
    }
    s.preview=Some(Preview{desired:p.start,stage:PreviewStage::Restore,..p});
}
pub(crate) fn finish_live(ctx:&mut EditorContext){
    let Some(s)=ctx.scene3d.as_ref()else{return};let Some(p)=s.preview else{return};
    if !s.capture.current(ctx)||s.stale||s.phase!=super::managed_game_lifecycle::GameRuntimePhase::Running{return}
    if p.stage!=PreviewStage::Restore&&(ctx.selection.nodes()!=[p.id]||!ctx.editor_can_select(p.id)||ctx.editor_subtree_locked(p.id)){
        cancel(ctx);return
    }
    if !s.acknowledged(ctx){return}
    match p.stage{
        PreviewStage::Draft=>{},
        PreviewStage::Restore=>{ctx.scene3d.as_mut().unwrap().preview=None;ctx.scene3d_status=Some("Native preview restored; no authored changes.".into());},
        PreviewStage::Commit(tool)=>{
            let session=s.session.get();let revision=s.revision;
            if !apply(ctx,p.id,session,revision,p.start,p.desired,tool){cancel(ctx);return}
            // Exact one-field guarded edit above. Rebase only this admitted
            // history transition; any external edit or Undo still invalidates.
            let mut s=ctx.scene3d.take().unwrap();
            if s.capture.rebase_transform(ctx,p.id,p.desired){
                s.preview=None;ctx.scene3d_status=Some("Transform committed · live Scene 3D · Undo available".into());
            }else{s.stale=true;s.frame=None;ctx.ui_requests.push(super::UiRequest::StopScene3d(s.session));}
            ctx.scene3d=Some(s);
        }
    }
}
/// Clip polygons against a half-space. Used in both depth and normalized screen
/// space so corner-only and crossing triangles count without AABB false hits.
fn clip<T:Copy>(points:&[T],distance:impl Fn(T)->f64,lerp:impl Fn(T,T,f64)->T)->Vec<T>{
    let mut out=vec![];let Some(mut previous)=points.last().copied()else{return out};
    let mut a=distance(previous);
    for &current in points{let b=distance(current);
        if (a>=0.)!=(b>=0.){out.push(lerp(previous,current,a/(a-b)));}
        if b>=0.{out.push(current);}previous=current;a=b;
    }out
}
pub(crate) fn marquee(owners:&[Owner],view:Viewport,a:[f64;2],b:[f64;2])->Vec<NodeId>{
    if !a.into_iter().chain(b).all(|v|v.is_finite()&&(0. ..=1.).contains(&v)){return vec![]}
    let lo=[a[0].min(b[0]),a[1].min(b[1])];let hi=[a[0].max(b[0]),a[1].max(b[1])];
    let Some(pose)=view.nav.pose()else{return vec![]};
    let depth=|p| -dot(sub(p,view.nav.position()),view.nav.basis().2);
    let lerp=|a,b,t|add(a,mul(sub(b,a),t));
    let screen_lerp=|a:[f64;2],b:[f64;2],t:f64|[a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t];
    owners.iter().filter(|owner|owner.triangles(owner.transform).any(|tri|{
        let p=clip(&tri,|p|depth(p)-pose.near,lerp);let p=clip(&p,|p|pose.far-depth(p),lerp);
        // Numerical clipping points can sit a few ulps beyond near/far. Use
        // the same projection math at the clipped depth without a second clip.
        let (right,up,back)=view.nav.basis();
        let mut p:Vec<[f64;2]>=p.into_iter().map(|p|{
            let d=sub(p,view.nav.position());let z=-dot(d,back);
            let h=if view.nav.projection==Projection::Perspective{z*(FOV/2.).to_radians().tan()}else{view.nav.ortho_height};
            [0.5+dot(d,right)/(2.*h*view.aspect),0.5-dot(d,up)/(2.*h)]
        }).collect();
        if p.iter().flatten().any(|v|!v.is_finite()){return false}
        for axis in 0..2{p=clip(&p,|p|p[axis]-lo[axis],screen_lerp);p=clip(&p,|p|hi[axis]-p[axis],screen_lerp);}
        p.len()>=3
    })).map(|o|o.id).collect()
}
#[cfg(test)]mod tests{
    use super::*;use crate::application::scene_navigation::{Bounds,Axis};
    fn camera(p:Projection)->Viewport{let mut n=Navigation::fitted(Bounds{center:Vec3::ZERO,radius:3.},p).unwrap().axis(Axis::Front).unwrap();n=n.switch(p).unwrap();Viewport::new(n,[800,600]).unwrap()}
    fn mesh(id:u64,z:f64,quad:bool)->Owner{
        let positions=if quad{vec![-1.,-1.,0.,1.,-1.,0.,-1.,1.,0.,1.,1.,0.]}else{vec![-1.,-1.,0.,1.,-1.,0.,-1.,1.,0.]};
        let colors=vec![0;positions.len()];Owner{id:NodeId(id),uuid:"x".into(),url:"x".into(),mesh:Arc::new(StaticMesh{positions,colors,indices:if quad{vec![0,1,2,2,1,3]}else{vec![0,1,2]}}),transform:Transform{position:Vec3::new(0.,0.,z),rotation:Vec3::ZERO,scale:Vec3::ONE},parent:Affine3::IDENTITY,path:vec![id as usize]}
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
        ctx.scene3d=Some(ViewSession{session:id,capture,phase:GameRuntimePhase::Running,frame:Some(Arc::new(CameraFrame{session:id,director_frame:1,size:[1,1],rgba:Arc::new(vec![0;4]),scene_pose_revision:Some(0),projection:None})),stale:false,navigation:nav,revision:0,input:None,preview:None,restart:None});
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
    #[test]fn live_cancel_requires_matching_ack_and_preserves_history(){
        use crate::application::{scene3d::{prepare,ViewSession},camera_input::CameraInput,managed_game_lifecycle::{ManagedGameLifecycle,CameraFrame,GameRuntimePhase}};
        let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();let original=ctx.scene.clone();
        let (_,capture)=prepare(&ctx,Projection::Perspective).unwrap();let nav=capture.initial;
        let session=ManagedGameLifecycle::default().begin().unwrap();let node=NodeId(4);
        let start=capture.geometry.iter().find(|o|o.id==node).unwrap().transform;let next=draft(start,Tool::Move,Space::World,0,2.,true).unwrap();
        ctx.scene3d=Some(ViewSession{session,capture,phase:GameRuntimePhase::Running,frame:Some(Arc::new(CameraFrame{session,director_frame:1,size:[1,1],rgba:Arc::new(vec![0;4]),scene_pose_revision:Some(0),projection:None})),stale:false,navigation:nav,revision:0,input:Some(CameraInput::new(session)),preview:None,restart:None});
        ctx.selection.select_node(node);
        assert!(preview(&mut ctx,node,session.get(),start,next,None));
        assert!(!ctx.scene3d.as_ref().unwrap().pick_ready(&ctx));assert!(ctx.history.is_empty());
        assert!(preview(&mut ctx,node,session.get(),start,next,Some(Tool::Move)));
        finish_live(&mut ctx);assert!(ctx.history.is_empty());
        cancel(&mut ctx);let s=ctx.scene3d.as_mut().unwrap();assert_eq!(s.revision,2);
        assert_eq!(s.preview.unwrap().stage,PreviewStage::Restore);
        let mut frame=(**s.frame.as_ref().unwrap()).clone();frame.scene_pose_revision=Some(1);s.frame=Some(Arc::new(frame.clone()));
        finish_live(&mut ctx);assert!(ctx.scene3d.as_ref().unwrap().preview.is_some());
        frame.scene_pose_revision=Some(2);ctx.scene3d.as_mut().unwrap().frame=Some(Arc::new(frame));
        finish_live(&mut ctx);assert!(ctx.scene3d.as_ref().unwrap().pick_ready(&ctx));
        assert!(ctx.history.is_empty());assert_eq!(ctx.scene,original);
    }
    #[test]fn outline_excludes_coplanar_diagonal_and_projects_clipped_edges(){
        let v=camera(Projection::Orthographic);let o=mesh(1,0.,true);
        assert_eq!(outline(&o,v,o.transform).len(),4);
        let seg=project_segment(v,Vec3::new(-100.,0.,0.),Vec3::new(100.,0.,0.)).unwrap();
        assert!(seg[0][0].abs()<1e-8&&(seg[1][0]-1.).abs()<1e-8);
        assert!(project_segment(v,Vec3::new(-100.,100.,0.),Vec3::new(-90.,100.,0.)).is_none());
        let n=Navigation::fitted(Bounds{center:Vec3::ZERO,radius:3.},Projection::Perspective).unwrap();
        let view=Viewport::new(n,[800,450]).unwrap();
        let p=ground(view,[0.5,0.5]).unwrap();assert!(p.x.abs()<1e-8&&p.y.abs()<1e-8&&p.z.abs()<1e-8);
        assert!(hit_world(&[o],v,[0.5,0.5]).is_some());
    }
    #[test]fn parent_space_world_move_and_nested_pick(){
        let parent=Affine3::from_trs(Transform{position:Vec3::new(2.,3.,0.),rotation:Vec3::new(0.,0.,90.),scale:Vec3::new(2.,1.,1.)});
        let t=Transform{position:Vec3::ZERO,rotation:Vec3::ZERO,scale:Vec3::ONE};
        let moved=owner_draft(parent,t,Tool::Move,Space::World,1,1.,true).unwrap();
        assert!((moved.position.x-0.5).abs()<1e-8&&moved.position.y.abs()<1e-8);
        assert!(!owner_handles(parent,t,Tool::Rotate,Space::World,0));
        assert!(owner_draft(parent,t,Tool::Rotate,Space::Local,0,30.,true).is_some());
        let local=owner_draft(parent,t,Tool::Move,Space::Local,0,1.,true).unwrap();
        assert!((local.position.x-0.5).abs()<1e-8);
        let proper=Affine3::from_trs(Transform{scale:Vec3::new(2.,2.,2.),rotation:Vec3::new(0.,0.,30.),position:Vec3::ZERO});
        let r=owner_draft(proper,t,Tool::Rotate,Space::World,1,45.,true).unwrap();
        let actual=proper.vector(rotate(r.rotation,axis(0)));
        let expected=rotate(Vec3::new(0.,45.,0.),proper.vector(axis(0)));
        assert!(dot(sub(actual,expected),sub(actual,expected))<1e-10);
        // Use a camera whose near/far covers the parent's world offset.
        let view=camera(Projection::Orthographic);
        let mut o=mesh(1,0.,true);o.parent=Affine3::from_trs(Transform{position:Vec3::new(1.,0.,0.),rotation:Vec3::new(0.,0.,90.),scale:Vec3::new(2.,1.,1.)});
        assert_eq!(pick(&[o.clone()],view,view.project(o.parent.point(Vec3::new(0.2,0.3,0.))).unwrap()),Some(NodeId(1)));
        assert_eq!(marquee(&[o],view,view.project(Vec3::new(0.8,-0.2,0.)).unwrap(),view.project(Vec3::new(1.2,0.2,0.)).unwrap()),vec![NodeId(1)]);
    }
    #[test]fn marquee_uses_triangle_intersection_not_aabb(){
        let owners=[mesh(1,2.,false),mesh(2,0.,true)];
        for p in [Projection::Perspective,Projection::Orthographic]{
            let v=camera(p);let a=v.project(Vec3::new(0.5,0.5,0.)).unwrap();let b=v.project(Vec3::new(0.8,0.8,0.)).unwrap();
            assert_eq!(marquee(&owners,v,a,b),vec![NodeId(2)]);
            let a=v.project(Vec3::new(-0.8,-0.8,0.)).unwrap();let b=v.project(Vec3::new(-0.5,-0.5,0.)).unwrap();
            assert_eq!(marquee(&owners,v,a,b),vec![NodeId(1),NodeId(2)]);
        }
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

//! Scene 3D capture policy over the existing verified Camera V2 mesh profile.
//! This is not a renderer. Never mutate the authored scene or run its scripts.
use super::{EditorContext,build::BuildSnapshot,camera_input::CameraInput,scene_navigation::{Bounds,Navigation},scene3d_edit::{Owner,Transform,Preview},managed_game_lifecycle::{CameraFrame,GameRuntimePhase,GameSessionId}};
use crate::domain::{Scene,NodeId,Component,ComponentId,Value,Vec3,Color,static_mesh::StaticMesh};
use std::{collections::BTreeMap,sync::Arc};
const DEFAULT_LAYER:i64=1<<30;
const WIDTH:u32=1280;
const HEIGHT:u32=720;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Projection{#[default]Perspective,Orthographic}
impl Projection{pub fn label(self)->&'static str{match self{Self::Perspective=>"Perspective",Self::Orthographic=>"Orthographic"}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Stamp{epoch:u64,history:u64,editor:u64}
impl Stamp{
    pub fn capture(ctx:&EditorContext)->Self{Self{epoch:ctx.scene_document_epoch(),history:ctx.history.version(),editor:ctx.editor_node_state_revision()}}
    pub fn is_current(self,ctx:&EditorContext)->bool{self==Self::capture(ctx)}
}
#[derive(Clone,Debug,PartialEq)]
pub struct Capture{
    pub stamp:Stamp,pub authored:Scene,pub source_url:Option<String>,pub projection:Projection,pub camera:NodeId,
    pub owners:usize,pub omitted:usize,pub initial:Navigation,pub owner_bounds:Vec<(NodeId,Bounds)>,pub(crate) geometry:Vec<Owner>,
}
impl Capture{
    pub fn selection_bounds(&self,selected:&[NodeId])->Option<Bounds>{
        let found:Vec<_>=self.owner_bounds.iter().filter(|(id,_)|selected.contains(id)).map(|(_,b)|Sphere{center:b.center,radius:b.radius}).collect();
        union(&found).ok().map(|s|Bounds{center:s.center,radius:s.radius})
    }
    pub(crate) fn all_bounds(&self)->Option<Bounds>{self.selection_bounds(&self.geometry.iter().map(|o|o.id).collect::<Vec<_>>())}
    pub(crate) fn rebase_transform(&mut self,ctx:&EditorContext,id:NodeId,next:Transform)->bool{
        let Some(owner)=self.geometry.iter_mut().find(|o|o.id==id)else{return false};
        let Ok(b)=sphere(&owner.mesh,next.position,next.scale)else{return false};
        let Some((_,bounds))=self.owner_bounds.iter_mut().find(|(n,_)|*n==id)else{return false};
        *bounds=Bounds{center:b.center,radius:b.radius};owner.transform=next;
        self.authored=ctx.scene.clone();self.stamp=Stamp::capture(ctx);true
    }
    pub fn current(&self,ctx:&EditorContext)->bool{self.stamp.is_current(ctx)&&self.authored==ctx.scene&&self.source_url==ctx.scene_url&&ctx.prefab_edit_url().is_none()}
}
pub(crate) struct ViewSession{
    pub session:GameSessionId,pub capture:Capture,pub phase:GameRuntimePhase,
    pub frame:Option<Arc<CameraFrame>>,pub stale:bool,pub navigation:Navigation,pub revision:u64,pub input:Option<CameraInput>,pub preview:Option<Preview>,
}
impl ViewSession{
    pub fn accepted_frame(&self,ctx:&EditorContext)->Option<&CameraFrame>{
        self.frame.as_deref().filter(|f|!self.stale&&self.phase==GameRuntimePhase::Running&&f.session==self.session&&f.scene_pose_revision.is_some_and(|r|r<=self.revision)&&self.capture.current(ctx))
    }
    pub(crate) fn acknowledged(&self,ctx:&EditorContext)->bool{
        self.accepted_frame(ctx).is_some_and(|f|f.scene_pose_revision==Some(self.revision))
    }
    pub(crate) fn pick_ready(&self,ctx:&EditorContext)->bool{self.preview.is_none()&&self.acknowledged(ctx)}
    pub(crate) fn send_transform(&mut self,id:NodeId,next:Transform)->bool{
        if self.stale||self.phase!=GameRuntimePhase::Running{return false}
        let Some(owner)=self.capture.geometry.iter().find(|o|o.id==id)else{return false};
        if !next.valid(){return false}
        let Ok(b)=sphere(&owner.mesh,next.position,next.scale)else{return false};
        let spheres:Vec<_>=self.capture.owner_bounds.iter().map(|(n,v)|if *n==id{b}else{Sphere{center:v.center,radius:v.radius}}).collect();
        if union(&spheres).is_err(){return false}
        let Some(child)=self.capture.authored.node(self.capture.authored.root).and_then(|root|root.children.iter().position(|n|*n==id)).and_then(|i|u16::try_from(i).ok())else{return false};
        let Some(input)=&self.input else{return false};let Some(rev)=self.revision.checked_add(1)else{return false};
        if !input.submit_scene_transform(self.session,rev,child,next){return false}
        self.revision=rev;true
    }
    pub fn set_navigation(&mut self,mut next:Navigation)->bool{
        if let Some(bounds)=self.capture.all_bounds(){next.scene=bounds;}
        if self.preview.is_some()||self.stale||self.phase!=GameRuntimePhase::Running||self.navigation==next{return false}
        let Some(pose)=next.pose()else{return false};let Some(input)=&self.input else{return false};let Some(rev)=self.revision.checked_add(1)else{return false};
        if !input.submit_scene_pose(self.session,rev,pose){return false}
        self.revision=rev;self.navigation=next;true
    }
}
#[derive(Clone,Copy,Debug)]
struct Sphere{center:Vec3,radius:f64}
fn finite(v:Vec3)->bool{[v.x,v.y,v.z].iter().all(|n|n.is_finite()&&n.abs()<=1e5)}
fn sphere(mesh:&StaticMesh,position:Vec3,scale:Vec3)->Result<Sphere,String>{
    if !finite(position)||!finite(scale)||[scale.x,scale.y,scale.z].contains(&0.){return Err("Mesh transform outside Scene 3D preview limits".into())}
    let mut radius=0f64;
    for &i in &mesh.indices{
        let i=usize::from(i)*3;let p=Vec3::new(f64::from(mesh.positions[i])*scale.x,f64::from(mesh.positions[i+1])*scale.y,f64::from(mesh.positions[i+2])*scale.z);
        let len=p.x.hypot(p.y).hypot(p.z);if !len.is_finite()||len>1e5{return Err("Mesh geometry outside Scene 3D preview limits".into())}radius=radius.max(len);
    }
    Ok(Sphere{center:position,radius:radius.max(0.001)})
}
fn union(spheres:&[Sphere])->Result<Sphere,String>{
    if spheres.is_empty(){return Err("Scene 3D requires at least one active visible root static mesh".into())}
    let mut lo=Vec3::new(f64::INFINITY,f64::INFINITY,f64::INFINITY);let mut hi=Vec3::new(f64::NEG_INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY);
    for s in spheres{
        if !finite(s.center)||!s.radius.is_finite()||s.radius<=0.||s.radius>1e5{return Err("Invalid mesh volume".into())}
        lo.x=lo.x.min(s.center.x-s.radius);lo.y=lo.y.min(s.center.y-s.radius);lo.z=lo.z.min(s.center.z-s.radius);
        hi.x=hi.x.max(s.center.x+s.radius);hi.y=hi.y.max(s.center.y+s.radius);hi.z=hi.z.max(s.center.z+s.radius);
    }
    let center=Vec3::new((lo.x+hi.x)/2.,(lo.y+hi.y)/2.,(lo.z+hi.z)/2.);
    let radius=((hi.x-lo.x)/2.).hypot((hi.y-lo.y)/2.).hypot((hi.z-lo.z)/2.).max(0.1);
    if !finite(center)||!radius.is_finite()||radius>1e5{return Err("Scene volume exceeds camera preview budget".into())}
    Ok(Sphere{center,radius})
}
fn camera(scene:&mut Scene,volume:Sphere,projection:Projection)->Result<(NodeId,Navigation),String>{
    let nav=Navigation::fitted(Bounds{center:volume.center,radius:volume.radius},projection).ok_or("Editor Camera outside preview budget")?;
    let pose=nav.pose().ok_or("Invalid Editor Camera pose")?;
    let id=scene.create_node(scene.root,"__EditorSceneCamera",None).map_err(|e|e.to_string())?;
    let component=ComponentId(scene.alloc_id());
    let n=scene.node_mut(id).ok_or("Missing snapshot camera")?;
    n.position=nav.position();n.rotation=Vec3::new(nav.pitch,nav.yaw,0.);n.layer=DEFAULT_LAYER;
    n.components.push(Component{id:component,type_id:"cc.Camera".into(),enabled:true,props:[
        ("projection",Value::Enum(i64::from(pose.projection))),
        ("fov",Value::Float(super::scene_navigation::FOV)),
        ("orthoHeight",Value::Float(pose.ortho_height)),
        ("near",Value::Float(pose.near)),
        ("far",Value::Float(pose.far)),
        ("clearFlags",Value::Enum(7)),("clearColor",Value::Color(Color::rgba(14,26,46,255))),
        ("visibility",Value::Int(DEFAULT_LAYER)),("priority",Value::Int(0)),
    ].into_iter().map(|(k,v)|(k.into(),v)).collect()});
    Ok((id,nav))
}

pub fn prepare(ctx:&EditorContext,projection:Projection)->Result<(BuildSnapshot,Capture),String>{
    if ctx.prefab_edit_url().is_some(){return Err("Exit prefab editing before Scene 3D".into())}
    if ctx.scene.len()>1024||serde_json::to_vec(&ctx.scene).map_err(|e|e.to_string())?.len()>4*1024*1024{return Err("Scene 3D supports up to 1024 authored nodes / 4 MiB source graph".into())}
    let root=ctx.scene.node(ctx.scene.root).ok_or("Missing scene root")?;
    if root.position!=Vec3::ZERO||root.rotation!=Vec3::ZERO||root.scale!=Vec3::ONE{return Err("Scene 3D root transform must be identity until hierarchical picking is supported".into())}
    let stamp=Stamp::capture(ctx);let authored=ctx.scene.clone();let mut snapshot=ctx.capture_build_snapshot();
    let assets=ctx.assets_repo().scan()?;let mut meshes=BTreeMap::<String,(String,Arc<StaticMesh>)>::new();
    let mut geometry=vec![];let mut spheres=vec![];let mut owner_bounds=vec![];let mut omitted=0usize;
    let ids:Vec<_>=authored.nodes().map(|n|n.id).collect();
    for id in ids{
        let src=authored.node(id).ok_or("Missing captured node")?;
        let mut candidates=src.components.iter().filter(|c|c.type_id=="cc.MeshRenderer"&&c.enabled);
        let renderer=candidates.next();
        let keep=ctx.editor_node_visible(id)&&authored.active_in_hierarchy(id)&&renderer.is_some();
        let mut component=None;
        if keep{
            if candidates.next().is_some()||id==authored.root||src.parent!=Some(authored.root){return Err("Scene 3D currently supports one static MeshRenderer per root child; nested/duplicate renderer unsupported".into())}
            if spheres.len()>=64{return Err("Scene 3D supports up to 64 static mesh owners".into())}
            if ![src.rotation.x,src.rotation.y,src.rotation.z].iter().all(|v|v.is_finite()&&v.abs()<=36000.){return Err("Invalid mesh rotation".into())}
            let mut r=renderer.unwrap().clone();
            let Some(Value::Asset(Some(mesh)))=r.get("mesh")else{return Err("Mesh asset missing".into())};
            if !meshes.contains_key(mesh){
                if meshes.len()>=16{return Err("Scene 3D supports up to 16 distinct meshes".into())}
                let mut found=assets.iter().filter(|a|a.uuid==*mesh);
                let a=found.next().ok_or("Missing mesh identity")?;
                if found.next().is_some()||a.is_dir||a.editor_only||a.asset_type!="model"||!a.url.to_ascii_lowercase().ends_with(".mesh"){return Err("Expected unique runtime .mesh asset".into())}
                let bytes=ctx.assets_repo().read_mesh_bytes(&a.url)?;
                meshes.insert(mesh.clone(),(a.url.clone(),Arc::new(StaticMesh::parse(&bytes)?)));
            }
            let (url,data)=meshes.get(mesh).ok_or("Mesh missing")?;
            let b=sphere(data,src.position,src.scale)?;
            geometry.push(Owner{id,uuid:mesh.clone(),url:url.clone(),mesh:data.clone(),transform:super::scene3d_edit::Transform::from_node(src)});spheres.push(b);owner_bounds.push((id,Bounds{center:b.center,radius:b.radius}));
            // Shadow passes unsupported by this managed unlit mesh profile.
            r.props.insert("shadowCastingMode".into(),Value::Enum(0));
            component=Some(r);
        }
        let n=snapshot.scene.node_mut(id).ok_or("Missing snapshot node")?;
        omitted+=src.components.iter().filter(|c|c.type_id!="cc.Camera").count().saturating_sub(usize::from(component.is_some()));
        n.components=component.into_iter().collect();
        n.prefab=None;
        if keep{n.layer=DEFAULT_LAYER;}
    }
    let volume=union(&spheres)?;let (cam,initial)=camera(&mut snapshot.scene,volume,projection)?;
    snapshot.design=(f64::from(WIDTH),f64::from(HEIGHT));
    // Reference viewport uses the real Camera V2 producer; scripts/interfaces
    // are not included in the private geometry snapshot.
    snapshot.interfaces.clear();snapshot.implementations.clear();
    let capture=Capture{stamp,authored,source_url:ctx.scene_url.clone(),projection,camera:cam,owners:spheres.len(),omitted,initial,owner_bounds,geometry};
    if !capture.current(ctx){return Err("Scene changed during capture".into())}
    Ok((snapshot,capture))
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
    #[test]
    fn separate_camera_and_editor_visibility_preserve_authored_graph(){
        let fixture=LayoutSaveFixture::new();let mut ctx=fixture.open();let original=ctx.scene.clone();let bytes=fixture.bytes();
        for projection in [Projection::Perspective,Projection::Orthographic]{
            let (s,c)=prepare(&ctx,projection).unwrap();assert_eq!(c.owners,3);assert_eq!(ctx.scene,original);assert!(ctx.history.is_empty());fixture.assert_unchanged(&bytes);
            assert_eq!(s.scene.nodes().filter(|n|n.component("cc.Camera").is_some()).count(),1);
            let n=s.scene.node(c.camera).unwrap();assert_eq!(n.component("cc.Camera").unwrap().get("projection"),Some(&Value::Enum(if projection==Projection::Perspective{1}else{0})));
            assert!(ctx.scene.node(c.camera).is_none());assert_eq!(s.design,(1280.,720.));assert!(c.current(&ctx));
            for id in [NodeId(4),NodeId(6),NodeId(8)]{assert_eq!(s.scene.node(id).unwrap().position,original.node(id).unwrap().position);}
        }
        let (_,before)=prepare(&ctx,Projection::Perspective).unwrap();assert!(ctx.set_editor_node_hidden(NodeId(8),true));assert!(!before.current(&ctx));
        let (s,c)=prepare(&ctx,Projection::Perspective).unwrap();assert_eq!(c.owners,2);assert!(s.scene.node(NodeId(8)).unwrap().component("cc.MeshRenderer").is_none());
        assert!(ctx.scene.node(NodeId(8)).unwrap().component("cc.MeshRenderer").is_some());assert_eq!(ctx.scene,original);
    }
    #[test]
    fn snapshot_omits_scripts_not_source_and_rejects_nested_mesh(){
        let fixture=LayoutSaveFixture::new();let mut ctx=fixture.open();
        let id=ComponentId(ctx.scene.alloc_id());ctx.scene.node_mut(NodeId(4)).unwrap().components.push(Component{id,type_id:"game.Script".into(),enabled:true,props:Default::default()});
        let authored=ctx.scene.clone();let (s,c)=prepare(&ctx,Projection::Perspective).unwrap();assert!(c.omitted>=1);assert!(s.scene.node(NodeId(4)).unwrap().component("game.Script").is_none());assert_eq!(ctx.scene,authored);
        let parent=ctx.scene.create_node(ctx.scene.root,"Parent",None).unwrap();ctx.scene.reparent(NodeId(4),parent,0).unwrap();
        assert!(prepare(&ctx,Projection::Perspective).err().unwrap().contains("nested"));
    }
    #[test]
    fn conservative_fit_for_both_projections_and_nonfinite_rejected(){
        let s=union(&[Sphere{center:Vec3::new(-10.,0.,0.),radius:4.},Sphere{center:Vec3::new(90.,2.,0.),radius:4.}]).unwrap();
        let mut scene=Scene::new("Camera");
        for p in [Projection::Perspective,Projection::Orthographic]{
            let (id,_)=camera(&mut scene,s,p).unwrap();let n=scene.node(id).unwrap();let c=n.component("cc.Camera").unwrap();
            let d=Vec3::new(n.position.x-s.center.x,n.position.y-s.center.y,n.position.z-s.center.z);let len=d.x.hypot(d.y).hypot(d.z);
            assert!(len*(22.5f64.to_radians().sin())>s.radius);
            assert!(c.get("near").unwrap().as_f64().unwrap()<len-s.radius&&c.get("far").unwrap().as_f64().unwrap()>len+s.radius);
        }
        assert!(union(&[Sphere{center:Vec3::new(f64::NAN,0.,0.),radius:1.}]).is_err());
    }
}

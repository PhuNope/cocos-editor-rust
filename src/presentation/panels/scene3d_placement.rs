//! Authored root-mesh insertion from a fitted, acknowledged native Scene frame.
//! The preview has no history or filesystem side effects. Topology changes
//! deliberately require a new contained snapshot after confirmed Stop/Join.
use crate::{application::{EditorContext,commands::InsertSubtree,scene3d::Stamp,scene3d_edit::{self as edit,Viewport}},domain::{Vec3,Value,Component,ComponentId,NodeId,static_mesh::StaticMesh,asset::AssetInfo}};
use std::sync::Arc;
#[derive(Clone,Debug,PartialEq,Eq,serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Material{tint:[u8;3]}
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct Source{mesh:AssetInfo,material:AssetInfo,data:Arc<StaticMesh>,tint:Material}
impl Source{
    pub fn matches(&self,mesh:&str,material:&str)->bool{self.mesh.uuid==mesh&&self.material.uuid==material}
    pub fn read(ctx:&EditorContext,mesh:&str,material:&str)->Result<Self,String>{
        let entries=ctx.assets_repo().scan()?;
        let resolve=|uuid:&str,kind:&str,extension:&str|->Result<AssetInfo,String>{
            let mut found=entries.iter().filter(|a|a.uuid==uuid);
            let a=found.next().ok_or("Asset missing")?;
            if found.next().is_some()||a.is_dir||a.editor_only||a.asset_type!=kind||!a.url.to_ascii_lowercase().ends_with(extension){return Err(format!("Expected unique runtime {extension} asset"))}
            Ok(a.clone())
        };
        let mesh=resolve(mesh,"model",".mesh")?;let material=resolve(material,"material",".mtl")?;
        let data=Arc::new(StaticMesh::parse(&ctx.assets_repo().read_mesh_bytes(&mesh.url)?)?);
        let tint:Material=serde_json::from_slice(&ctx.assets_repo().read_resource_bytes(&material.url,4096)?).map_err(|_|"Choose a compatible opaque .mtl (RGB tint)")?;
        Ok(Self{mesh,material,data,tint})
    }
    fn same_source(&self,other:&Self)->bool{
        self.mesh.uuid==other.mesh.uuid&&self.mesh.url==other.mesh.url&&self.material.uuid==other.material.uuid&&self.material.url==other.material.url
            &&self.data==other.data&&self.tint==other.tint
    }
    fn vertex(&self,i:u16)->Vec3{let i=usize::from(i)*3;Vec3::new(self.data.positions[i] as f64,self.data.positions[i+1] as f64,self.data.positions[i+2] as f64)}
    pub fn triangles(&self,at:Vec3)->impl Iterator<Item=[Vec3;3]>+'_{
        self.data.indices.chunks_exact(3).map(move|i|[edit::add(at,self.vertex(i[0])),edit::add(at,self.vertex(i[1])),edit::add(at,self.vertex(i[2]))])
    }
    fn valid_at(&self,at:Vec3)->bool{
        let valid=|p:Vec3|[p.x,p.y,p.z].into_iter().all(|x|x.is_finite()&&x.abs()<=1e5);
        valid(at)&&self.triangles(at).all(|t|t.into_iter().all(valid))
    }
}
#[derive(Clone)]
pub(crate) struct Draft{pub source:Source,pub at:Vec3,session:u64,revision:u64,stamp:Stamp}
pub(crate) fn draft(ctx:&EditorContext,source:&Source,view:Viewport,uv:[f64;2],ground_only:bool,snap:bool)->Option<Draft>{
    let s=ctx.scene3d.as_ref()?;if !s.pick_ready(ctx)||s.frame.as_ref().and_then(|f|Viewport::new(s.navigation,f.size))!=Some(view)||s.capture.owners>=64||ctx.scene.len()>=1024||ctx.editor_node_locked(ctx.scene.root){return None}
    let exact=if ground_only{None}else{edit::hit_world(&s.capture.geometry,view,uv).map(|(_,p)|p)};
    let mut at=exact.or_else(||edit::ground(view,uv))?;
    if snap{let f=|v:f64|(v*2.).round()/2.;at=Vec3::new(f(at.x),f(at.y),f(at.z));}
    if !source.valid_at(at)||!s.capture.addition_fits(&source.data,at){return None}
    let meshes:std::collections::BTreeSet<_>=s.capture.geometry.iter().map(|o|o.uuid.as_str()).chain([source.mesh.uuid.as_str()]).collect();
    let mut materials=std::collections::BTreeSet::new();
    for o in &s.capture.geometry{
        if let Some(Value::Array(v))=ctx.scene.node(o.id).and_then(|n|n.component("cc.MeshRenderer")).and_then(|c|c.get("materials")){
            for m in v{if let Value::Asset(Some(m))=m{materials.insert(m.as_str());}}
        }
    }
    materials.insert(&source.material.uuid);
    if meshes.len()>16||materials.len()>16{return None}
    Some(Draft{source:source.clone(),at,session:s.session.get(),revision:s.revision,stamp:Stamp::capture(ctx)})
}
pub(crate) fn place(ctx:&mut EditorContext,d:Draft)->Result<NodeId,String>{
    let s=ctx.scene3d.as_ref().filter(|s|s.session.get()==d.session&&s.revision==d.revision&&s.pick_ready(ctx)&&d.stamp.is_current(ctx))
        .ok_or("Scene frame or document changed")?;
    if s.capture.owners>=64||ctx.scene.len()>=1024||ctx.editor_node_locked(ctx.scene.root)||!d.source.valid_at(d.at)||!s.capture.addition_fits(&d.source.data,d.at){return Err("Scene mesh placement exceeds limits or root locked".into())}
    if !d.source.same_source(&Source::read(ctx,&d.source.mesh.uuid,&d.source.material.uuid)?){return Err("Mesh or Material changed during drag".into())}
    let projection=s.navigation.projection;
    let mut detached=ctx.scene.clone();let root=detached.root;
    let name=detached.unique_child_name(root,d.source.mesh.name.rsplit_once('.').map_or(d.source.mesh.name.as_str(),|(n,_)|n));
    let id=detached.create_node(root,&name,None).map_err(|e|e.to_string())?;let cid=ComponentId(detached.alloc_id());
    let n=detached.node_mut(id).ok_or("Missing new mesh node")?;
    n.position=d.at;n.layer=1<<30;
    n.components.push(Component{id:cid,type_id:"cc.MeshRenderer".into(),enabled:true,props:[
        ("mesh".into(),Value::Asset(Some(d.source.mesh.uuid))),
        ("materials".into(),Value::Array(vec![Value::Asset(Some(d.source.material.uuid))])),
        ("shadowCastingMode".into(),Value::Enum(0)),
    ].into_iter().collect()});
    let tree=detached.remove_subtree(id).map_err(|e|e.to_string())?;
    if !ctx.execute(Box::new(InsertSubtree::new("Place Scene 3D mesh",tree))){return Err("Scene mesh placement rejected".into())}
    ctx.selection.select_node(id);
    let stamp=Stamp::capture(ctx);
    if let Some(s)=&mut ctx.scene3d{s.restart=Some((projection,stamp));}
    Ok(id)
}

#[cfg(test)]mod tests{
 use super::*;use crate::application::{scene3d::{prepare,Projection,ViewSession},managed_game_lifecycle::{ManagedGameLifecycle,GameRuntimePhase,CameraFrame}};
 #[test]fn fresh_mesh_drop_is_one_undo_no_disk_and_restart_credit(){
  let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();let saved=f.bytes();
  for n in [NodeId(4),NodeId(6),NodeId(8)]{ctx.scene.remove_subtree(n).unwrap();}
  let (_,capture)=prepare(&ctx,Projection::Perspective).unwrap();assert_eq!(capture.owners,0);
  let nav=capture.initial;let id=ManagedGameLifecycle::default().begin().unwrap();
  ctx.scene3d=Some(ViewSession{session:id,capture,phase:GameRuntimePhase::Running,frame:Some(Arc::new(CameraFrame{session:id,director_frame:1,size:[800,450],rgba:Arc::new(vec![0;800*450*4]),scene_pose_revision:Some(0),projection:None})),stale:false,navigation:nav,revision:0,input:None,preview:None,restart:None});
  let mesh=ctx.assets.iter().find(|a|a.url.ends_with("crystal.mesh")).unwrap().uuid.clone();
  let material=ctx.assets.iter().find(|a|a.url.ends_with("crystal.mtl")).unwrap().uuid.clone();
  let src=Source::read(&ctx,&mesh,&material).unwrap();assert!(Source::read(&ctx,&material,&material).is_err());
  let view=Viewport::new(nav,[800,450]).unwrap();let count=ctx.scene.len();
  assert!(draft(&ctx,&src,view,[-0.1,0.5],true,true).is_none());
  let d=draft(&ctx,&src,view,[0.5,0.5],true,true).unwrap();assert_eq!(d.at,Vec3::ZERO);
  assert_eq!(ctx.scene.len(),count);assert!(ctx.history.is_empty());
  ctx.scene3d.as_mut().unwrap().revision=1;assert!(place(&mut ctx,d.clone()).is_err());
  ctx.scene3d.as_mut().unwrap().revision=0;
  let file=f.root().join("assets/crystal.mtl");let original_material=std::fs::read(&file).unwrap();
  std::fs::write(&file,br#"{"tint":[1,2,3]}"#).unwrap();
  assert!(place(&mut ctx,d.clone()).is_err());assert!(ctx.history.is_empty());
  std::fs::write(&file,original_material).unwrap();
  let inserted=place(&mut ctx,d).unwrap();assert_eq!(ctx.scene.len(),count+1);assert_eq!(ctx.history.len(),1);
  assert_eq!(ctx.selection.nodes(),[inserted]);assert!(ctx.scene3d.as_ref().unwrap().restart.unwrap().1.is_current(&ctx));
  assert_eq!(ctx.scene.node(inserted).unwrap().component("cc.MeshRenderer").unwrap().get("mesh"),Some(&Value::Asset(Some(mesh))));
  ctx.undo();assert!(!ctx.scene.contains(inserted));assert!(!ctx.scene3d.as_ref().unwrap().restart.unwrap().1.is_current(&ctx));f.assert_unchanged(&saved);
 }
}

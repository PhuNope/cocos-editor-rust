//! Admission, explicit asset publication and authored history for GD18.
use super::{EditorContext,commands::{Batch,InsertSubtree,NodeField,SetNodeField},scene3d::{self,Stamp,Projection}};
use crate::domain::{self,advanced_tools as model,asset::AssetInfo,static_mesh::StaticMesh,Component,ComponentId,NodeId,Scene,Value,Vec3};
use serde::Deserialize;
use std::collections::BTreeSet;
pub(crate) fn idle(ctx:&EditorContext)->Result<(),String>{
    if ctx.playing||ctx.runtime_reserved()||ctx.build_busy()||ctx.packages_busy()||ctx.asset_identity_busy()||ctx.prefab_edit_url().is_some(){return Err("Stop runtime/build/import and exit Prefab Stage".into())}
    Ok(())
}
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct MeshSource{pub asset:AssetInfo,pub mesh:StaticMesh,raw:Vec<u8>}
fn unique(ctx:&EditorContext,id:&str,kind:&str,extension:&str)->Result<AssetInfo,String>{
    let all=ctx.assets_repo().scan()?;let mut found=all.iter().filter(|a|a.uuid==id);
    let a=found.next().ok_or("Asset UUID not found")?;
    if found.next().is_some()||a.is_dir||a.editor_only||a.asset_type!=kind||!a.url.to_ascii_lowercase().ends_with(extension){return Err(format!("Expected a unique runtime {extension} asset"))}
    Ok(a.clone())
}
impl MeshSource{
    pub fn load(ctx:&EditorContext,id:&str)->Result<Self,String>{
        let asset=unique(ctx,id,"model",".mesh")?;
        let raw=ctx.assets_repo().read_mesh_bytes(&asset.url)?;
        let mesh=StaticMesh::parse(&raw)?;
        Ok(Self{asset,mesh,raw})
    }
    pub fn digest(&self)->String{use sha2::{Digest,Sha256};format!("{:x}",Sha256::digest(&self.raw))}
    pub fn current(&self,ctx:&EditorContext)->bool{Self::load(ctx,&self.asset.uuid).is_ok_and(|a|a.asset.uuid==self.asset.uuid&&a.asset.url==self.asset.url&&a.raw==self.raw)}
}
pub(crate) type LoadedRecipe=super::tile_authoring::Loaded<model::Recipe>;
fn verify_recipe(ctx:&EditorContext,recipe:&model::Recipe)->Result<Option<MeshSource>,String>{
    recipe.validate()?;
    if let model::RecipeBody::Grid{source_uuid,source_sha256,draft}=&recipe.body{
        let source=MeshSource::load(ctx,source_uuid)?;
        if &source.digest()!=source_sha256{return Err("Grid source bytes changed; create a new reviewed recipe".into())}
        if draft.cells.iter().flatten().any(Option::is_some){draft.bake(&source.mesh)?;}
        Ok(Some(source))
    }else{Ok(None)}
}
pub(crate) fn load_recipe(ctx:&EditorContext,id:&str)->Result<(LoadedRecipe,Option<MeshSource>),String>{
    let file=super::tile_authoring::load::<model::Recipe>(ctx,id,"advancedmesh")?;
    let source=verify_recipe(ctx,&file.value)?;Ok((file,source))
}
pub(crate) fn create_recipe(ctx:&mut EditorContext,name:&str,r:&model::Recipe)->Result<LoadedRecipe,String>{
    idle(ctx)?;verify_recipe(ctx,r)?;super::tile_authoring::create(ctx,name,"advancedmesh",r)
}
pub(crate) fn save_recipe(ctx:&mut EditorContext,old:&LoadedRecipe,r:&model::Recipe)->Result<LoadedRecipe,String>{
    idle(ctx)?;verify_recipe(ctx,r)?;super::tile_authoring::write(ctx,old,"advancedmesh",r)
}
/// Publish an actual native managed static mesh asset exclusively. Asset
/// creation is separate from a scene transaction; Undo never deletes a file
/// someone could have referenced in another document.
pub(crate) fn publish(ctx:&mut EditorContext,name:&str,m:&StaticMesh,source:Option<&MeshSource>)->Result<String,String>{
    idle(ctx)?;
    if name.is_empty()||name.len()>48||!name.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'-')){return Err("Use 1–48 letters, digits, underscores or dashes".into())}
    let upper=name.to_ascii_uppercase();
    if matches!(upper.as_str(),"CON"|"PRN"|"AUX"|"NUL")||["COM","LPT"].iter().any(|p|upper.strip_prefix(*p).is_some_and(|s|matches!(s,"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9"))){return Err("Reserved Windows name".into())}
    if ctx.assets_repo().scan()?.iter().any(|a|a.url.eq_ignore_ascii_case(&format!("db://assets/{name}.mesh"))){return Err("Output asset already exists".into())}
    if source.is_some_and(|s|!s.current(ctx)){return Err("Source bytes or UUID changed; reload source".into())}
    let raw=model::encode(m)?;StaticMesh::parse(&raw)?;
    let url=ctx.assets_repo().create_file("db://assets",&format!("{name}.mesh"),&raw)?;
    ctx.refresh_assets();Ok(url)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tint{tint:[u8;3]}
/// Insert a persisted generated mesh using the existing static renderer.
/// Explicitly choose material; no runtime synthetic path or hidden defaults.
pub(crate) fn place(ctx:&mut EditorContext,source:&MeshSource,material:&str,at:Vec3)->Result<NodeId,String>{
    idle(ctx)?;
    if !source.current(ctx){return Err("Mesh changed; reload before placement".into())}
    let mat=unique(ctx,material,"material",".mtl")?;
    let bytes=ctx.assets_repo().read_resource_bytes(&mat.url,4096)?;
    let Tint{tint:_tint}=serde_json::from_slice::<Tint>(&bytes).map_err(|_|"Choose an opaque managed RGB tint .mtl")?;
    if ![at.x,at.y,at.z].into_iter().all(|a|a.is_finite()&&a.abs()<=10000.)||ctx.scene.len()>=1024||ctx.editor_node_locked(ctx.scene.root){return Err("Invalid placement or scene/root limit".into())}
    let (_,capture)=scene3d::prepare(ctx,Projection::Perspective)?;
    if !capture.addition_fits(&source.mesh,at){return Err("Mesh would exceed Scene3D view bounds".into())}
    let mut meshes=BTreeSet::from([source.asset.uuid.as_str()]);
    let mut materials=BTreeSet::from([material]);
    let mut owners=0;
    for node in ctx.scene.nodes(){for component in node.components.iter().filter(|c|c.type_id=="cc.MeshRenderer"){
        owners+=1;
        if let Some(Value::Asset(Some(id)))=component.get("mesh"){meshes.insert(id);}
        if let Some(Value::Array(a))=component.get("materials"){for v in a{if let Value::Asset(Some(id))=v{materials.insert(id);}}}
    }}
    if owners>=64||meshes.len()>16||materials.len()>16{return Err("Managed Camera mesh/material budget exceeded".into())}
    if !source.current(ctx)||unique(ctx,material,"material",".mtl")?.url!=mat.url||ctx.assets_repo().read_resource_bytes(&mat.url,4096)?!=bytes{return Err("Mesh or material changed during review".into())}
    let mut draft=ctx.scene.clone();let root=draft.root;
    let name=draft.unique_child_name(root,source.asset.name.trim_end_matches(".mesh"));
    let id=draft.create_node(root,&name,None).map_err(|e|e.to_string())?;let cid=ComponentId(draft.alloc_id());
    let node=draft.node_mut(id).ok_or("Missing new node")?;
    node.position=at;node.layer=1<<30;
    node.components.push(Component{id:cid,type_id:"cc.MeshRenderer".into(),enabled:true,props:[
        ("mesh".into(),Value::Asset(Some(source.asset.uuid.clone()))),
        ("materials".into(),Value::Array(vec![Value::Asset(Some(mat.uuid))])),
        ("shadowCastingMode".into(),Value::Enum(0)),
    ].into_iter().collect()});
    let tree=draft.remove_subtree(id).map_err(|e|e.to_string())?;
    if !ctx.execute(Box::new(InsertSubtree::new("Place generated static mesh",tree))){return Err("Scene command rejected".into())}
    ctx.selection.select_node(id);
    Ok(id)
}
#[derive(Clone,Debug)]
pub(crate) struct IkDraft{stamp:Stamp,scene:Scene,pub ids:[NodeId;3],pub angles:[f64;2],pub lengths:[f64;2],pub target:[f64;2]}
impl IkDraft{
    /// Root directly under scene, then two children with unit scale and local
    /// +X translations. Target in the root-pivot axes of its parent.
    pub fn review(ctx:&EditorContext,ids:[NodeId;3],target:[f64;2],bend_positive:bool)->Result<Self,String>{
        idle(ctx)?;
        let [a,b,c]=ids;
        if a==b||b==c||c==a{return Err("Choose three distinct chain nodes".into())}
        let [root,mid,tip]=[a,b,c].map(|id|ctx.scene.node(id).ok_or("Chain node missing"));
        let (root,mid,tip)=(root?,mid?,tip?);
        let valid=|id:&domain::Node|id.scale==Vec3::ONE&&id.rotation.x==0.&&id.rotation.y==0.&&id.rotation.z.is_finite()&&id.position.x.is_finite()&&id.position.y.is_finite()&&id.position.z.is_finite()&&id.prefab.is_none()&&!ctx.editor_node_locked(id.id);
        if root.parent!=Some(ctx.scene.root)||mid.parent!=Some(a)||tip.parent!=Some(b)||![root,mid,tip].into_iter().all(valid)||mid.position.y!=0.||mid.position.z!=0.||tip.position.y!=0.||tip.position.z!=0.{return Err("Need a root-level, unlocked non-prefab planar +X unit-scale chain".into())}
        // Reject if unrelated authored subtrees would rotate or an animation
        // owns any affected nodes; allow visual components on the chain.
        if root.children!=vec![b]||mid.children!=vec![c]||!tip.children.is_empty()||[root,mid,tip].into_iter().any(|n|n.component("cc.Camera").is_some()||n.components.iter().any(|c|c.type_id.contains("RigidBody")||c.type_id.contains("Collider")||c.type_id.contains("Animation")))||
            ctx.scene.animation.clips.iter().flat_map(|c|&c.tracks).any(|t|ids.contains(&t.target)){return Err("Chain has branches, camera/physics/animation binding".into())}
        let lengths=[mid.position.x,tip.position.x];let angles=model::solve_ik(lengths[0],lengths[1],target,bend_positive)?;
        Ok(Self{stamp:Stamp::capture(ctx),scene:ctx.scene.clone(),ids:ids,angles,lengths,target})
    }
    pub fn apply(self,ctx:&mut EditorContext)->Result<(),String>{
        idle(ctx)?;
        if !self.stamp.is_current(ctx)||self.scene!=ctx.scene{return Err("Scene or editor state changed; review the chain again".into())}
        let changes=self.ids[..2].iter().zip(self.angles).map(|(&id,angle)|Box::new(SetNodeField::new(id,NodeField::Rotation(Vec3::new(0.,0.,angle)))) as Box<dyn super::commands::Command>).collect();
        if !ctx.execute(Box::new(Batch::new("Bake planar IK pose",changes))){return Err("IK pose command rejected".into())}Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn publish_exclusive_and_place_one_undo(){
        let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();let before=f.bytes();
        let m=model::Terrain::default().bake().unwrap();
        let scene_before=ctx.scene.clone();let url=publish(&mut ctx,"gd18_terrain",&m,None).unwrap();
        assert!(publish(&mut ctx,"gd18_terrain",&m,None).is_err());assert_eq!(ctx.scene,scene_before);
        let source=MeshSource::load(&ctx,&ctx.asset(&url).unwrap().uuid).unwrap();assert_eq!(source.mesh,m);
        let material=ctx.assets.iter().find(|a|a.url.ends_with("crystal.mtl")).unwrap().uuid.clone();
        let id=place(&mut ctx,&source,&material,Vec3::ZERO).unwrap();assert!(ctx.scene.node(id).unwrap().component("cc.MeshRenderer").is_some());
        let (_,capture)=scene3d::prepare(&ctx,Projection::Perspective).unwrap();assert_eq!(capture.owners,4);
        ctx.undo();assert_eq!(ctx.scene.node(id),None);ctx.redo();assert!(ctx.scene.node(id).is_some());assert!(source.current(&ctx));f.assert_unchanged(&before);
    }
    #[test]fn recipe_reopens_checks_source_bytes_and_saves_one_undo(){
        let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();
        let source=MeshSource::load(&ctx,&ctx.assets.iter().find(|a|a.url.ends_with("crystal.mesh")).unwrap().uuid).unwrap();
        let mut grid=model::GridDraft::default();grid.paint(0,0,Some(0)).unwrap();
        let mut r=model::Recipe{version:1,body:model::RecipeBody::Grid{source_uuid:source.asset.uuid.clone(),source_sha256:source.digest(),draft:grid.clone()}};
        let old=create_recipe(&mut ctx,"Grid",&r).unwrap();assert!(old.url.contains("/Editor/"));
        assert_eq!(load_recipe(&ctx,&old.id).unwrap().0.value,r);
        let refs=super::super::filesystem::dependency_owners(ctx.assets_repo(),&super::super::recent_assets::RecentAsset{uuid:source.asset.uuid.clone(),url:source.asset.url.clone()}).unwrap();
        assert!(refs.owners.iter().any(|a|a.asset.uuid==old.id&&a.references==1));
        grid.paint(1,1,Some(2)).unwrap();if let model::RecipeBody::Grid{draft,..}=&mut r.body{*draft=grid;}
        let next=save_recipe(&mut ctx,&old,&r).unwrap();assert_eq!(next.value,r);assert_eq!(ctx.history.len(),1);
        assert!(save_recipe(&mut ctx,&old,&r).is_err());
        ctx.undo();assert_eq!(load_recipe(&ctx,&old.id).unwrap().0.value,old.value);
        ctx.redo();assert_eq!(load_recipe(&ctx,&old.id).unwrap().0.value,r);
        let path=ctx.assets_repo().absolute_path(&source.asset.url).unwrap();let mut changed=std::fs::read(&path).unwrap();changed.push(b' ');std::fs::write(&path,changed).unwrap();
        assert!(load_recipe(&ctx,&old.id).is_err());
    }
    #[test]fn ik_stale_apply_undo_redo(){
        let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();let root=ctx.scene.root;
        let a=ctx.scene.create_node(root,"BoneA",None).unwrap();let b=ctx.scene.create_node(a,"BoneB",None).unwrap();let c=ctx.scene.create_node(b,"Tip",None).unwrap();
        ctx.scene.node_mut(b).unwrap().position=Vec3::new(2.,0.,0.);ctx.scene.node_mut(c).unwrap().position=Vec3::new(1.,0.,0.);
        let d=IkDraft::review(&ctx,[a,b,c],[1.,2.],true).unwrap();
        let initial=ctx.scene.clone();let expected=d.angles;d.apply(&mut ctx).unwrap();assert_eq!(ctx.scene.node(a).unwrap().rotation.z,expected[0]);assert_eq!(ctx.scene.node(b).unwrap().rotation.z,expected[1]);
        ctx.undo();assert_eq!(ctx.scene,initial);ctx.redo();
        let stale=IkDraft::review(&ctx,[a,b,c],[2.,1.],false).unwrap();ctx.undo();assert!(stale.apply(&mut ctx).is_err());
    }
}

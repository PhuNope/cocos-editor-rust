//! Native authored Camera/UITransform/Sprite helpers, only ordinary undoable commands.
use super::{EditorContext,commands::{Batch,Command,NodeField,SetNodeField,SetOptionalProperty}};
use crate::domain::{Component,ComponentId,Scene,NodeId,Value,Vec2,Vec3};
use crate::domain::scene_helpers2d::{self as geo,Frame,SpriteSize};

fn value(ctx:&EditorContext,c:&Component,name:&str)->Option<Value>{
    c.get(name).cloned().or_else(||ctx.schemas.get(&c.type_id)?.property(name).map(|p|p.default_value()))
}
fn editable(ctx:&EditorContext,owner:NodeId)->Result<(),String>{
    if ctx.asset_identity_busy()||!ctx.editor_can_select(owner)||ctx.editor_subtree_locked(owner){return Err("Selection protected, hidden, or editor busy".into())}Ok(())
}
fn field(ctx:&EditorContext,c:&Component,name:&str)->Result<(),String>{
    if ctx.schemas.get(&c.type_id).and_then(|s|s.property(name)).is_none_or(|p|p.hidden||p.readonly){return Err(format!("Field {name} is unavailable or read-only"))}Ok(())
}
fn add_prop(cmds:&mut Vec<Box<dyn Command>>,id:NodeId,c:&Component,name:&str,v:Value){
    if c.get(name)!=Some(&v){cmds.push(Box::new(SetOptionalProperty::new(id,c.id,name,Some(v))))}
}
fn commit(ctx:&mut EditorContext,label:&str,cmds:Vec<Box<dyn Command>>)->Result<bool,String>{
    if cmds.is_empty(){return Ok(false)}
    if ctx.execute(Box::new(Batch::new(label,cmds))){Ok(true)}else{Err("Authoring command rejected".into())}
}
fn add_position(cmds:&mut Vec<Box<dyn Command>>,id:NodeId,current:Vec3,next:Vec3){
    if current!=next{cmds.push(Box::new(SetNodeField::new(id,NodeField::Position(next))))}
}
fn size_anchor(ctx:&EditorContext,c:&Component)->Option<(Vec2,Vec2)>{
    let Value::Vec2(size)=value(ctx,c,"contentSize")? else{return None};
    let Value::Vec2(anchor)=value(ctx,c,"anchorPoint")? else{return None};
    geo::rect(crate::domain::Affine2::IDENTITY,size,anchor)?;Some((size,anchor))
}
pub fn selected_camera(ctx:&EditorContext,scene:&Scene,aspect:f64)->Result<(NodeId,ComponentId,Frame),String>{
    if ctx.selection.nodes().iter().any(|id|scene.node(*id).is_some_and(|n|n.components.iter().filter(|c|c.type_id=="cc.Camera").count()>1)){
        return Err("Ambiguous Camera components".into())
    }
    let mut cameras=ctx.selection.nodes().iter().filter_map(|id|{
        let n=scene.node(*id)?;let mut cs=n.components.iter().filter(|c|c.type_id=="cc.Camera");
        let c=cs.next()?;if cs.next().is_some(){return None}Some((*id,c))
    });
    let (id,c)=cameras.next().ok_or("Select one Orthographic Camera")?;
    if cameras.next().is_some()||!ctx.editor_can_select(id)||!c.enabled||!scene.active_in_hierarchy(id){return Err("Choose one active editable Camera".into())}
    if value(ctx,c,"projection")!=Some(Value::Enum(0)){return Err("Perspective camera has no 2D frame".into())}
    let Some(Value::Float(height))=value(ctx,c,"orthoHeight")else{return Err("Invalid orthoHeight".into())};
    let w=geo::world(scene,id,ctx.prefab_edit_url().is_some(),true).ok_or("Nonplanar, mirrored or singular camera transform")?;
    let f=Frame::new(w,height,aspect).ok_or("Sheared or invalid orthographic frame")?;Ok((id,c.id,f))
}
fn world_rect(ctx:&EditorContext,scene:&Scene,id:NodeId)->Option<[Vec2;4]>{
    let n=scene.node(id)?;let (size,anchor)=size_anchor(ctx,n.component("cc.UITransform")?)?;
    geo::rect(geo::world(scene,id,ctx.prefab_edit_url().is_some(),false)?,size,anchor)
}
fn apply_camera(ctx:&mut EditorContext,id:NodeId,component:ComponentId,frame:Frame,label:&str)->Result<bool,String>{
    editable(ctx,id)?;
    let n=ctx.scene.node(id).ok_or("Camera disappeared")?;
    let c=n.component_by_id(component).filter(|c|c.type_id=="cc.Camera").ok_or("Camera changed")?;
    field(ctx,c,"orthoHeight")?;
    let next=geo::local_position(&ctx.scene,id,ctx.prefab_edit_url().is_some(),frame.center).ok_or("Camera parent inverse failed")?;
    let mut cmds=vec![];add_position(&mut cmds,id,n.position,next);
    if value(ctx,c,"orthoHeight")!=Some(Value::Float(frame.half_height)){add_prop(&mut cmds,id,c,"orthoHeight",Value::Float(frame.half_height));}
    commit(ctx,label,cmds)
}
pub fn fit_camera(ctx:&mut EditorContext,aspect:f64,margin:f64)->Result<bool,String>{
    let (id,component,frame)=selected_camera(ctx,&ctx.scene,aspect)?;
    let mut targets:Vec<_>=ctx.selection.nodes().iter().copied().filter(|p|*p!=id).collect();
    if targets.is_empty(){
        let mut parent=ctx.scene.node(id).and_then(|n|n.parent);
        while let Some(p)=parent{
            let n=ctx.scene.node(p).ok_or("Missing Camera parent")?;
            if n.component("cc.Canvas").is_some()&&n.component("cc.UITransform").is_some(){targets.push(p);break}
            parent=n.parent;
        }
    }
    if targets.is_empty(){return Err("Also select UITransform target(s), or use a Camera below Canvas".into())}
    let mut points=vec![];
    let camera_subtree=ctx.scene.descendants(id);
    for target in targets{
        if camera_subtree.contains(&target){return Err("Cannot fit Camera to its own descendants".into())}
        if !ctx.editor_node_visible(target)||!ctx.scene.active_in_hierarchy(target){return Err("Fit target hidden or inactive".into())}
        let corners=world_rect(ctx,&ctx.scene,target).ok_or("Fit target requires valid planar UITransform")?;
        points.extend(corners);
    }
    let frame=frame.fit(&points,margin).ok_or("Cannot fit reference frame")?;
    apply_camera(ctx,id,component,frame,"Fit 2D Camera")
}
pub fn pixel_camera(ctx:&mut EditorContext,resolution:[u32;2],ppu:f64,snap:bool)->Result<bool,String>{
    let aspect=reference_aspect(resolution).ok_or("Invalid reference resolution")?;
    let (id,c,mut f)=selected_camera(ctx,&ctx.scene,aspect)?;
    f.half_height=geo::pixel_height(resolution[1],ppu).ok_or("Invalid pixels per world unit")?;
    if snap{f.center=geo::pixel_snap(f.center,ppu).ok_or("Invalid camera center")?;}
    if !f.corners(1.).iter().all(|p|geo::finite(*p)){return Err("Camera frame out of bounds".into())}
    apply_camera(ctx,id,c,f,"Set camera pixel density")
}
pub fn reference_aspect(res:[u32;2])->Option<f64>{
    if res.iter().any(|v|!(1..=8192).contains(v)){return None}
    let a=f64::from(res[0])/f64::from(res[1]);(0.05..=20.).contains(&a).then_some(a)
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct SpriteInfo{pub id:NodeId,pub sprite:ComponentId,pub transform:ComponentId,pub size:Vec2,pub anchor:Vec2,pub corners:[Vec2;4],pub pivot:Vec2}
pub fn selected_sprite(ctx:&EditorContext,scene:&Scene)->Result<SpriteInfo,String>{
    let [id]=ctx.selection.nodes()else{return Err("Select exactly one Sprite".into())};
    let n=scene.node(*id).ok_or("Missing Sprite node")?;
    if !ctx.editor_can_select(*id){return Err("Sprite not editable".into())}
    let s=n.component("cc.Sprite").ok_or("Select a Sprite")?;let u=n.component("cc.UITransform").ok_or("Sprite needs UITransform")?;
    if n.components.iter().filter(|c|c.type_id=="cc.Sprite").count()!=1||n.components.iter().filter(|c|c.type_id=="cc.UITransform").count()!=1{return Err("Ambiguous Sprite components".into())}
    if value(ctx,s,"type")!=Some(Value::Enum(0)){return Err("Sprite helpers currently support SIMPLE only".into())}
    let (size,anchor)=size_anchor(ctx,u).ok_or("Invalid Sprite rect")?;
    let w=geo::world(scene,*id,ctx.prefab_edit_url().is_some(),false).ok_or("Sprite transform is nonplanar or singular")?;
    let corners=geo::rect(w,size,anchor).ok_or("Invalid Sprite bounds")?;
    Ok(SpriteInfo{id:*id,sprite:s.id,transform:u.id,size,anchor,corners,pivot:w.apply(Vec2::default())})
}
pub fn texture_dimensions(ctx:&EditorContext,info:SpriteInfo)->Result<[u32;2],String>{
    let c=ctx.scene.node(info.id).and_then(|n|n.component_by_id(info.sprite)).ok_or("Sprite changed")?;
    let Some(Value::Asset(Some(id)))=value(ctx,c,"spriteFrame")else{return Err("Assign a full-image Sprite Frame texture".into())};
    let assets=ctx.assets_repo().scan()?;let mut candidates=assets.iter().filter(|a|a.uuid==id);
    let a=candidates.next().ok_or("Texture missing")?;
    if candidates.next().is_some()||a.editor_only||a.is_dir||a.asset_type!="texture"{return Err("Ambiguous or editor-only texture".into())}
    let bytes=ctx.assets_repo().read_resource_bytes(&a.url,16*1024*1024)?;
    let reader=image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|e|e.to_string())?;
    if !matches!(reader.format(),Some(image::ImageFormat::Png|image::ImageFormat::Jpeg)){return Err("Size helper supports full PNG/JPEG image".into())}
    let (w,h)=reader.into_dimensions().map_err(|e|e.to_string())?;
    if !(1..=4096).contains(&w)||!(1..=4096).contains(&h){return Err("Texture size must be 1–4096".into())}
    let decoded=image::load_from_memory(&bytes).map_err(|e|e.to_string())?;
    if decoded.width()!=w||decoded.height()!=h{return Err("Texture dimensions changed during decode".into())}
    Ok([w,h])
}
pub fn size_sprite(ctx:&mut EditorContext,mode:SpriteSize)->Result<bool,String>{
    let i=selected_sprite(ctx,&ctx.scene)?;editable(ctx,i.id)?;
    let image=texture_dimensions(ctx,i)?;let next=geo::sprite_size(i.size,image,mode).ok_or("Sprite size outside supported range")?;
    let n=ctx.scene.node(i.id).ok_or("Sprite disappeared")?;let s=n.component_by_id(i.sprite).ok_or("Sprite changed")?;let u=n.component_by_id(i.transform).ok_or("UITransform changed")?;
    field(ctx,s,"sizeMode")?;field(ctx,u,"contentSize")?;
    let mut commands=vec![];add_prop(&mut commands,i.id,s,"sizeMode",Value::Enum(0));add_prop(&mut commands,i.id,u,"contentSize",Value::Vec2(next));
    commit(ctx,"Set Sprite texture size",commands)
}
pub fn center_pivot(ctx:&mut EditorContext)->Result<bool,String>{
    let i=selected_sprite(ctx,&ctx.scene)?;editable(ctx,i.id)?;
    let n=ctx.scene.node(i.id).ok_or("Sprite disappeared")?;if !n.children.is_empty(){return Err("Center pivot only on leaf Sprite to preserve children".into())}
    let u=n.component_by_id(i.transform).ok_or("UITransform changed")?;field(ctx,u,"anchorPoint")?;
    let anchor=Vec2::new(0.5,0.5);if i.anchor==anchor{return Ok(false)}
    let next=geo::pivot_position(n.position,n.local_affine(),i.size,i.anchor,anchor).ok_or("Invalid pivot transform")?;
    let mut cmds=vec![];add_position(&mut cmds,i.id,n.position,next);add_prop(&mut cmds,i.id,u,"anchorPoint",Value::Vec2(anchor));commit(ctx,"Center Sprite pivot (keep geometry)",cmds)
}
pub fn flip_sprite(ctx:&mut EditorContext,x:bool)->Result<bool,String>{
    let i=selected_sprite(ctx,&ctx.scene)?;editable(ctx,i.id)?;
    let n=ctx.scene.node(i.id).ok_or("Sprite disappeared")?;if !n.children.is_empty(){return Err("Flip via node scale only on leaf Sprite".into())}
    let mut next=n.scale;if x{next.x=-next.x}else{next.y=-next.y}
    commit(ctx,"Flip Sprite via node scale",vec![Box::new(SetNodeField::new(i.id,NodeField::Scale(next)))])
}
pub fn snap_sprite(ctx:&mut EditorContext,ppu:f64)->Result<bool,String>{
    let i=selected_sprite(ctx,&ctx.scene)?;editable(ctx,i.id)?;
    let n=ctx.scene.node(i.id).ok_or("Sprite disappeared")?;
    let center=geo::pixel_snap(i.pivot,ppu).ok_or("Invalid pixels per world unit")?;
    let next=geo::local_position(&ctx.scene,i.id,ctx.prefab_edit_url().is_some(),center).ok_or("Invalid parent inverse")?;
    let mut cmds=vec![];add_position(&mut cmds,i.id,n.position,next);commit(ctx,"Snap Sprite pivot to pixel grid",cmds)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::application::{profile::EditorProfile,Selection};
    use crate::domain::{ComponentSchema,asset::AssetTypeTable};
    use crate::infrastructure::{fs_repos::{FsSceneRepository,FsAssetRepository,ProjectPaths},scene_export::{export_scene,registry::ProjectRegistry}};
    use std::{path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Fixture{ctx:EditorContext,root:PathBuf}
    impl Drop for Fixture{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.root);}}
    impl Fixture{
        fn new()->Self{
            let root=std::env::temp_dir().join(format!("gd6d-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
            std::fs::create_dir_all(root.join("assets")).unwrap();let paths=ProjectPaths{root:root.clone()};
            let data:serde_json::Value=serde_json::from_str(include_str!("../../data/builtin/package.json")).unwrap();
            let types=AssetTypeTable{types:serde_json::from_value(data["contributions"]["asset_types"].clone()).unwrap()};
            let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types,max_entries:256}));
            for s in data["contributions"]["components"].as_array().unwrap(){ctx.schemas.register(serde_json::from_value::<ComponentSchema>(s.clone()).unwrap());}
            Self{ctx,root}
        }
        fn node(&mut self,parent:NodeId,name:&str)->NodeId{self.ctx.scene.create_node(parent,name,None).unwrap()}
        fn component(&mut self,id:NodeId,class:&str,values:impl IntoIterator<Item=(&'static str,Value)>)->ComponentId{
            let c=ComponentId(self.ctx.scene.alloc_id());let mut props=self.ctx.schemas.get(class).unwrap().default_props();
            props.extend(values.into_iter().map(|(k,v)|(k.into(),v)));self.ctx.scene.node_mut(id).unwrap().components.push(Component{id:c,type_id:class.into(),enabled:true,props});c
        }
        fn texture(&mut self)->String{
            let mut b=std::io::Cursor::new(Vec::new());image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(128,64,image::Rgba([10,20,30,255]))).write_to(&mut b,image::ImageFormat::Png).unwrap();
            let path=self.ctx.assets_repo().create_file("db://assets","Helper.png",b.get_ref()).unwrap();self.ctx.refresh_assets();self.ctx.assets_repo().identity_for_url(&path).unwrap()
        }
    }
    #[test]fn camera_fit_nested_parent_undo_and_native_mapping(){
        let mut h=Fixture::new();let root=h.ctx.scene.root;
        let parent=h.node(root,"Parent");{let n=h.ctx.scene.node_mut(parent).unwrap();n.position=Vec3::new(10.,30.,0.);n.rotation.z=25.;n.scale=Vec3::new(2.,2.,1.);}
        let cam=h.node(parent,"Camera");h.ctx.scene.node_mut(cam).unwrap().position.z=500.;
        let camera=h.component(cam,"cc.Camera",[("projection",Value::Enum(0)),("orthoHeight",Value::Float(20.))]);
        let target=h.node(root,"Target");h.ctx.scene.node_mut(target).unwrap().position=Vec3::new(80.,50.,0.);h.ctx.scene.node_mut(target).unwrap().rotation.z=-31.;
        h.component(target,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(160.,60.))),("anchorPoint",Value::Vec2(Vec2::new(0.1,0.7)))]);
        h.ctx.selection.set(Selection::Nodes(vec![cam,target]));let original=h.ctx.scene.clone();
        assert!(fit_camera(&mut h.ctx,16./9.,0.05).unwrap());assert_eq!(h.ctx.history.len(),1);
        let (_,_,f)=selected_camera(&h.ctx,&h.ctx.scene,16./9.).unwrap();
        for p in world_rect(&h.ctx,&h.ctx.scene,target).unwrap(){let d=Vec2::new(p.x-f.center.x,p.y-f.center.y);assert!((d.x*f.right.x+d.y*f.right.y).abs()<=f.half_height*f.aspect+1e-7);assert!((d.x*f.up.x+d.y*f.up.y).abs()<=f.half_height+1e-7);}
        assert_eq!(h.ctx.scene.node(cam).unwrap().position.z,500.);
        let table=export_scene(&h.ctx.scene,"db://assets/helper.scene",&ProjectRegistry::default()).unwrap().table;
        let c=table.iter().find(|x|x["__type__"]=="cc.Camera").unwrap();assert_eq!(c["_orthoHeight"].as_f64().unwrap(),f.half_height);
        h.ctx.undo();assert_eq!(h.ctx.scene,original);
        h.ctx.redo();assert_eq!(h.ctx.scene.node(cam).unwrap().component_by_id(camera).unwrap().get("orthoHeight"),Some(&Value::Float(f.half_height)));
    }
    #[test]fn native_sprite_sizes_center_pivot_and_no_child_flip(){
        let mut h=Fixture::new();let root=h.ctx.scene.root;let node=h.node(root,"Sprite");
        let tex=h.texture();let s=h.component(node,"cc.Sprite",[("spriteFrame",Value::Asset(Some(tex.clone()))),("type",Value::Enum(0))]);
        let u=h.component(node,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(30.,40.))),("anchorPoint",Value::Vec2(Vec2::new(0.1,0.9)))]);
        {let n=h.ctx.scene.node_mut(node).unwrap();n.position=Vec3::new(5.,7.,2.);n.rotation.z=18.;n.scale=Vec3::new(-2.,3.,1.);}
        h.ctx.selection.select_node(node);let original=h.ctx.scene.clone();
        assert!(size_sprite(&mut h.ctx,SpriteSize::Native).unwrap());assert_eq!(h.ctx.history.len(),1);
        let n=h.ctx.scene.node(node).unwrap();assert_eq!(n.component_by_id(u).unwrap().get("contentSize"),Some(&Value::Vec2(Vec2::new(128.,64.))));assert_eq!(n.component_by_id(s).unwrap().get("sizeMode"),Some(&Value::Enum(0)));
        let before=selected_sprite(&h.ctx,&h.ctx.scene).unwrap().corners;assert!(center_pivot(&mut h.ctx).unwrap());let after=selected_sprite(&h.ctx,&h.ctx.scene).unwrap().corners;
        for (a,b) in before.into_iter().zip(after){assert!((a.x-b.x).abs()<1e-7&&(a.y-b.y).abs()<1e-7);}
        let mut registry=ProjectRegistry::default();
        registry.assets.insert(tex.clone(),crate::infrastructure::scene_export::registry::AssetMapping{runtime_uuid:tex.clone(),asset_class:"cc.SpriteFrame".into()});
        registry.restrict_assets([tex].into_iter().collect());
        let table=export_scene(&h.ctx.scene,"db://assets/sprite.scene",&registry).unwrap().table;
        let sprite=table.iter().find(|r|r["__type__"]=="cc.Sprite").unwrap();
        let transform=table.iter().find(|r|r["__type__"]=="cc.UITransform").unwrap();
        assert_eq!(sprite["_sizeMode"],serde_json::json!(0));
        assert_eq!(transform["_contentSize"],serde_json::json!({"__type__":"cc.Size","width":128.,"height":64.}));
        assert_eq!(h.ctx.history.len(),2);h.ctx.undo();h.ctx.undo();assert_eq!(h.ctx.scene,original);
        h.ctx.redo();h.ctx.redo();assert!(flip_sprite(&mut h.ctx,true).unwrap());
        h.node(node,"Child");assert!(flip_sprite(&mut h.ctx,false).is_err());assert!(center_pivot(&mut h.ctx).is_err());
    }
    #[test]fn pixel_camera_rejects_perspective_and_mirrored_ancestors(){
        let mut h=Fixture::new();let root=h.ctx.scene.root;let cam=h.node(root,"Camera");
        let c=h.component(cam,"cc.Camera",[("projection",Value::Enum(0)),("orthoHeight",Value::Float(20.))]);
        h.ctx.scene.node_mut(cam).unwrap().position=Vec3::new(2.24,-4.24,200.);
        h.ctx.selection.select_node(cam);
        assert!(pixel_camera(&mut h.ctx,[1280,720],2.,true).unwrap());let n=h.ctx.scene.node(cam).unwrap();assert_eq!(n.position,Vec3::new(2.,-4.,200.));assert_eq!(n.component_by_id(c).unwrap().get("orthoHeight"),Some(&Value::Float(180.)));
        h.ctx.scene.node_mut(cam).unwrap().scale.x=-1.;
        assert!(pixel_camera(&mut h.ctx,[1280,720],2.,true).is_err());
        h.ctx.scene.node_mut(cam).unwrap().scale.x=1.;
        h.ctx.scene.node_mut(cam).unwrap().component_by_id_mut(c).unwrap().props.insert("projection".into(),Value::Enum(1));
        assert!(selected_camera(&h.ctx,&h.ctx.scene,16./9.).is_err());assert_eq!(h.ctx.history.len(),1);
    }
}

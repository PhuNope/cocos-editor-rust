use cocos_editor_rs::{domain::{Scene,NodeId,Component,ComponentId,Vec2,Vec3,Value,Color,ui_authoring::{Layout,Mode,Theme,Locale,Region},asset::AssetTypeTable},application::{EditorContext,profile::EditorProfile,ui_authoring as ui,ports::AssetRepository},infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
use std::{fs,path::PathBuf,collections::BTreeMap};
fn ui_node(scene:&mut Scene,parent:NodeId,name:&str,sz:Vec2,pivot:Vec2)->NodeId{
    let id=scene.create_node(parent,name,None).unwrap();let cid=ComponentId(scene.alloc_id());
    scene.node_mut(id).unwrap().components.push(Component{id:cid,type_id:"cc.UITransform".into(),enabled:true,props:BTreeMap::from([("contentSize".into(),Value::Vec2(sz)),("anchorPoint".into(),Value::Vec2(pivot))])});id
}
fn visual(scene:&mut Scene,id:NodeId,kind:&str,props:BTreeMap<String,Value>){
    let cid=ComponentId(scene.alloc_id());scene.node_mut(id).unwrap().components.push(Component{id:cid,type_id:kind.into(),enabled:true,props});
}
#[test]
fn anchor_stretch_and_grid_with_distinct_pivots_and_aspects(){
    let mut scene=Scene::new("Canvas");let root=scene.root;let a=ui_node(&mut scene,root,"A",Vec2::new(100.,60.),Vec2::new(0.,1.));let b=ui_node(&mut scene,root,"B",Vec2::new(100.,60.),Vec2::new(1.,0.));
    let mut d=Layout{size:Vec2::new(400.,200.),margin:Vec2::new(10.,10.),gap:20.,anchor:Vec2::new(0.,1.),..Default::default()};
    let p=d.compute(&scene,&[a]).unwrap();assert_eq!(p.placements[0].position,Vec3::new(-190.,90.,0.));
    d.size=Vec2::new(200.,400.);let p=d.compute(&scene,&[a]).unwrap();assert_eq!(p.placements[0].position,Vec3::new(-90.,190.,0.));
    d.size=Vec2::new(400.,200.);d.mode=Mode::Grid;d.columns=2;d.stretch=[true,true];
    let p=d.compute(&scene,&[b,a]).unwrap();assert_eq!(p.placements.iter().map(|p|p.node).collect::<Vec<_>>(),vec![a,b]);assert_eq!(p.placements[0].size,Vec2::new(180.,180.));assert_eq!(p.placements[1].position,Vec3::new(190.,-90.,0.));
    d.margin.x=201.;assert!(d.compute(&scene,&[a,b]).is_err());
}
struct Fixture(PathBuf);
impl Fixture{
    fn new()->Self{let root=std::env::temp_dir().join(format!("gd11-ui-{}",std::process::id()));let _=fs::remove_dir_all(&root);fs::create_dir_all(root.join("assets")).unwrap();Self(root)}
    fn ctx(&self)->EditorContext{let paths=ProjectPaths{root:self.0.clone()};let types:AssetTypeTable=serde_json::from_value(serde_json::json!({"types":[{"id":"texture","label":"Texture","extensions":["png","jpg"]},{"id":"uitheme","label":"Theme","extensions":["uitheme"]},{"id":"uilocale","label":"Locale","extensions":["uilocale"]}]})).unwrap();EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types,max_entries:100}))}
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn checked_layout_resource_crop_theme_and_locale_undo(){
    let f=Fixture::new();let mut ctx=f.ctx();let root=ctx.scene.root;let a=ui_node(&mut ctx.scene,root,"Sprite",Vec2::new(64.,64.),Vec2::new(0.5,0.5));
    visual(&mut ctx.scene,a,"cc.Sprite",BTreeMap::from([("type".into(),Value::Enum(0)),("color".into(),Value::Color(Color::WHITE))]));
    let b=ui_node(&mut ctx.scene,root,"Text",Vec2::new(64.,64.),Vec2::new(0.5,0.5));visual(&mut ctx.scene,b,"cc.Label",BTreeMap::from([("string".into(),Value::String("Before".into()))]));
    let d=Layout{size:Vec2::new(200.,200.),anchor:Vec2::new(0.,1.),margin:Vec2::new(0.,0.),..Default::default()};
    ctx.selection.select_node(a);let original=ctx.scene.clone();let r=ui::preview(&ctx,&d).unwrap();assert_eq!(ctx.scene,original);
    ctx.selection.select_node(b);assert!(ui::apply(&mut ctx,&r,&d).is_err());ctx.selection.select_node(a);let r=ui::preview(&ctx,&d).unwrap();ui::apply(&mut ctx,&r,&d).unwrap();assert_eq!(ctx.history.len(),1);ctx.undo();assert_eq!(ctx.scene,original);
    let src=image::RgbaImage::from_fn(8,4,|x,_|if x<4{image::Rgba([230,40,80,255])}else{image::Rgba([20,220,140,255])});
    src.save(f.0.join("assets/source.png")).unwrap();ctx.refresh_assets();let url="db://assets/source.png";let uuid=ctx.assets_repo().identity_for_url(url).unwrap();let image=ui::load_image(&ctx,&uuid,url).unwrap();
    let range=Region::cell(8,4,2,1,1,0).unwrap();assert!(Region::cell(7,4,2,1,1,0).is_err());
    let crop=ui::export_crop(&mut ctx,&image,range,Vec2::new(0.,1.),"Crop").unwrap();assert!(ui::export_crop(&mut ctx,&image,range,Vec2::new(0.,1.),"Crop").is_err());
    let pixels=image::load_from_memory(&crop.source.bytes).unwrap().to_rgba8();assert_eq!(pixels.dimensions(),(4,4));assert!(pixels.pixels().all(|p|p.0==[20,220,140,255]));
    ui::assign_crop(&mut ctx,&crop,None).unwrap();assert_eq!(ctx.scene.node(a).unwrap().component("cc.UITransform").unwrap().get("anchorPoint"),Some(&Value::Vec2(Vec2::new(0.,1.))));ctx.undo();assert_eq!(ctx.scene,original);assert!(f.0.join("assets/Crop.png").exists());
    let theme=Theme{sprite:Color::rgba(5,10,20,255),..Default::default()};let theme_url=ui::save_theme(&mut ctx,"Dark",&theme).unwrap();let theme_uuid=ctx.assets_repo().identity_for_url(&theme_url).unwrap();let (source,t)=ui::load_document::<Theme>(&ctx,&theme_uuid,&theme_url,"uitheme").unwrap();
    ui::apply_theme(&mut ctx,&t,Some(&source)).unwrap();ctx.undo();assert_eq!(ctx.scene,original);
    ctx.selection.select_node(b);let locale=Locale{version:1,entries:BTreeMap::from([("vi".into(),BTreeMap::from([("start".into(),"Bắt đầu".into())]))])};ui::apply_locale(&mut ctx,&locale,None,"vi","start").unwrap();assert_eq!(ctx.scene.node(b).unwrap().component("cc.Label").unwrap().get("string"),Some(&Value::String("Bắt đầu".into())));ctx.undo();assert_eq!(ctx.scene,original);
    fs::write(f.0.join("assets/source.png"),b"changed").unwrap();assert!(ui::export_crop(&mut ctx,&image,range,Vec2::new(0.,1.),"Stale").is_err());
}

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

#[test]
fn runtime_ui_metadata_is_versionless_default_and_explicit_undo(){
    use cocos_editor_rs::domain::runtime_ui::Insets;
    let mut scene=Scene::new("Managed");let root=scene.root;let camera=scene.create_node(root,"Camera",None).unwrap();
    visual(&mut scene,camera,"cc.Camera",BTreeMap::from([("projection".into(),Value::Enum(0))]));
    let id=ui_node(&mut scene,root,"S",Vec2::new(80.,60.),Vec2::new(0.5,0.5));visual(&mut scene,id,"cc.Sprite",BTreeMap::from([("type".into(),Value::Enum(1))]));
    let mut metadata=cocos_editor_rs::domain::runtime_ui::RuntimeUi::default();metadata.slices.insert(id,Insets{left:4,right:4,bottom:2,top:2});metadata.validate(&scene).unwrap();
    metadata.groups.push(cocos_editor_rs::domain::runtime_ui::Group{layout:Layout::default(),targets:vec![id]});metadata.validate(&scene).unwrap();scene.runtime_ui=metadata.clone();
    let saved:Scene=serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();assert_eq!(saved.runtime_ui,metadata);
    metadata.groups[0].targets.push(id);assert!(metadata.validate(&scene).is_err());
    assert!(Insets{left:4,right:4,bottom:1,top:1}.validate(8,8).is_err());
}

#[test]
fn atlas_clip_metadata_round_trip_and_invalid_grid(){
    use cocos_editor_rs::domain::runtime_ui::{Atlas,ClipRect,RuntimeUi};
    let mut scene:Scene=serde_json::from_str(include_str!("../sample-project/assets/scenes/runtime-sprite.scene")).unwrap();
    let id=NodeId(4);let atlas=Atlas{columns:2,rows:1,first:0,count:2,fps:60,looped:true};
    atlas.validate(32,16).unwrap();assert!(atlas.validate(31,16).is_err());
    assert!(Atlas{first:1,..atlas}.validate(32,16).is_err());
    assert!(Atlas{columns:0,..atlas}.validate(32,16).is_err());
    let clip=ClipRect{x:0.,y:0.,w:0.5,h:1.};clip.validate().unwrap();
    assert!(ClipRect{x:0.75,..clip}.validate().is_err());
    let mut ui=RuntimeUi::default();ui.flipbooks.insert(id,atlas);ui.clips.insert(id,clip);ui.validate(&scene).unwrap();
    scene.runtime_ui=ui.clone();let saved:Scene=serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();assert_eq!(saved.runtime_ui,ui);
    ui.flipbooks.insert(NodeId(999),atlas);assert!(ui.validate(&scene).is_err());
}

#[test]
fn control_metadata_validates_exact_owner_and_round_trips(){
    use cocos_editor_rs::domain::runtime_ui::{Control,ControlKind,RuntimeUi};
    let mut scene:Scene=serde_json::from_str(include_str!("../sample-project/assets/scenes/runtime-sprite.scene")).unwrap();
    let id=NodeId(4);let c=Control{kind:ControlKind::Slider,value:30,step:5,..Default::default()};
    c.validate().unwrap();assert!(Control{step:0,..c}.validate().is_err());
    let mut data=RuntimeUi::default();data.controls.insert(id,c);data.validate(&scene).unwrap();
    scene.runtime_ui=data.clone();let saved:Scene=serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();assert_eq!(saved.runtime_ui,data);
    scene.node_mut(id).unwrap().rotation.z=15.;assert!(data.validate(&scene).is_err());
    scene.node_mut(id).unwrap().rotation.z=0.;data.controls.insert(NodeId(999),c);assert!(data.validate(&scene).is_err());
}

#[test]
fn nested_panel_scroll_and_baked_content_layout_validate(){
    use cocos_editor_rs::domain::runtime_ui::{Panel,RuntimeUi};
    let mut scene:Scene=serde_json::from_str(include_str!("../sample-project/assets/scenes/runtime-sprite.scene")).unwrap();
    let root=scene.root;let panel=scene.create_node(root,"Scroll",None).unwrap();let leaf=NodeId(4);scene.reparent(leaf,panel,0).unwrap();
    let mut data=RuntimeUi::default();let p=Panel{width:200.,height:100.,content_height:300.,offset:0.,step:50.};data.panels.insert(panel,p);data.validate(&scene).unwrap();
    assert!(data.panel_parent(&scene,leaf));assert!(Panel{content_height:50.,..p}.validate().is_err());assert!(Panel{offset:201.,..p}.validate().is_err());
    scene.runtime_ui=data.clone();let d=Layout{size:Vec2::new(200.,300.),anchor:Vec2::new(0.5,1.),margin:Vec2::new(0.,0.),..Default::default()};
    let plan=d.compute(&scene,&[leaf]).unwrap();assert_eq!(plan.parent,panel);
    let height=plan.placements[0].size.y;assert!((plan.placements[0].position.y+height/2.-50.).abs()<0.001);
    let saved:Scene=serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();assert_eq!(saved.runtime_ui,data);
    scene.node_mut(panel).unwrap().scale.x=2.;assert!(data.validate(&scene).is_err());
}

#[test]
fn managed_text_locale_input_validation_round_trip(){
    use cocos_editor_rs::domain::runtime_ui::{RuntimeUi,TextSpec,TextKind,Control,ControlKind};
    let mut scene:Scene=serde_json::from_str(include_str!("../sample-project/assets/scenes/runtime-sprite.scene")).unwrap();
    let id=NodeId(4);let mut data=RuntimeUi::default();let label=TextSpec{value:"Hello".into(),translations:BTreeMap::from([("vi".into(),"Xin chào".into())]),..Default::default()};
    label.validate().unwrap();data.texts.insert(id,label);data.language=Some("vi".into());data.validate(&scene).unwrap();
    scene.runtime_ui=data.clone();let saved:Scene=serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();assert_eq!(saved.runtime_ui,data);
    let input=TextSpec{kind:TextKind::Input,value:"Việt".into(),..Default::default()};input.validate().unwrap();data.texts.insert(id,input);assert!(data.validate(&scene).is_err());
    data.controls.insert(id,Control{kind:ControlKind::TextInput,..Default::default()});data.validate(&scene).unwrap();
    assert!(TextSpec{kind:TextKind::Input,value:"a\nb".into(),..Default::default()}.validate().is_err());
}

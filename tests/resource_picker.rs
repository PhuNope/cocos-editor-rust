use cocos_editor_rs::{application::{EditorContext,profile::EditorProfile,resource_picker::{ResourceRequest,ResourceSlot,ResourceAction,candidates},ports::AssetRepository},
 domain::{Component,ComponentId,ComponentSchema,Value,asset::AssetTypeTable},
 infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
use std::{fs,path::PathBuf};
struct F(PathBuf);
impl F{
 fn new(tag:&str)->Self{let p=std::env::temp_dir().join(format!("gd5b-{}-{tag}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(p.join("assets/Art")).unwrap();fs::create_dir_all(p.join("assets/editor")).unwrap();Self(p)}
 fn types()->AssetTypeTable{serde_json::from_value(serde_json::json!({"types":[{"id":"texture","label":"Texture","extensions":["png"]},{"id":"scriptable","label":"Data","extensions":["asset"]},{"id":"material","label":"Material","extensions":["mtl"]},{"id":"renderer","label":"Renderer","extensions":["renderer"]},{"id":"effect","label":"Effect","extensions":["effect"]}]})).unwrap()}
 fn ctx(&self)->EditorContext{let paths=ProjectPaths{root:self.0.clone()};let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:Self::types(),max_entries:100}));ctx.asset_types=Self::types();ctx.refresh_assets();ctx}
 fn png(&self,path:&str){image::RgbaImage::from_pixel(4,4,image::Rgba([3,4,5,255])).save(self.0.join("assets").join(path)).unwrap();}
}
impl Drop for F{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn component(ctx:&mut EditorContext,wanted:&str,initial:Value)->(cocos_editor_rs::domain::NodeId,ComponentId){
 let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"game.Ref","properties":[{"name":"resource","kind":"asset","asset_type":wanted}]})).unwrap();ctx.schemas.register(schema);
 let n=ctx.scene.create_node(ctx.scene.root,"Node",None).unwrap();let c=ComponentId(ctx.scene.alloc_id());
 ctx.scene.node_mut(n).unwrap().components.push(Component{id:c,type_id:"game.Ref".into(),enabled:true,props:std::collections::BTreeMap::from([("resource".into(),initial)])});
 ctx.selection.select_node(n);(n,c)
}
#[test]
fn typed_missing_repair_unique_copy_survives_move_and_undo(){
 let f=F::new("repair");f.png("Art/A.png");f.png("editor/H.png");fs::write(f.0.join("assets/Art/A.png.meta"),b"opaque native meta").unwrap();
 let mut ctx=f.ctx();ctx.migrate_asset_identities().unwrap();let old="aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa".to_string();
 let(n,c)=component(&mut ctx,"texture",Value::Asset(Some(old.clone())));
 let req=ResourceRequest::Component{nodes:vec![n],type_id:"game.Ref".into(),nth:0,property:"resource".into()};
 let slot=ResourceSlot::capture(&ctx,req.clone()).unwrap();
 let choices=candidates(&ctx.assets,Some("texture"),"Art");assert_eq!(choices.len(),1);
 let a=choices[0].clone();let moved=ctx.move_asset(&a.url,"db://assets").unwrap();
 assert!(slot.apply(&mut ctx,ResourceAction::Assign{uuid:a.uuid.clone(),url:a.url}).is_err());
 ctx.selection.select_node(n);
 let slot=ResourceSlot::capture(&ctx,req.clone()).unwrap();
 slot.apply(&mut ctx,ResourceAction::Assign{uuid:a.uuid.clone(),url:moved.clone()}).unwrap();
 let value=|ctx:&EditorContext|ctx.scene.node(n).unwrap().component_by_id(c).unwrap().props["resource"].clone();
 assert_eq!(value(&ctx),Value::Asset(Some(a.uuid.clone())));
 let slot=ResourceSlot::capture(&ctx,req).unwrap();
 let result=slot.apply(&mut ctx,ResourceAction::MakeUnique{folder:"db://assets/Art".into(),stem:"Local".into()}).unwrap();
 let new=result.created.unwrap();assert_ne!(ctx.asset(&new).unwrap().uuid,a.uuid);
 assert_eq!(fs::read(f.0.join("assets/Art/Local.png")).unwrap(),fs::read(f.0.join("assets/A.png")).unwrap());
 assert!(!f.0.join("assets/Art/Local.png.meta").exists());
 ctx.undo();assert_eq!(value(&ctx),Value::Asset(Some(a.uuid)));ctx.undo();assert_eq!(value(&ctx),Value::Asset(Some(old)));
 assert!(f.0.join("assets/Art/Local.png").exists());
}
#[test]
fn inline_create_typed_scriptable_preserves_selection_and_rejects_overwrite(){
 let f=F::new("create");let mut ctx=f.ctx();ctx.migrate_asset_identities().unwrap();
 let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"game.Data","scriptable":true,"properties":[{"name":"amount","kind":"int","default":7}]})).unwrap();ctx.schemas.register(schema);
 let(n,c)=component(&mut ctx,"so:game.Data",Value::Asset(None));let request=ResourceRequest::Component{nodes:vec![n],type_id:"game.Ref".into(),nth:0,property:"resource".into()};
 let slot=ResourceSlot::capture(&ctx,request.clone()).unwrap();
 let result=slot.apply(&mut ctx,ResourceAction::CreateScriptable{folder:"db://assets/Art".into(),stem:"Data".into(),class:"game.Data".into()}).unwrap();
 assert_eq!(result.created.as_deref(),Some("db://assets/Art/Data.asset"));
 assert_eq!(ctx.load_scriptable("db://assets/Art/Data.asset").unwrap().props["amount"],Value::Int(7));
 assert_eq!(ctx.selection.nodes(),&[n]);let original=fs::read(f.0.join("assets/Art/Data.asset")).unwrap();
 let slot=ResourceSlot::capture(&ctx,request).unwrap();assert!(slot.apply(&mut ctx,ResourceAction::CreateScriptable{folder:"db://assets/Art".into(),stem:"Data".into(),class:"game.Data".into()}).is_err());
 assert_eq!(fs::read(f.0.join("assets/Art/Data.asset")).unwrap(),original);
 ctx.undo();assert_eq!(ctx.scene.node(n).unwrap().component_by_id(c).unwrap().props["resource"],Value::Asset(None));
}
#[test]
fn material_creation_and_scriptable_reference_write_use_exact_current_source(){
 let f=F::new("material-data");let native="12345678-1234-1234-1234-123456789abc";
 fs::write(f.0.join("assets/Art/Color.effect"),b"effect").unwrap();
 fs::write(f.0.join("assets/Art/Color.effect.meta"),serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":native})).unwrap()).unwrap();
 let raw=serde_json::json!({"__type__":"game.Data","props":{"resource":{"t":"asset","v":null},"unknown":{"t":"string","v":"keep"}}});
 fs::write(f.0.join("assets/Art/Data.asset"),serde_json::to_vec(&raw).unwrap()).unwrap();
 let mut ctx=f.ctx();let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"game.Data","scriptable":true,"properties":[{"name":"resource","kind":"asset","asset_type":"material"}]})).unwrap();ctx.schemas.register(schema);
 let url="db://assets/Art/Data.asset";ctx.selection.set(cocos_editor_rs::application::Selection::Asset(url.into()));
 let request=ResourceRequest::Scriptable{url:url.into(),property:"resource".into()};let slot=ResourceSlot::capture(&ctx,request.clone()).unwrap();
 let effect=ctx.asset("db://assets/Art/Color.effect").unwrap().clone();
 let result=slot.apply(&mut ctx,ResourceAction::CreateMaterial{folder:"db://assets/Art".into(),stem:"Color".into(),effect_uuid:effect.uuid,effect_url:effect.url}).unwrap();
 let material=ctx.asset(result.created.as_deref().unwrap()).unwrap().clone();
 let data=ctx.load_scriptable(url).unwrap();assert_eq!(data.props["resource"],Value::Asset(Some(material.uuid)));assert_eq!(data.props["unknown"],Value::String("keep".into()));
 ctx.undo();assert_eq!(ctx.load_scriptable(url).unwrap().props["resource"],Value::Asset(None));
 let stale=ResourceSlot::capture(&ctx,request).unwrap();let mut changed=raw;changed["props"]["unknown"]["v"]=serde_json::json!("external");
 let bytes=serde_json::to_vec(&changed).unwrap();fs::write(f.0.join("assets/Art/Data.asset"),&bytes).unwrap();
 assert!(stale.apply(&mut ctx,ResourceAction::Clear).is_err());assert_eq!(fs::read(f.0.join("assets/Art/Data.asset")).unwrap(),bytes);
}

#[test]
fn renderer_resource_from_inline_stack_assign_clear_and_undo_keep_inline(){
 let f=F::new("renderer");let mut ctx=f.ctx();ctx.scene=serde_json::from_str(include_str!("../sample-project/assets/scenes/runtime-render-features.scene")).unwrap();
 let owner=cocos_editor_rs::domain::NodeId(2);let camera=ctx.scene.node(owner).unwrap().component("cc.Camera").unwrap().id;
 let before=ctx.scene.node(owner).unwrap().components.clone();ctx.selection.select_node(owner);
 let req=ResourceRequest::CameraRenderer{owner,camera};let slot=ResourceSlot::capture(&ctx,req.clone()).unwrap();
 let r=slot.apply(&mut ctx,ResourceAction::CreateRenderer{folder:"db://assets/Art".into(),stem:"LocalRenderer".into()}).unwrap();
 assert!(r.created.is_some());assert!(ctx.scene.node(owner).unwrap().component_by_id(camera).unwrap().props.contains_key("rendererAsset"));
 let clear=ResourceSlot::capture(&ctx,req).unwrap();clear.apply(&mut ctx,ResourceAction::Clear).unwrap();
 assert_eq!(ctx.scene.node(owner).unwrap().components,before);
 ctx.undo();assert!(ctx.scene.node(owner).unwrap().component_by_id(camera).unwrap().props.contains_key("rendererAsset"));
 ctx.undo();assert_eq!(ctx.scene.node(owner).unwrap().components,before);
}

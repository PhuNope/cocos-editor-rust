use cocos_editor_rs::{application::{inspector_properties::{PropertyQuery,component_snapshot,apply_component,EditMode},EditorContext,profile::EditorProfile},
 domain::{Component,ComponentId,Value,Vec3,ComponentSchema},infrastructure::fs_repos::{FsAssetRepository,FsSceneRepository,ProjectPaths}};
use std::{fs,path::PathBuf};
struct F(PathBuf);
impl F{
 fn new()->Self{let p=std::env::temp_dir().join(format!("gd5a-props-{}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(p.join("assets")).unwrap();Self(p)}
 fn ctx(&self)->EditorContext{let paths=ProjectPaths{root:self.0.clone()};EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:Default::default(),max_entries:100}))}
}
impl Drop for F{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn mixed_component_snapshot_apply_changed_axes_and_reset_are_atomic_undoable(){
 let f=F::new();let mut ctx=f.ctx();
 let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"game.Test","display_name":"Test Component","properties":[
 {"name":"offset","kind":"vec3","group":"Geometry","default":[0,0,0]},
 {"name":"mode","kind":"bool","default":true},
 {"name":"hiddenValue","kind":"float","visible_if":{"property":"mode","equals":true},"default":1},
 {"name":"readOnly","kind":"float","readonly":true}]})).unwrap();
 ctx.schemas.register(schema.clone());let mut ids=vec![];
 for (i,v) in [Vec3::new(1.,2.,3.),Vec3::new(9.,8.,7.)].into_iter().enumerate(){
   let root=ctx.scene.root;let node=ctx.scene.create_node(root,&format!("Node {i}"),None).unwrap();let cid=ComponentId(ctx.scene.alloc_id());
   let mut props=schema.default_props();props.insert("offset".into(),Value::Vec3(v));props.insert("mode".into(),Value::Bool(i==0));
   ctx.scene.node_mut(node).unwrap().components.push(Component{id:cid,type_id:schema.id.clone(),enabled:true,props});ids.push(node);
 }
 let prop=schema.property("offset").unwrap();
 assert!(PropertyQuery::new("geometry offset").matches("Test Component",prop));
 let snap=component_snapshot(&ctx,&ids,&schema,0,prop).unwrap();assert!(snap.mixed);
 apply_component(&mut ctx,&snap,prop,Value::Vec3(Vec3::new(4.,2.,3.)),EditMode::ChangedAxes,None).unwrap();
 let get=|c:&EditorContext,i:usize|c.scene.node(ids[i]).unwrap().component("game.Test").unwrap().props["offset"].clone();
 assert_eq!(get(&ctx,0),Value::Vec3(Vec3::new(4.,2.,3.)));assert_eq!(get(&ctx,1),Value::Vec3(Vec3::new(4.,8.,7.)));assert_eq!(ctx.history.len(),1);
 assert!(apply_component(&mut ctx,&snap,prop,Value::Vec3(Vec3::ONE),EditMode::Replace,None).is_err());
 let snap=component_snapshot(&ctx,&ids,&schema,0,prop).unwrap();
 apply_component(&mut ctx,&snap,prop,prop.default_value(),EditMode::Replace,None).unwrap();assert_eq!(get(&ctx,0),Value::Vec3(Vec3::ZERO));assert_eq!(get(&ctx,1),Value::Vec3(Vec3::ZERO));
 ctx.undo();assert_eq!(get(&ctx,1),Value::Vec3(Vec3::new(4.,8.,7.)));ctx.undo();assert_eq!(get(&ctx,1),Value::Vec3(Vec3::new(9.,8.,7.)));
 assert!(component_snapshot(&ctx,&ids,&schema,0,schema.property("hiddenValue").unwrap()).is_err());
 assert!(component_snapshot(&ctx,&ids,&schema,0,schema.property("readOnly").unwrap()).is_err());
 assert!(ctx.set_editor_node_locked(ids[1],true));assert!(component_snapshot(&ctx,&ids,&schema,0,prop).is_err());ctx.set_editor_node_locked(ids[1],false);
 // Exact explicit Null and missing are distinct authored states.
 let cid=ctx.scene.node(ids[0]).unwrap().component("game.Test").unwrap().id;
 ctx.scene.node_mut(ids[0]).unwrap().component_by_id_mut(cid).unwrap().props.insert("offset".into(),Value::Null);
 let reset=component_snapshot(&ctx,&ids,&schema,0,prop).unwrap();
 apply_component(&mut ctx,&reset,prop,prop.default_value(),EditMode::Replace,None).unwrap();
 ctx.undo();assert_eq!(get(&ctx,0),Value::Null);
 let root=ctx.scene.root;let missing=ctx.scene.create_node(root,"Missing",None).unwrap();ids.push(missing);
 assert!(component_snapshot(&ctx,&ids,&schema,0,prop).is_err());
}

#[test]
fn slow_inspector_drag_merges_until_explicit_release_and_restores_absence(){
 let mut scene=cocos_editor_rs::domain::Scene::new("Drag");let n=scene.root;let id=ComponentId(scene.alloc_id());
 scene.node_mut(n).unwrap().components.push(Component{id,type_id:"game.C".into(),enabled:true,props:Default::default()});
 let mut history=cocos_editor_rs::application::history::History::new(10,0);
 use cocos_editor_rs::application::commands::SetOptionalProperty;
 history.execute_continuous(&mut scene,Box::new(SetOptionalProperty::new(n,id,"offset",Some(Value::Float(1.)))),Some(7)).unwrap();
 std::thread::sleep(std::time::Duration::from_millis(5));
 history.execute_continuous(&mut scene,Box::new(SetOptionalProperty::new(n,id,"offset",Some(Value::Float(2.)))),Some(7)).unwrap();
 assert_eq!(history.len(),1);
 history.end_gesture();
 history.execute_continuous(&mut scene,Box::new(SetOptionalProperty::new(n,id,"offset",Some(Value::Float(3.)))),Some(7)).unwrap();
 assert_eq!(history.len(),2);history.undo(&mut scene);history.undo(&mut scene);
 assert!(!scene.node(n).unwrap().component_by_id(id).unwrap().props.contains_key("offset"));
}

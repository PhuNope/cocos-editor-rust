use cocos_editor_rs::{application::{EditorContext,Selection,profile::EditorProfile,schema_migration::{MigrationRequest,MigrationPreview}},domain::{Component,ComponentId,ComponentSchema,Value,asset::AssetTypeTable},infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
use std::{fs,path::PathBuf,collections::BTreeMap};
struct F(PathBuf);
impl F {
    fn new(tag:&str)->Self{let p=std::env::temp_dir().join(format!("gd5d-{}-{tag}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(p.join("assets")).unwrap();Self(p)}
    fn ctx(&self)->EditorContext{let paths=ProjectPaths{root:self.0.clone()};let types:AssetTypeTable=serde_json::from_value(serde_json::json!({"types":[{"id":"scriptable","label":"Data","extensions":["asset"]}]})).unwrap();
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:types.clone(),max_entries:100}));ctx.asset_types=types;ctx.refresh_assets();ctx}
}
impl Drop for F{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn schema(v:serde_json::Value)->ComponentSchema{serde_json::from_value(v).unwrap()}
fn spec()->ComponentSchema{schema(serde_json::json!({"id":"test.Owner","properties":[{"name":"speed","kind":"float","min":0},{"name":"size","kind":"int"},{"name":"mode","kind":"enum","enum_list":[{"name":"B","value":2}]},{"name":"added","kind":"string","default":"new"},{"name":"explicit","kind":"int","default":3},{"name":"locked","kind":"float","readonly":true},{"name":"lossy","kind":"float"},{"name":"fraction","kind":"int"},{"name":"overflow","kind":"int"},{"name":"record","kind":"object","object_type":"test.Record"}]}))}
fn values()->BTreeMap<String,Value>{BTreeMap::from([("speed".into(),Value::Int(7)),("size".into(),Value::Float(8.0)),("mode".into(),Value::Int(2)),("explicit".into(),Value::Null),("locked".into(),Value::Int(2)),("lossy".into(),Value::Int(9_007_199_254_740_993)),("fraction".into(),Value::Float(2.5)),("overflow".into(),Value::Float(9_223_372_036_854_775_808.0)),("obsolete".into(),Value::String("keep".into())),("record".into(),Value::Object{type_id:"test.Record".into(),fields:BTreeMap::from([("amount".into(),Value::Int(3)),("legacy".into(),Value::String("keep nested".into()))])})])}
#[test]
fn preview_is_inert_and_selected_repairs_are_lossless_batched_and_undoable(){
    let f=F::new("scene");let mut ctx=f.ctx();ctx.schemas.register(spec());ctx.schemas.register(schema(serde_json::json!({"id":"test.Record","serializable":true,"properties":[{"name":"amount","kind":"float"}]})));
    let mut targets=vec![];for i in 0..2{let n=ctx.scene.create_node(ctx.scene.root,&format!("N{i}"),None).unwrap();let id=ComponentId(ctx.scene.alloc_id());ctx.scene.node_mut(n).unwrap().components.push(Component{id,type_id:"test.Owner".into(),enabled:true,props:values()});targets.push((n,id));}
    let nodes=targets.iter().map(|t|t.0).collect::<Vec<_>>();ctx.selection.set(Selection::Nodes(nodes.clone()));
    let req=MigrationRequest::Component{nodes,type_id:"test.Owner".into(),nth:0};
    let preview=MigrationPreview::capture(&ctx,req.clone()).unwrap();
    let selected=preview.rows().iter().enumerate().filter_map(|(i,r)|r.replacement().is_some().then_some(i)).collect::<Vec<_>>();
    assert_eq!(selected.len(),10);assert!(preview.rows().iter().any(|r|r.property()=="obsolete"&&r.replacement().is_none()));
    assert!(ctx.history.is_empty());
    let get=|ctx:&EditorContext,n,id|ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props.clone();
    for &(n,id) in &targets{assert_eq!(get(&ctx,n,id),values());}
    assert_eq!(preview.apply(&mut ctx,&selected).unwrap(),10);assert_eq!(ctx.history.len(),1);
    for &(n,id) in &targets{let p=get(&ctx,n,id);assert_eq!(p["speed"],Value::Float(7.));assert_eq!(p["size"],Value::Int(8));assert_eq!(p["mode"],Value::Enum(2));assert_eq!(p["added"],Value::String("new".into()));for k in ["explicit","locked","lossy","fraction","overflow","obsolete"]{assert_eq!(p[k],values()[k]);}assert!(matches!(&p["record"],Value::Object{fields,..} if fields["amount"]==Value::Float(3.)&&fields["legacy"]==Value::String("keep nested".into())));}
    assert!(preview.apply(&mut ctx,&selected).is_err());ctx.undo();for &(n,id) in &targets{assert_eq!(get(&ctx,n,id),values());}ctx.redo();assert_eq!(get(&ctx,targets[0].0,targets[0].1)["speed"],Value::Float(7.));
}
#[test]
fn stale_schema_selection_and_protection_reject_without_edit(){
    let f=F::new("stale");let mut ctx=f.ctx();ctx.schemas.register(spec());let n=ctx.scene.create_node(ctx.scene.root,"N",None).unwrap();let id=ComponentId(ctx.scene.alloc_id());ctx.scene.node_mut(n).unwrap().components.push(Component{id,type_id:"test.Owner".into(),enabled:true,props:values()});ctx.selection.select_node(n);
    let req=MigrationRequest::Component{nodes:vec![n],type_id:"test.Owner".into(),nth:0};
    let p=MigrationPreview::capture(&ctx,req.clone()).unwrap();let idx=p.rows().iter().position(|r|r.property()=="speed").unwrap();
    assert!(p.apply(&mut ctx,&[idx,idx]).is_err());ctx.selection.clear();assert!(p.apply(&mut ctx,&[idx]).is_err());ctx.selection.select_node(n);
    let mut s=spec();s.properties.iter_mut().find(|p|p.name=="speed").unwrap().max=Some(2.);ctx.schemas.register(s);assert!(p.apply(&mut ctx,&[idx]).is_err());
    ctx.schemas.register(spec());let p=MigrationPreview::capture(&ctx,req).unwrap();ctx.lock_editor_selection();assert!(p.apply(&mut ctx,&[idx]).is_err());assert!(ctx.history.is_empty());assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props,values());
}
#[test]
fn scriptable_checked_edit_preserves_raw_envelope_and_conflict_undo(){
    let f=F::new("asset");let file=f.0.join("assets/Data.asset");
    let raw=serde_json::json!({"__type__":"test.Data","props":{"count":{"t":"int","v":9,"customMetadata":"keep tag"},"old":{"t":"string","v":"opaque"}},"extension":{"keep":[1,2,3]}}).to_string();fs::write(&file,&raw).unwrap();let mut ctx=f.ctx();
    ctx.schemas.register(schema(serde_json::json!({"id":"test.Data","scriptable":true,"properties":[{"name":"count","kind":"float"}]})));
    let url="db://assets/Data.asset";ctx.selection.set(Selection::Asset(url.into()));let req=MigrationRequest::Scriptable{url:url.into()};
    let p=MigrationPreview::capture(&ctx,req.clone()).unwrap();let idx=p.rows().iter().position(|r|r.property()=="count").unwrap();
    fs::write(&file,format!("{raw}\n")).unwrap();assert!(p.apply(&mut ctx,&[idx]).is_err());fs::write(&file,&raw).unwrap();
    let p=MigrationPreview::capture(&ctx,req).unwrap();assert_eq!(p.apply(&mut ctx,&[idx]).unwrap(),1);let after:serde_json::Value=serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();assert_eq!(after["extension"]["keep"],serde_json::json!([1,2,3]));assert_eq!(after["props"]["old"]["v"],"opaque");assert_eq!(after["props"]["count"]["t"],"float");assert_eq!(after["props"]["count"]["customMetadata"],"keep tag");ctx.undo();assert_eq!(fs::read_to_string(&file).unwrap(),raw);ctx.redo();assert_eq!(ctx.load_scriptable(url).unwrap().props["count"],Value::Float(9.));
}

use cocos_editor_rs::{application::{EditorContext,profile::EditorProfile,complex_properties::{ComplexRequest,ComplexDraft,validate_edit,curve_keys,gradient_keys,sample_curve,sample_gradient,element_default}},
 domain::{Component,ComponentId,ComponentSchema,Value,Vec2,Color},infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
use std::{fs,path::PathBuf,collections::BTreeMap};
struct F(PathBuf);
impl F{
 fn new(tag:&str)->Self{let p=std::env::temp_dir().join(format!("gd5c-{}-{tag}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(p.join("assets")).unwrap();Self(p)}
 fn ctx(&self)->EditorContext{let paths=ProjectPaths{root:self.0.clone()};EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:Default::default(),max_entries:100}))}
}
impl Drop for F{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn schema(value:serde_json::Value)->ComponentSchema{serde_json::from_value(value).unwrap()}
fn typed(name:&str,amount:i64,unknown:&str)->Value{Value::Object{type_id:name.into(),fields:BTreeMap::from([("amount".into(),Value::Int(amount)),("opaque".into(),Value::String(unknown.into())),("locked".into(),Value::Int(8))])}}
#[test]
fn detached_complex_draft_apply_cancel_stale_and_undo_preserve_unknown(){
 let f=F::new("draft");let mut ctx=f.ctx();
 let entry=schema(serde_json::json!({"id":"game.Entry","serializable":true,"properties":[{"name":"amount","kind":"int","min":0,"default":3},{"name":"locked","kind":"int","readonly":true,"default":8}]}));ctx.schemas.register(entry);
 let owner=schema(serde_json::json!({"id":"game.Owner","properties":[{"name":"items","kind":"array","element_kind":"object","object_type":"game.Entry"}]}));ctx.schemas.register(owner.clone());
 let n=ctx.scene.create_node(ctx.scene.root,"Owner",None).unwrap();let cid=ComponentId(ctx.scene.alloc_id());
 let original=Value::Array(vec![typed("game.Entry",3,"keep")]);
 ctx.scene.node_mut(n).unwrap().components.push(Component{id:cid,type_id:owner.id.clone(),enabled:true,props:BTreeMap::from([("items".into(),original.clone())])});ctx.selection.select_node(n);
 let request=ComplexRequest::Component{nodes:vec![n],type_id:owner.id.clone(),nth:0,property:"items".into()};
 let mut draft=ComplexDraft::capture(&ctx,request.clone()).unwrap();
 let Value::Array(items)=&mut draft.value else{panic!()};let Value::Object{fields,..}=&mut items[0]else{panic!()};fields.insert("amount".into(),Value::Int(7));
 let get=|ctx:&EditorContext|ctx.scene.node(n).unwrap().component_by_id(cid).unwrap().props["items"].clone();
 assert_eq!(get(&ctx),original);drop(draft);assert!(ctx.history.is_empty());
 let mut draft=ComplexDraft::capture(&ctx,request.clone()).unwrap();draft.value=Value::Array(vec![typed("game.Entry",7,"keep")]);assert!(draft.apply(&mut ctx).unwrap());
 assert_eq!(get(&ctx),Value::Array(vec![typed("game.Entry",7,"keep")]));assert_eq!(ctx.history.len(),1);
 assert!(draft.apply(&mut ctx).is_err());ctx.undo();assert_eq!(get(&ctx),original);
 let prop=owner.property("items").unwrap();assert!(validate_edit(&ctx,prop,&original,&Value::Array(vec![typed("game.Entry",2,"bad")])).is_err());
 assert!(validate_edit(&ctx,prop,&original,&Value::Array(vec![typed("game.Entry",-1,"keep")])).is_err());
 let d=element_default(&ctx.schemas,prop).unwrap();assert!(matches!(d,Value::Object{fields,..} if fields["amount"]==Value::Int(3)));
}
#[test]
fn curve_and_gradient_use_existing_values_and_exact_linear_preview(){
 let c=Value::Array(vec![Value::Vec2(Vec2::new(0.,0.)),Value::Vec2(Vec2::new(1.,2.))]);let keys=curve_keys(&c).unwrap();
 assert_eq!(sample_curve(&keys,0.25),0.5);assert!(curve_keys(&Value::Array(vec![Value::Vec2(Vec2::new(0.8,0.)),Value::Vec2(Vec2::new(0.2,1.))])).is_err());
 let stop=|t:f64,color:Color|Value::Object{type_id:"game.Stop".into(),fields:BTreeMap::from([("position".into(),Value::Float(t)),("color".into(),Value::Color(color))])};
 let g=Value::Array(vec![stop(0.,Color::rgba(0,0,0,0)),stop(1.,Color::rgba(200,100,50,255))]);
 let keys=gradient_keys(&g,"game.Stop").unwrap();assert_eq!(sample_gradient(&keys,0.5),Color::rgba(100,50,25,128));
}
#[test]
fn mixed_complex_replacement_requires_consent_and_never_overwrites_opaque_record(){
 let f=F::new("mixed");let mut ctx=f.ctx();
 ctx.schemas.register(schema(serde_json::json!({"id":"game.Entry","serializable":true,"properties":[{"name":"amount","kind":"int","default":3},{"name":"locked","kind":"int","readonly":true,"default":8}]})));
 ctx.schemas.register(schema(serde_json::json!({"id":"game.Owner","properties":[{"name":"items","kind":"array","element_kind":"object","object_type":"game.Entry"}]})));
 let mut nodes=vec![];
 for (amount,opaque) in [(3,"first"),(4,"second")]{
  let n=ctx.scene.create_node(ctx.scene.root,"Owner",None).unwrap();let id=ComponentId(ctx.scene.alloc_id());
  ctx.scene.node_mut(n).unwrap().components.push(Component{id,type_id:"game.Owner".into(),enabled:true,props:BTreeMap::from([("items".into(),Value::Array(vec![typed("game.Entry",amount,opaque)]))])});nodes.push(n);
 }
 let r=ComplexRequest::Component{nodes,type_id:"game.Owner".into(),nth:0,property:"items".into()};
 let mut d=ComplexDraft::capture(&ctx,r).unwrap();assert!(d.mixed);
 d.value=Value::Array(vec![typed("game.Entry",7,"first")]);
 assert!(d.apply(&mut ctx).is_err());d.replace_all=true;assert!(d.apply(&mut ctx).is_err());assert!(ctx.history.is_empty());
}

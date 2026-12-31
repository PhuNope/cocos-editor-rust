use std::{collections::BTreeMap,error::Error,fs,path::{Path,PathBuf}};
use cocos_editor_rs::domain::{Scene,NodeId,ComponentId,Component,Value,
    prefab::{PrefabAsset,PrefabFile,PrefabVariant,diff_prefabs_checked},scriptable::ScriptableAsset,
    semantic::{SemanticDocument,SemanticIndex,SemanticSchema,managed_authoring::{GraphDraft,SLOT},managed_document::{ManagedDocument,WireValue as W,WireObject,RecordEntry,MapEntry},managed_prefab},
    signals::serializable_event as ev};
use cocos_editor_rs::infrastructure::scene_export::{export_scene_with_policy,LinkPolicy,managed::export_scriptable,prefab::{PrefabCatalog,export_prefab},registry::ProjectRegistry};
use serde_json::{json,Value as J};
const SO:&str="3e6a0f01-1234-4abc-8abc-000000000001";
const SCENE:&str="3e6a0f01-1234-4abc-8abc-000000000002";
const PREFAB:&str="3e6a0f01-1234-4abc-8abc-000000000003";
const VARIANT:&str="3e6a0f01-1234-4abc-8abc-000000000004";
const BASE_URL:&str="db://assets/EV3.prefab";
const VARIANT_URL:&str="db://assets/EV3Variant.prefab";
fn put(out:&Path,id:&str,table:&[J])->Result<(),Box<dyn Error>>{
 // Same import directory as S6; disjoint UUIDs.
 let dir=out.join("s6-import").join(&id[..2]);fs::create_dir_all(&dir)?;
 fs::write(dir.join(format!("{id}.json")),serde_json::to_vec_pretty(table)?)?;Ok(())
}
fn comp(scene:&mut Scene,node:NodeId,class:&str,props:BTreeMap<String,Value>)->ComponentId{
 let id=ComponentId(scene.alloc_id());scene.node_mut(node).unwrap().components.push(Component{id,type_id:class.into(),enabled:true,props});id
}
fn declaration(index:&SemanticIndex,class:&str,field:&str)->ev::Declaration{
 fn event(rule:&SemanticSchema)->&ev::Declaration{match rule{SemanticSchema::Event{declaration,..}=>declaration,SemanticSchema::Record{value,..}|SemanticSchema::Map{value,..}=>event(value),_=>panic!("not event")}}
 event(&index.class(class).unwrap().fields.iter().find(|f|f.name==field).unwrap().schema).clone()
}
fn row(index:&SemanticIndex,declaration:&ev::Declaration,id:&str,class:&str,name:&str,target:ev::Target,constant:Option<f64>,converted:bool)->ev::Binding{
 let method=index.event_catalog().unwrap().wire().methods.iter().find(|m|m.method.declaring_type_id==class&&m.name==name).unwrap().method.clone();
 let parameter_id=method.parameters[0].id.clone();
 let argument=if let Some(n)=constant{ev::Argument::Constant{parameter_id,value:ev::Scalar::Number(n)}}else if converted{ev::Argument::Converted{parameter_id,event_parameter_id:declaration.parameters[0].id.clone(),converter_id:"EV3.Format".into()}}else{ev::Argument::Event{parameter_id,event_parameter_id:declaration.parameters[0].id.clone()}};
 ev::Binding{listener_id:id.into(),enabled:true,target,method,arguments:vec![argument]}
}
fn target(kind:ev::TargetKind,id:&str)->ev::Target{ev::Target{kind,id:id.into()}}
fn props(host:&str,source:&str,doc:ManagedDocument,next_id:u64)->Result<BTreeMap<String,Value>,String>{
 let mut p=BTreeMap::new();managed_prefab::write(&mut p,&GraphDraft{version:1,host:host.into(),source:source.into(),next_id,document:doc})?;Ok(p)
}
fn generate(out:&Path,index:SemanticIndex)->Result<J,Box<dyn Error>>{
 let mut registry:ProjectRegistry=serde_json::from_value(json!({"assets":{"config":{"runtimeUuid":SO,"assetClass":"cc.ManagedScriptableAsset"}},"classes":{"EV3.Receiver":{"classId":"EV3.Receiver","fields":{}}}}))?;
 registry.restrict_assets(["config".into()].into_iter().collect());registry.enable_managed(index.clone())?;registry.register_scriptable("config".into(),"EV3.Config".into())?;
 let so_decl=declaration(&index,"EV3.Config","changed");
 let so_doc=ev::Document{declaration:so_decl.clone(),bindings:vec![row(&index,&so_decl,"self","EV3.Config","Add",target(ev::TargetKind::Scriptable,"self"),None,false)]};
 let so=ScriptableAsset{type_id:"EV3.Config".into(),props:props("EV3.Config","assets/events.ts",ManagedDocument{serialization_version:1,props:BTreeMap::from([("changed".into(),W::Event(so_doc))]),managed_objects:BTreeMap::new()},1)?};
 let so=ScriptableAsset::from_json(&so.to_json())?;
 put(out,SO,&export_scriptable(&so,"EV3 Config","config",&registry)?.table)?;
 let mut scene=Scene::new("EV3 Scene");let root=scene.create_node(scene.root,"EV3 root",None).map_err(|e|e.to_string())?;
 let twins=scene.create_node(root,"Twins",None).map_err(|e|e.to_string())?;
 let first=comp(&mut scene,twins,"EV3.Receiver",BTreeMap::new());let second=comp(&mut scene,twins,"EV3.Receiver",BTreeMap::new());
 let selected=format!("component:{}",second.0);let other=format!("component:{}",first.0);
 let hit=declaration(&index,"EV3.Host","hit");let pulse=declaration(&index,"EV3.State","pulse");let rec=declaration(&index,"EV3.Host","record");let map=declaration(&index,"EV3.Host","map");
 let row_hit=|id,class,name,t,constant,convert|row(&index,&hit,id,class,name,t,constant,convert);
 let hit_doc=ev::Document{declaration:hit.clone(),bindings:vec![
  row_hit("target","EV3.Receiver","Add",target(ev::TargetKind::Component,&selected),None,false),
  row_hit("self","EV3.Host","AddOwn",target(ev::TargetKind::Component,"self"),None,false),
  row_hit("asset","EV3.Config","Add",target(ev::TargetKind::Scriptable,"config"),None,false),
  row_hit("static","EV3.Service","Show",target(ev::TargetKind::Static,"EV3.Service"),None,true)
 ]};
 let pulse_doc=ev::Document{declaration:pulse.clone(),bindings:vec![row(&index,&pulse,"nested","EV3.Receiver","Add",target(ev::TargetKind::Component,&selected),Some(5.),false)]};
 let rec_doc=ev::Document{declaration:rec.clone(),bindings:vec![row(&index,&rec,"record","EV3.Receiver","Add",target(ev::TargetKind::Component,&other),Some(7.),false)]};
 let map_doc=ev::Document{declaration:map.clone(),bindings:vec![row(&index,&map,"map","EV3.Receiver","Add",target(ev::TargetKind::Component,&selected),Some(11.),false)]};
 let doc=ManagedDocument{serialization_version:1,props:BTreeMap::from([
  ("first".into(),W::ManagedRef("r1".into())),("same".into(),W::ManagedRef("r1".into())),("hit".into(),W::Event(hit_doc)),
  ("record".into(),W::Record(vec![RecordEntry{key:"one".into(),value:W::Event(rec_doc)}])),
  ("map".into(),W::Map(vec![MapEntry{key:W::String("one".into()),value:W::Event(map_doc)}]))
 ]),managed_objects:BTreeMap::from([("r1".into(),WireObject{type_id:"EV3.State".into(),schema_version:1,fields:BTreeMap::from([("next".into(),W::ManagedRef("r1".into())),("pulse".into(),W::Event(pulse_doc))])})])};
 let owner=comp(&mut scene,root,"EV3.Host",props("EV3.Host","assets/events.ts",doc,2)?);
 let scene:Scene=serde_json::from_str(&serde_json::to_string(&scene)?)?;
 let reopened=scene.node(root).unwrap().component_by_id(owner).unwrap();
 assert!(reopened.props.contains_key(SLOT));
 let native=export_scene_with_policy(&scene,"EV3", &registry,LinkPolicy::Reject)?;
 assert!(!native.table.iter().any(|r|r.get(SLOT).is_some()));
 put(out,SCENE,&native.table)?;
 let mut broken=scene.clone();let b=&mut broken.node_mut(root).unwrap().component_by_id_mut(owner).unwrap().props;
 let mut d=managed_prefab::read(b)?.unwrap();let W::Event(e)=d.document.props.get_mut("hit").unwrap()else{panic!()};e.bindings[0].method.signature_id="stale".into();managed_prefab::write(b,&d)?;
 assert!(export_scene_with_policy(&broken,"bad",&registry,LinkPolicy::Reject).is_err());
 let base=PrefabAsset::from_subtree_checked(&scene.snapshot(root).unwrap(),None)?;
 let mut variant=base.clone();let p=&mut variant.nodes.iter_mut().find(|n|n.id==variant.root).unwrap().components.iter_mut().find(|c|c.type_id=="EV3.Host").unwrap().props;
 let mut d=managed_prefab::read(p)?.unwrap();let W::Event(e)=d.document.props.get_mut("hit").unwrap()else{panic!()};
 let parameter_id=e.bindings[0].method.parameters[0].id.clone();e.bindings.iter_mut().find(|r|r.listener_id=="target").unwrap().arguments[0]=ev::Argument::Constant{parameter_id,value:ev::Scalar::Number(19.)};e.bindings.swap(0,1);
 managed_prefab::write(p,&d)?;
 let delta=diff_prefabs_checked(&base,&variant)?;let mut catalog=PrefabCatalog::default();catalog.require_stable_identities(true);
 let base_file=PrefabFile::from_json(&base.to_json())?;
 let variant_file=PrefabFile::from_json(&PrefabVariant::new(PREFAB,BASE_URL,delta).to_json())?;
 catalog.insert_with_uuid(BASE_URL.into(),PREFAB.into(),base_file)?;catalog.insert_with_uuid(VARIANT_URL.into(),VARIANT.into(),variant_file)?;
 let all=catalog.resolve_all()?;
 put(out,PREFAB,&export_prefab(&all[BASE_URL],"EV3 Prefab",BASE_URL,&registry,LinkPolicy::Reject)?.table)?;
 put(out,VARIANT,&export_prefab(&all[VARIANT_URL],"EV3 Variant",VARIANT_URL,&registry,LinkPolicy::Flatten)?.table)?;
 Ok(json!({"scene":SCENE,"prefab":PREFAB,"variant":VARIANT,"config":SO,"importBase":"s6-import"}))
}
fn main()->Result<(),Box<dyn Error>>{
 let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("fixture directory required")?);
 let index=SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(&fs::read(dir.join("ev3-semantic.json"))?)?)?;
 let m=generate(&dir,index)?;fs::write(dir.join("ev3.json"),serde_json::to_vec_pretty(&m)?)?;Ok(())
}

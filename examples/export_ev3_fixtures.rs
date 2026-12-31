use std::{collections::BTreeMap,error::Error,fs,path::{Path,PathBuf}};
use cocos_editor_rs::domain::{Scene,NodeId,ComponentId,Component,Value,
    prefab::{PrefabAsset,PrefabFile,PrefabVariant,diff_prefabs_checked},scriptable::ScriptableAsset,
    semantic::{SemanticDocument,SemanticIndex,SemanticSchema,managed_authoring::{GraphDraft,SLOT},managed_document::{ManagedDocument,WireValue as W,WireObject,RecordEntry,MapEntry},managed_prefab},
    signals::serializable_event as ev};
use cocos_editor_rs::infrastructure::scene_export::{export_scene_with_policy,LinkPolicy,managed::export_scriptable,prefab::{PrefabCatalog,ResolvedPrefab,export_prefab},registry::ProjectRegistry};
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
 let mut hit_doc=ev::Document{declaration:hit.clone(),bindings:vec![
  row_hit("target","EV3.Receiver","Add",target(ev::TargetKind::Component,&selected),None,false),
  row_hit("self","EV3.Host","AddOwn",target(ev::TargetKind::Component,"self"),None,false),
  row_hit("asset","EV3.Config","Add",target(ev::TargetKind::Scriptable,"config"),None,false),
  row_hit("static","EV3.Service","Show",target(ev::TargetKind::Static,"EV3.Service"),None,true)
 ]};
 if index.event_catalog().unwrap().wire().types.iter().any(|t|t.id=="EV5.ListenerOnly"){
  hit_doc.bindings.push(row_hit("ev5-only","EV5.ListenerOnly","Run",target(ev::TargetKind::Static,"EV5.ListenerOnly"),None,false));
  let mut convert=row_hit("ev5-converted","EV3.Service","Show",target(ev::TargetKind::Static,"EV3.Service"),None,true);
  let ev::Argument::Converted{converter_id,..}=&mut convert.arguments[0]else{panic!()};*converter_id="EV5.Format".into();hit_doc.bindings.push(convert);
 }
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
// EV4 uses the same exact observed TypeChecker snapshot as EV3. Author typed
// builtin owner values via GraphDraft plus the same picker transaction model.
fn generate_ev4(out:&Path,index:SemanticIndex)->Result<(),Box<dyn Error>>{
 use cocos_editor_rs::domain::signals::event_authoring as author;
 let mut registry:ProjectRegistry=serde_json::from_value(json!({"classes":{"EV3.Receiver":{"classId":"EV3.Receiver","fields":{}}}}))?;
 registry.enable_managed(index.clone())?;
 let mut scene=Scene::new("EV4 Native UI");
 let root=scene.create_node(scene.root,"EV4 Root",None).map_err(|e|e.to_string())?;
 let twins=scene.create_node(root,"Receivers",None).map_err(|e|e.to_string())?;
 let _first=comp(&mut scene,twins,"EV3.Receiver",BTreeMap::new());
 let second=comp(&mut scene,twins,"EV3.Receiver",BTreeMap::new());
 let selected=format!("component:{}",second.0);
 let label=scene.create_node(root,"Label target",None).map_err(|e|e.to_string())?;
 // This smoke runs headless without a builtin render-material setup. Inactive
 // Label still exercises the actual native setter and exact object reference.
 scene.node_mut(label).unwrap().active=false;
 let label_id=comp(&mut scene,label,"cc.Label",BTreeMap::from([("string".into(),Value::String("before".into()))]));
 let mut ids=vec![];
 let manifest:J=serde_json::from_str(include_str!("../data/builtin/package.json"))?;
 for (class,name,field,method,constant) in [
  ("cc.Button","Button","clickEvent","Add",Some(5.)),
  ("cc.Toggle","Toggle","checkEvent","Flag",None),
  ("cc.Slider","Slider","slideEvent","Add",None),
  ("cc.ScrollView","Scroll","scrollEvent","Text",None),
  ("cc.PageView","Page","pageEvent","Add",None),
  ("cc.EditBox","Edit","textChangedEvent","Text",None),
  ("cc.ToggleContainer","Container","checkEvent","Flag",None)
 ]{
  let node=scene.create_node(root,name,None).map_err(|e|e.to_string())?;
  // EditBox invokes Sprite graphics setup onEnable; this native codec smoke
  // exercises its actual platform text callback, not visual/IME rendering.
  if class=="cc.EditBox"{scene.node_mut(node).unwrap().active=false;}
  comp(&mut scene,node,"cc.UITransform",BTreeMap::new());
  let schema:cocos_editor_rs::domain::ComponentSchema=serde_json::from_value(manifest["contributions"]["components"].as_array().unwrap().iter().find(|s|s["id"]==class).unwrap().clone())?;
  let mut ordinary=schema.default_props();
  if class=="cc.Button"{ordinary.insert("interactable".into(),Value::Bool(true));ordinary.insert("transition".into(),Value::Enum(0));}
  if class=="cc.ScrollView"||class=="cc.PageView" {
   let content=scene.create_node(node,"Content",None).map_err(|e|e.to_string())?;
   comp(&mut scene,content,"cc.UITransform",BTreeMap::new());ordinary.insert("content".into(),Value::Node(Some(content)));
  }
  let mut draft=GraphDraft::initialize(&index,class,author::BUILTIN_SOURCE,cocos_editor_rs::domain::semantic::managed_document::OwnerScope::Scene,&ordinary)?;
  let W::Event(doc)=draft.document.props.get_mut(field).unwrap()else{panic!()};
  let catalog=index.event_catalog().unwrap();
  let callable=catalog.candidates("EV3.Receiver",ev::TargetKind::Component).into_iter().find(|m|m.name==method).unwrap();
  let mut binding=author::replacement(catalog,doc,None,target(ev::TargetKind::Component,&selected),callable)?;
  if let Some(n)=constant{binding.arguments[0]=ev::Argument::Constant{parameter_id:callable.method.parameters[0].id.clone(),value:ev::Scalar::Number(n)};}
  else{binding.arguments[0]=author::argument_choices(catalog,&doc.declaration,&callable.method.parameters[0]).into_iter().find(|(_,a)|matches!(a,ev::Argument::Event{..})).unwrap().1;}
  doc.bindings.push(binding);
  if class=="cc.Button"{
   // Also a disabled listener targeting the same exact instance.
   let mut disabled=author::replacement(catalog,doc,None,target(ev::TargetKind::Component,&selected),callable)?;
   disabled.enabled=false;doc.bindings.push(disabled);
   let static_m=catalog.candidates("EV3.Service",ev::TargetKind::Static).into_iter().find(|m|m.name=="Show").unwrap();
   let mut static_row=author::replacement(catalog,doc,None,target(ev::TargetKind::Static,"EV3.Service"),static_m)?;
   static_row.arguments[0]=ev::Argument::Constant{parameter_id:static_m.method.parameters[0].id.clone(),value:ev::Scalar::String("button".into())};doc.bindings.push(static_row);
   let native_m=catalog.candidates("cc.Label",ev::TargetKind::Component).into_iter().find(|m|m.name=="SetText").unwrap();
   let mut label_row=author::replacement(catalog,doc,None,target(ev::TargetKind::Component,&format!("component:{}",label_id.0)),native_m)?;
   label_row.arguments[0]=ev::Argument::Constant{parameter_id:"value".into(),value:ev::Scalar::String("native label".into())};doc.bindings.push(label_row);

  }
  managed_prefab::write(&mut ordinary,&draft)?;
  ids.push((node,comp(&mut scene,node,class,ordinary)));
 }
 let table=export_scene_with_policy(&scene,"EV4",&registry,LinkPolicy::Reject)?;
 let reopened:Scene=serde_json::from_str(&serde_json::to_string(&scene)?)?;
 assert_eq!(table.table,export_scene_with_policy(&reopened,"EV4",&registry,LinkPolicy::Reject)?.table);
 assert!(table.table.iter().any(|r|r["__type__"]=="cc.Button"&&r["_interactable"]==true&&r["_transition"]==0&&r["_managedGraphDocument"].is_string()));
 const UI_SCENE:&str="3e6a0f04-1234-4abc-8abc-000000000001";
 const UI_PREFAB:&str="3e6a0f04-1234-4abc-8abc-000000000002";
 put(out,UI_SCENE,&table.table)?;
 let base=PrefabAsset::from_subtree_checked(&scene.snapshot(root).unwrap(),None)?;
 put(out,UI_PREFAB,&export_prefab(&ResolvedPrefab{asset:base,variant_depth:0},"EV4 UI Prefab","db://assets/EV4.prefab",&registry,LinkPolicy::Reject)?.table)?;
 let mut ordinary_scene=reopened.clone();
 for (n,id) in &ids{ordinary_scene.node_mut(*n).unwrap().component_by_id_mut(*id).unwrap().props.remove(SLOT);}
 let ordinary_base=PrefabAsset::from_subtree_checked(&ordinary_scene.snapshot(root).unwrap(),None)?;
 let ordinary_table=export_prefab(&ResolvedPrefab{asset:ordinary_base,variant_depth:0},"EV4 ordinary UI","db://assets/EV4-ordinary.prefab",&registry,LinkPolicy::Reject)?;
 fs::write(out.join("ev4-ui.prefab"),serde_json::to_vec_pretty(&ordinary_table.table)?)?;
 let mut bad=reopened.clone();
 let (n,id)=ids[0];let p=&mut bad.node_mut(n).unwrap().component_by_id_mut(id).unwrap().props;
 let legacy=cocos_editor_rs::domain::signals::legacy_offline::Binding{id:"legacy".into(),enabled:false,target:None,action:cocos_editor_rs::domain::signals::legacy_offline::Action::LabelText,arg:Value::String("old".into())};
 p.insert(cocos_editor_rs::domain::signals::legacy_offline::PROPERTY.into(),cocos_editor_rs::domain::signals::legacy_offline::encode(&[legacy]));
 assert!(export_scene_with_policy(&bad,"EV4",&registry,LinkPolicy::Reject).is_err());
 fs::write(out.join("ev4.json"),serde_json::to_vec_pretty(&json!({"scene":UI_SCENE,"prefab":UI_PREFAB,"importBase":"s6-import"}))?)?;
 Ok(())
}
fn generate_ev7(out:&Path,index:&SemanticIndex)->Result<(),Box<dyn Error>>{
 use cocos_editor_rs::domain::signals::{event_migration::{Repairs,Repair},native_event_migration};
 let id="3e6a0f04-1234-4abc-8abc-000000000001";
 let path=out.join("s6-import").join(&id[..2]).join(format!("{id}.json"));
 let mut table:Vec<J>=serde_json::from_slice(&fs::read(path)?)?;
 let button=table.iter().position(|v|v["__type__"]=="cc.Button").unwrap();
 let edit=table.iter().position(|v|v["__type__"]=="cc.EditBox").unwrap();
 let label=table.iter().position(|v|v["__type__"]=="cc.Label").unwrap();
 let receivers=table.iter().enumerate().filter(|(_,r)|r["__type__"]=="EV3.Receiver").map(|(i,_)|i).collect::<Vec<_>>();
 let selected=receivers[1];let node=table[selected]["node"]["__id__"].as_u64().unwrap();
 for i in [button,edit]{table[i].as_object_mut().unwrap().remove("_managedGraphDocument");table[i].as_object_mut().unwrap().remove("_managedGraphReferences");}
 let raw=json!({"__type__":"cc.ClickEvent","target":{"__id__":node},"_componentId":"EV3.Receiver","handler":"Text","customEventData":"explicit custom"});
 let old_idx=table.len();table.push(raw);table[button]["clickEvents"]=json!([{"__id__":old_idx}]);
 table[button]["serializedClickSignals"]=json!([{"__type__":"cc.SerializedSignalBinding","id":"oldlabel","enabled":true,"action":"cc.Label.SetText.v1","target":{"__id__":label},"textValue":"migrated label","numberValue":24,"boolValue":false}]);
 table[edit]["textChanged"]=json!([{"__type__":"cc.ClickEvent","target":{"__id__":node},"_componentId":"EV3.Receiver","handler":"Text","customEventData":""}]);
 let source="assets/legacy.scene";
 let (unchanged,report)=native_event_migration::migrate(index,source,&table,&Repairs::default())?;
 assert_eq!(unchanged,table);assert!(report.findings.iter().any(|f|f.status=="blocked"));
 let text_method=index.event_catalog().unwrap().candidates("EV3.Receiver",ev::TargetKind::Component).into_iter().find(|m|m.name=="Text").unwrap();
 let mut repairs=Repairs::default();
 for (owner,field,custom) in [(button,"clickEvents",true),(edit,"textChanged",false)]{
    let f=report.findings.iter().find(|f|f.owner==owner as u64+1&&f.field==field&&f.row==Some(0)).unwrap();
    let arg=if custom{ev::Argument::Constant{parameter_id:text_method.method.parameters[0].id.clone(),value:ev::Scalar::String("explicit custom".into())}}else{ev::Argument::Event{parameter_id:text_method.method.parameters[0].id.clone(),event_parameter_id:"text".into()}};
    repairs.rows.push(Repair{asset:source.into(),owner:owner as u64+1,field:field.into(),row:0,legacy_sha256:f.legacy_sha256.clone().unwrap(),target:ev::Target{kind:ev::TargetKind::Component,id:format!("component:{}",selected+1)},method_id:text_method.method.id.clone(),arguments:vec![arg]});
 }
 let (migrated,report)=native_event_migration::migrate(index,source,&table,&repairs)?;
 assert!(report.changed,"{:?}",report.findings);assert_eq!(report.findings.iter().filter(|f|f.status=="blocked").count(),0);
 assert!(!migrated.iter().any(|r|r["__type__"]=="cc.ClickEvent"));
 let (same,again)=native_event_migration::migrate(index,source,&migrated,&repairs)?;assert!(!again.changed);assert_eq!(same,migrated);
 let uuid="3e6a0f07-1234-4abc-8abc-000000000001";put(out,uuid,&migrated)?;
 // Source-audited ordinary component export from the real Rust schema.
 let mut media=Scene::new("EV7 Media");let root=media.create_node(media.root,"Media",None).map_err(|e|e.to_string())?;
 media.node_mut(root).unwrap().active=false;
 let manifest:J=serde_json::from_str(include_str!("../data/builtin/package.json"))?;
 for host in ["cc.UITransform","cc.VideoPlayer","cc.WebView","cc.UICoordinateTracker"]{
    let schema:cocos_editor_rs::domain::ComponentSchema=serde_json::from_value(manifest["contributions"]["components"].as_array().unwrap().iter().find(|r|r["id"]==host).unwrap().clone())?;
    comp(&mut media,root,host,schema.default_props());
 }
 let prefab=PrefabAsset::from_subtree_checked(&media.snapshot(root).unwrap(),None)?;
 let media_table=export_prefab(&ResolvedPrefab{asset:prefab,variant_depth:0},"EV7 Media","db://assets/EV7Media.prefab",&ProjectRegistry::default(),LinkPolicy::Reject)?.table;
 let media_uuid="3e6a0f07-1234-4abc-8abc-000000000002";put(out,media_uuid,&media_table)?;
 fs::write(out.join("ev7-media.prefab"),serde_json::to_vec_pretty(&media_table)?)?;
 fs::write(out.join("ev7.json"),serde_json::to_vec(&json!({"scene":uuid,"media":media_uuid,"report":report.findings,"legacyRows":3}))?)?;
 fs::write(out.join("ev7-legacy-native.json"),serde_json::to_vec_pretty(&table)?)?;
 fs::write(out.join("ev7-repairs.json"),serde_json::to_vec_pretty(&repairs)?)?;
 Ok(())
}
// EV8 replaces the old GD3d fixture's six authored rows with the real
// typed registry. Keep hierarchy/variant/clone/dispatch behavior oracles.
fn generate_ev8(out:&Path,index:&SemanticIndex)->Result<(),Box<dyn Error>>{
 use cocos_editor_rs::domain::signals::event_authoring as author;
 let mut scene=Scene::new("Base");
 let root=scene.root;let child=scene.create_node(root,"Caption",None).map_err(|e|e.to_string())?;
 comp(&mut scene,child,"cc.UITransform",BTreeMap::from([("contentSize".into(),Value::Vec2(cocos_editor_rs::domain::Vec2::new(120.,40.)))]));
 let label=comp(&mut scene,child,"cc.Label",BTreeMap::from([("string".into(),Value::String("Base label".into())),("fontSize".into(),Value::Float(24.))]));
 comp(&mut scene,root,"cc.UITransform",BTreeMap::from([("contentSize".into(),Value::Vec2(cocos_editor_rs::domain::Vec2::new(120.,40.)))]));
 let button=comp(&mut scene,root,"cc.Button",BTreeMap::from([("target".into(),Value::Node(Some(child))),("interactable".into(),Value::Bool(false)),("transition".into(),Value::Enum(0))]));
 let props=&mut scene.node_mut(root).unwrap().component_by_id_mut(button).unwrap().props;
 let mut draft=GraphDraft::initialize(index,"cc.Button",author::BUILTIN_SOURCE,cocos_editor_rs::domain::semantic::managed_document::OwnerScope::Scene,props)?;
 let W::Event(doc)=draft.document.props.get_mut("clickEvent").unwrap() else{panic!("missing typed event")};
 let cat=index.event_catalog().unwrap();
 for (id,enabled,class,name,value,target) in [
    ("click-1",true,"cc.Label","SetText",ev::Scalar::String("Signal first".into()),format!("component:{}",label.0)),
    ("click-2",true,"cc.Label","SetText",ev::Scalar::String("Signal last".into()),format!("component:{}",label.0)),
    ("size",true,"cc.Label","SetFontSize",ev::Scalar::Number(32.),format!("component:{}",label.0)),
    ("disabled",false,"cc.Label","SetText",ev::Scalar::String("DO NOT RUN".into()),format!("component:{}",label.0)),
    ("missing-reviewed",false,"cc.Label","SetText",ev::Scalar::String("DO NOT RUN".into()),format!("component:{}",label.0)),
    ("disable-button",true,"cc.Button","SetInteractable",ev::Scalar::Boolean(false),"self".into())
 ] {
    let method=cat.candidates(class,ev::TargetKind::Component).into_iter().find(|m|m.name==name).unwrap();
    doc.bindings.push(ev::Binding{listener_id:id.into(),enabled,target:ev::Target{kind:ev::TargetKind::Component,id:target},method:method.method.clone(),arguments:vec![ev::Argument::Constant{parameter_id:method.method.parameters[0].id.clone(),value}]});
 }
 managed_prefab::write(props,&draft)?;
 let (_,nodes)=scene.prefab_parts();let base=PrefabAsset{kind:"prefab".into(),root,nodes};
 let mut target=base.clone();let a=target.nodes.iter_mut().find(|n|n.id==root).unwrap();a.name="Variant".into();a.scale=cocos_editor_rs::domain::Vec3::new(2.,2.,1.);
 target.nodes.iter_mut().find(|n|n.id==child).unwrap().component_by_id_mut(label).unwrap().props.insert("string".into(),Value::String("Variant label".into()));
 let overrides=diff_prefabs_checked(&base,&target)?;
 let variant=cocos_editor_rs::domain::prefab::apply_overrides_checked(&base,&overrides)?;
 let mut registry=ProjectRegistry::default();registry.enable_managed(index.clone())?;
 const BASE_ID:&str="3e6a0f08-1234-4abc-8abc-000000000001";
 const VAR_ID:&str="3e6a0f08-1234-4abc-8abc-000000000002";
 const LEGACY_ID:&str="3e6a0f08-1234-4abc-8abc-000000000003";
 let base_table=export_prefab(&ResolvedPrefab{asset:base,variant_depth:0},"Base","db://assets/EV8Base.prefab",&registry,LinkPolicy::Reject)?.table;
 let mut empty_old=base_table.clone();let i=empty_old.iter().position(|r|r["__type__"]=="cc.Button").unwrap();
 empty_old[i]["clickEvents"]=json!([]);empty_old[i]["serializedClickSignals"]=json!([]);
 let (clean,report)=cocos_editor_rs::domain::signals::native_event_migration::migrate(index,"assets/empty-legacy.prefab",&empty_old,&Default::default())?;
 assert!(report.changed);assert_eq!(clean,base_table,"EV8 empty legacy fields cleaned without changing persistent graph");

 let variant_table=export_prefab(&ResolvedPrefab{asset:variant,variant_depth:1},"Variant","db://assets/EV8Variant.prefab",&registry,LinkPolicy::Flatten)?.table;
 put(out,BASE_ID,&base_table)?;put(out,VAR_ID,&variant_table)?;
 fs::write(out.join("ev8-typed-signals.prefab"),serde_json::to_vec_pretty(&base_table)?)?;
 // Negative-only old fixture: runtime must reject before class lookup.
 let legacy:Vec<J>=serde_json::from_slice(&fs::read(out.join("ev7-legacy-native.json"))?)?;put(out,LEGACY_ID,&legacy)?;
 fs::write(out.join("ev8.json"),serde_json::to_vec(&json!({"base":BASE_ID,"variant":VAR_ID,"legacy":LEGACY_ID}))?)?;
 Ok(())
}
fn generate_ev5(out:&Path)->Result<(),Box<dyn Error>>{
 use cocos_editor_rs::infrastructure::native_event_package::{assemble,write_package,PackageInput};
 let compiler=out.join("ev5-compiler");
 if !compiler.is_dir(){return Ok(())}
 let index=SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(&fs::read(compiler.join("index.json"))?)?)?;
 let report:J=serde_json::from_slice(&fs::read(compiler.join("report.json"))?)?;
 let manifest:J=serde_json::from_slice(&fs::read(compiler.join("manifest.json"))?)?;
 let native_dir=out.join("ev5-native-tables");fs::create_dir_all(&native_dir)?;
 let main=generate(&native_dir,index.clone())?;generate_ev4(&native_dir,index.clone())?;
 let imports_dir=native_dir.join("s6-import");let mut imports=Vec::new();
 for prefix in fs::read_dir(imports_dir)?{for file in fs::read_dir(prefix?.path())?{
    let path=file?.path();let id=path.file_stem().unwrap().to_str().unwrap().to_owned();
    imports.push((id,serde_json::from_slice::<Vec<J>>(&fs::read(path)?)?));
 }}
 let host_classes=index.classes().filter(|c|!c.is_abstract).map(|c|(c.class_id.clone(),c.class_id.clone())).collect::<BTreeMap<_,_>>();
 let code=fs::read_to_string(compiler.join("bundle.mjs"))?;let map=fs::read_to_string(compiler.join("bundle.mjs.map"))?;
 let startup=main["scene"].as_str().unwrap();let fp=manifest["fingerprint"].as_str().unwrap();
 let build=|imports:&[(String,Vec<J>)]|assemble(PackageInput{index:&index,fingerprint:fp,optimized:report["optimized"]==true,code:&code,source_map:&map,startup,host_classes:&host_classes,imports});
 let package=build(&imports)?;
 let mut legacy_imports=imports.clone();
 let table=&mut legacy_imports.iter_mut().find(|(id,_)|id==startup).unwrap().1;
 table.push(json!({"__type__":"cc.Button","clickEvents":[]}));
 assert!(build(&legacy_imports).unwrap_err().contains("EV8 retired"),"EV8 native package must reject retired fields");

 // Negative control: valid table with stale method cannot be packaged.
 let mut stale=imports.clone();let table=&mut stale.iter_mut().find(|(id,_)|id==startup).unwrap().1;
 let row=table.iter_mut().find(|r|r["__type__"]=="EV3.Host").unwrap();
 let mut envelope:J=serde_json::from_str(row["_managedGraphDocument"].as_str().unwrap())?;
 envelope["document"]["props"]["hit"]["v"]["bindings"][0]["method"]["signatureId"]=json!("stale");
 row["_managedGraphDocument"]=json!(serde_json::to_string(&envelope)?);assert!(build(&stale).is_err());
 let mut missing=imports.clone();missing.retain(|(id,_)|id!=SO);assert!(build(&missing).is_err());
 let path=out.join("ev5-package");fs::create_dir_all(&path)?;write_package(&path,&package)?;
 // EV6 new UUID content only; candidate preserves byte-identical base dependencies.
 use cocos_editor_rs::infrastructure::native_event_content::{assemble as content,ContentRequest};
 let remote1="3e6a0f06-1234-4abc-8abc-000000000001";
 let remote_prefab="3e6a0f06-1234-4abc-8abc-000000000002";
 let remote2="3e6a0f06-1234-4abc-8abc-000000000003";
 let mut candidate=imports.clone();
 for (new,old) in [(remote1,startup),(remote_prefab,PREFAB),(remote2,startup)]{
    candidate.push((new.into(),imports.iter().find(|(id,_)|id==old).unwrap().1.clone()));
 }
 let candidate_path=out.join("ev6-candidate");fs::create_dir_all(&candidate_path)?;write_package(&candidate_path,&build(&candidate)?)?;
 let make=|roots:&[String],sequence,bundle_id|content(ContentRequest{base:&path,candidate:&candidate_path,roots,bundle_id,publisher:"fixture",channel:"stable",sequence});
 let one=make(&[remote1.into(),remote_prefab.into()],1,"remote-one")?;
 let two=make(&[remote2.into()],2,"remote-two")?;
 for (dir,data) in [("ev6-one",&one),("ev6-two",&two)]{let dest=out.join(dir);fs::create_dir_all(&dest)?;write_package(&dest,data)?;}
 assert!(make(&[startup.into()],3,"existing").is_err());
 assert!(make(&["00000000-0000-4000-8000-000000000000".into()],3,"missing").is_err());
 fs::write(out.join("ev6.json"),serde_json::to_vec(&json!({"remote1":remote1,"remotePrefab":remote_prefab,"remote2":remote2}))?)?;
 let mut tampered=package.clone();tampered.get_mut("bundle.mjs").unwrap()[0]^=1;
 let broken=out.join("ev5-tampered");fs::create_dir_all(&broken)?;write_package(&broken,&tampered)?;
 fs::write(out.join("ev5.json"),serde_json::to_vec_pretty(&json!({"startup":startup,"config":SO,"prefab":PREFAB,"variant":VARIANT,"uiScene":"3e6a0f04-1234-4abc-8abc-000000000001"}))?)?;
 Ok(())
}
fn main()->Result<(),Box<dyn Error>>{
 let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("fixture directory required")?);
 let index=SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(&fs::read(dir.join("ev3-semantic.json"))?)?)?;
 let m=generate(&dir,index.clone())?;generate_ev4(&dir,index.clone())?;generate_ev7(&dir,&index)?;generate_ev8(&dir,&index)?;generate_ev5(&dir)?;fs::write(dir.join("ev3.json"),serde_json::to_vec_pretty(&m)?)?;Ok(())
}

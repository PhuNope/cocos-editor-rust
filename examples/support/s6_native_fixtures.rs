use std::{collections::BTreeMap,error::Error,fs,path::Path};
use cocos_editor_rs::domain::{Scene,NodeId,ComponentId,Component,Value,
    prefab::{PrefabAsset,PrefabFile,PrefabVariant,diff_prefabs_checked},
    scriptable::ScriptableAsset,
    semantic::{SemanticDocument,SemanticIndex,managed_authoring::{GraphDraft,SLOT},managed_document::{ManagedDocument,WireValue as W,ExternalRef,ExternalRefKind as K},managed_prefab}};
use cocos_editor_rs::infrastructure::scene_export::{export_scene_with_policy,LinkPolicy,managed::export_scriptable,prefab::{PrefabCatalog,export_prefab},registry::ProjectRegistry};
use serde_json::{Value as J,json};

const DATA:&str="3e6a0f00-1234-4abc-8abc-000000000001";
const CONFIG:&str="3e6a0f00-1234-4abc-8abc-000000000002";
const SCENE:&str="3e6a0f00-1234-4abc-8abc-000000000003";
const PREFAB:&str="3e6a0f00-1234-4abc-8abc-000000000004";
const VARIANT:&str="3e6a0f00-1234-4abc-8abc-000000000005";
const BASE_URL:&str="db://assets/S6.prefab";
const VARIANT_URL:&str="db://assets/S6Variant.prefab";
fn external(kind:K,id:impl Into<String>)->W{W::ExternalRef(ExternalRef{kind,id:id.into()})}
fn put(out:&Path,uuid:&str,table:&[J])->Result<(),Box<dyn Error>>{
    let dir=out.join("s6-import").join(&uuid[..2]);fs::create_dir_all(&dir)?;
    fs::write(dir.join(format!("{uuid}.json")),serde_json::to_vec_pretty(table)?)?;Ok(())
}
fn component(scene:&mut Scene,node:NodeId,type_id:&str,props:BTreeMap<String,Value>)->ComponentId{
    let id=ComponentId(scene.alloc_id());scene.node_mut(node).unwrap().components.push(Component{id,type_id:type_id.into(),enabled:true,props});id
}
fn raw(d:GraphDraft)->Result<BTreeMap<String,Value>,String>{
    let mut p=BTreeMap::from([("legacy".into(),Value::Int(999))]);managed_prefab::write(&mut p,&d)?;Ok(p)
}
pub fn generate(out:&Path)->Result<J,Box<dyn Error>>{
    let mut schema:J=serde_json::from_slice(include_bytes!("../../tools/serialization-runtime/fixtures/managed-editor-schema.json"))?;
    let classes=schema["classes"].as_array_mut().unwrap();
    let host=classes.iter_mut().find(|c|c["classId"]=="Host").unwrap();
    let fields=host["fields"].as_array_mut().unwrap();
    fields.iter_mut().find(|f|f["name"]=="icon").unwrap()["schema"]["classId"]=json!("cc.Asset");
    fields.extend([
        json!({"name":"component","schema":{"kind":"external-reference","referenceKind":"component","classId":"cc.Component"}}),
        json!({"name":"config","schema":{"kind":"external-reference","referenceKind":"scriptable","classId":"Config"}}),
        json!({"name":"configAgain","schema":{"kind":"external-reference","referenceKind":"scriptable","classId":"Config"}}),
        json!({"name":"byNode","schema":{"kind":"map","key":{"kind":"external-reference","referenceKind":"node","classId":"cc.Node"},"value":{"kind":"external-reference","referenceKind":"component","classId":"cc.Component"}}}),
    ]);
    classes.push(json!({"classId":"Config","name":"Config","file":"assets/config.ts","abstract":false,"category":"scriptable","serializable":false,"managedEligible":false,"baseClassIds":[],"interfaces":[],"fields":[
        {"name":"primary","schema":{"kind":"managed-reference","classId":"Attack"}},
        {"name":"secondary","schema":{"kind":"managed-reference","classId":"Attack"}},
        {"name":"title","schema":{"kind":"string"}}
    ]}));
    let index=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(schema.clone())?)?;
    let mut registry:ProjectRegistry=serde_json::from_value(json!({"assets":{
        "json-data":{"runtimeUuid":DATA,"assetClass":"cc.JsonAsset"},
        "shared-config":{"runtimeUuid":CONFIG,"assetClass":"cc.ManagedScriptableAsset"}
    }}))?;
    registry.restrict_assets(["json-data".into(),"shared-config".into()].into_iter().collect());
    registry.enable_managed(index)?;
    registry.register_scriptable("shared-config".into(),"Config".into())?;
    let golden=ManagedDocument::parse(include_bytes!("../../tools/serialization-runtime/fixtures/managed-editor-graph.json"))?;
    let mut config_doc=golden.clone();config_doc.props.retain(|k,_|k=="primary"||k=="secondary");config_doc.props.insert("title".into(),W::String("shared config".into()));
    let config=ScriptableAsset{type_id:"Config".into(),props:raw(GraphDraft{version:1,host:"Config".into(),source:"assets/config.ts".into(),next_id:3,document:config_doc})?};
    let config_artifact=export_scriptable(&config,"Config","shared-config",&registry)?;
    put(out,CONFIG,&config_artifact.table)?;
    put(out,DATA,&[json!({"__type__":"cc.JsonAsset","_name":"Data","_objFlags":0,"_native":"","json":{"value":42}})])?;
    let mut scene=Scene::new("S6 Scene");let root=scene.create_node(scene.root,"Managed root",None).map_err(|e|e.to_string())?;
    let child=scene.create_node(root,"Target",None).map_err(|e|e.to_string())?;
    let target=component(&mut scene,child,"cc.UITransform",BTreeMap::new());
    let mut doc=golden.clone();
    doc.props.insert("icon".into(),external(K::Asset,"json-data"));
    doc.props.insert("target".into(),external(K::Node,format!("node:{}",child.0)));
    doc.props.insert("component".into(),external(K::Component,format!("component:{}",target.0)));
    doc.props.insert("config".into(),external(K::Scriptable,"shared-config"));
    doc.props.insert("configAgain".into(),external(K::Scriptable,"shared-config"));
    doc.props.insert("byNode".into(),W::Map(vec![cocos_editor_rs::domain::semantic::managed_document::MapEntry{key:external(K::Node,format!("node:{}",child.0)),value:external(K::Component,format!("component:{}",target.0))}]));
    let owner=component(&mut scene,root,"Host",raw(GraphDraft{version:1,host:"Host".into(),source:"assets/host.ts".into(),next_id:3,document:doc})?);
    // Native export cannot silently drop managed graph without fresh metadata.
    assert!(export_scene_with_policy(&scene,"s6",&ProjectRegistry::default(),LinkPolicy::Reject).is_err());
    let main=export_scene_with_policy(&scene,"s6",&registry,LinkPolicy::Reject)?;
    assert!(!main.table.iter().any(|r|r.get(SLOT).is_some()||r.get("legacy").is_some()));
    put(out,SCENE,&main.table)?;
    let mut broken=scene.clone();
    let p=&mut broken.node_mut(root).unwrap().component_by_id_mut(owner).unwrap().props;
    let mut g=managed_prefab::read(p)?.unwrap();
    g.document.props.insert("component".into(),external(K::Component,"component:99999"));managed_prefab::write(p,&g)?;
    assert!(export_scene_with_policy(&broken,"s6",&registry,LinkPolicy::Reject).is_err());
    let base=PrefabAsset::from_subtree_checked(&scene.snapshot(root).unwrap(),None)?;
    let mut variant=base.clone();let root=variant.root;
    let p=&mut variant.nodes.iter_mut().find(|n|n.id==root).unwrap().components.iter_mut().find(|c|c.type_id=="Host").unwrap().props;
    let mut g=managed_prefab::read(p)?.unwrap();g.document.managed_objects.get_mut("r1").unwrap().fields.insert("damage".into(),W::Int(81.));managed_prefab::write(p,&g)?;
    let delta=diff_prefabs_checked(&base,&variant)?;
    let mut catalog=PrefabCatalog::default();catalog.require_stable_identities(true);
    catalog.insert_with_uuid(BASE_URL.into(),PREFAB.into(),PrefabFile::Prefab(base))?;
    catalog.insert_with_uuid(VARIANT_URL.into(),VARIANT.into(),PrefabFile::Variant(PrefabVariant::new(PREFAB,BASE_URL,delta)))?;
    let resolved=catalog.resolve_all()?;
    put(out,PREFAB,&export_prefab(&resolved[BASE_URL],"S6 prefab",BASE_URL,&registry,LinkPolicy::Reject)?.table)?;
    put(out,VARIANT,&export_prefab(&resolved[VARIANT_URL],"S6 variant",VARIANT_URL,&registry,LinkPolicy::Flatten)?.table)?;
    fs::write(out.join("s6-schema.json"),serde_json::to_vec_pretty(&schema)?)?;
    Ok(json!({"scene":SCENE,"prefab":PREFAB,"variant":VARIANT,"config":CONFIG,"data":DATA,"schema":"s6-schema.json","importBase":"s6-import"}))
}

#[cfg(test)]
mod tests{
    #[test]fn s6_fixture_exports_checked_native_tables(){
        let p=std::env::temp_dir().join(format!("cocos-s6-fixture-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&p).unwrap();let result=super::generate(&p);let _=std::fs::remove_dir_all(p);assert!(result.is_ok(),"{:?}",result.err());
    }
}

//! Structural prefab export tests; real Cocos instantiate is a separate acceptance step.
use cocos_editor_rs::application::build::{BuildInput, BuildOptions, Builder};
use cocos_editor_rs::domain::{Component, ComponentId, Scene, Value, Vec3};
use cocos_editor_rs::domain::asset::uuid_for_url;
use cocos_editor_rs::domain::prefab::{PrefabAsset, PrefabFile, PrefabLink, PrefabVariant, NodeOverride, VariantOverrides, AddedSubtree};
use cocos_editor_rs::infrastructure::{build::FsBuilder, fs_repos::ProjectPaths};
use cocos_editor_rs::infrastructure::scene_export::{LinkPolicy, export_scene, export_scene_with_policy, prefab::{PrefabCatalog, ResolvedPrefab, export_prefab}, registry::ProjectRegistry};
use serde_json::{Value as Json, json};

fn plain(name: &str) -> PrefabAsset {
    let mut scene = Scene::new(name);
    let child = scene.create_node(scene.root,"Child",None).unwrap();
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(scene.root).unwrap().components.push(Component {id,type_id:"cc.Button".into(),enabled:true,
        props:[("target".into(),Value::Node(Some(child)))].into_iter().collect()});
    let (root,nodes)=scene.prefab_parts();
    PrefabAsset {kind:"prefab".into(),root,nodes}
}
fn reference(v:&Json)->usize { v["__id__"].as_u64().unwrap() as usize }
fn node<'a>(table:&'a [Json],name:&str)->&'a Json { table.iter().find(|r|r["__type__"]=="cc.Node"&&r["_name"]==name).unwrap() }
fn link(url:&str)->PrefabLink { PrefabLink{asset:uuid_for_url(url),url:url.into(),file_id:1,root:true,file_components:Default::default(),outer_scopes:Default::default()} }
fn variant(base:&str,overrides:VariantOverrides)->PrefabFile { PrefabFile::Variant(PrefabVariant::new(&uuid_for_url(base),base,overrides)) }

#[test]
fn plain_prefab_root_trs_metadata_and_forward_reference() {
    let mut asset=plain("Root");
    asset.nodes[0].position=Vec3::new(10.0,20.0,0.0);
    let resolved=ResolvedPrefab{asset,variant_depth:0};
    let out=export_prefab(&resolved,"Root","db://assets/Root.prefab",&ProjectRegistry::default(),LinkPolicy::Reject).unwrap();
    let table=&out.table;
    assert_eq!(table[0]["__type__"],"cc.Prefab");
    assert_eq!(table[0]["data"],json!({"__id__":1}));
    assert_eq!(table[1]["_parent"],Json::Null);
    assert_eq!(table[1]["_lpos"]["x"],10.0);
    let info=&table[reference(&table[1]["_prefab"])];
    assert_eq!(info["__type__"],"cc.PrefabInfo");
    assert_eq!(info["asset"],json!({"__id__":0}));
    assert_eq!(info["root"],json!({"__id__":1}));
    let button=&table[reference(&table[1]["_components"][0])];
    assert_eq!(table[reference(&button["_target"])]["_name"],"Child");
    assert_eq!(table[reference(&button["__prefab"])]["__type__"],"cc.CompPrefabInfo");
    assert!(!table.iter().any(|r|r["__type__"]=="cc.SceneGlobals"));
    assert_eq!(out.table,export_prefab(&resolved,"Root","db://assets/Root.prefab",&ProjectRegistry::default(),LinkPolicy::Reject).unwrap().table);
}

#[test]
fn variant_chain_keeps_overrides_and_requires_explicit_flatten() {
    let mut catalog=PrefabCatalog::default();
    let base=plain("Base");
    let mut first=VariantOverrides::default();
    first.nodes.insert(base.root.0,NodeOverride{name:Some("First".into()),scale:Some(Vec3::new(2.0,2.0,1.0)),..Default::default()});
    let mut second=VariantOverrides::default();
    second.nodes.insert(base.root.0,NodeOverride{name:Some("Second".into()),active:Some(false),..Default::default()});
    catalog.insert("db://assets/Base.prefab".into(),PrefabFile::Prefab(base.clone())).unwrap();
    catalog.insert("db://assets/First.prefab".into(),variant("db://assets/Base.prefab",first)).unwrap();
    catalog.insert("db://assets/Second.prefab".into(),variant("db://assets/First.prefab",second)).unwrap();
    let resolved=catalog.resolve_all().unwrap();
    let result=&resolved["db://assets/Second.prefab"];
    assert_eq!(result.variant_depth,2);
    assert!(export_prefab(result,"Second","test",&ProjectRegistry::default(),LinkPolicy::Reject).is_err());
    let out=export_prefab(result,"Second","test",&ProjectRegistry::default(),LinkPolicy::Flatten).unwrap();
    assert_eq!(out.table[1]["_name"],"Second");
    assert_eq!(out.table[1]["_active"],false);
    assert_eq!(out.table[1]["_lscale"]["x"],2.0);
    assert!(out.warnings.iter().any(|w|w.message.contains("2 variant")));
    assert_eq!(resolved["db://assets/Base.prefab"].asset,base);
}

#[test]
fn nested_snapshot_retains_authored_values_without_instantiating_twice() {
    let mut catalog=PrefabCatalog::default();
    let url="db://assets/Inner.prefab";
    let mut host=plain("Host");
    host.nodes[1].name="Nested override".into();
    host.nodes[1].position=Vec3::new(123.0,0.0,0.0);
    host.nodes[1].prefab=Some(link(url));
    catalog.insert(url.into(),PrefabFile::Prefab(plain("Inner"))).unwrap();
    catalog.insert("db://assets/Host.prefab".into(),PrefabFile::Prefab(host.clone())).unwrap();
    let all=catalog.resolve_all().unwrap();
    let resolved=&all["db://assets/Host.prefab"];
    assert!(export_prefab(resolved,"Host","host",&ProjectRegistry::default(),LinkPolicy::Reject).is_err());
    let out=export_prefab(resolved,"Host","host",&ProjectRegistry::default(),LinkPolicy::Flatten).unwrap();
    assert_eq!(node(&out.table,"Nested override")["_lpos"]["x"],123.0);
    assert_eq!(out.table.iter().filter(|r|r["__type__"]=="cc.Node").count(),2);
    assert_eq!(resolved.asset,host);
    assert!(out.warnings.iter().any(|w|w.message.contains("flattened prefab instance")));
}

#[test]
fn missing_dependencies_cycles_and_stale_overrides_fail() {
    let mut catalog=PrefabCatalog::default();
    catalog.insert("db://assets/A.prefab".into(),variant("db://assets/B.prefab",Default::default())).unwrap();
    assert!(catalog.resolve_all().unwrap_err().message.contains("missing"));
    catalog.insert("db://assets/B.prefab".into(),variant("db://assets/A.prefab",Default::default())).unwrap();
    assert!(catalog.resolve_all().unwrap_err().message.contains("cycle"));
    let mut catalog=PrefabCatalog::default();
    let base=plain("Base");
    let mut stale=VariantOverrides::default();
    stale.nodes.insert(999,NodeOverride{name:Some("Missing".into()),..Default::default()});
    catalog.insert("db://assets/Base.prefab".into(),PrefabFile::Prefab(base)).unwrap();
    catalog.insert("db://assets/Stale.prefab".into(),variant("db://assets/Base.prefab",stale)).unwrap();
    assert!(catalog.resolve_all().unwrap_err().message.contains("stale"));
}

#[test]
fn variant_added_subtree_collision_is_rejected_not_guessed() {
    let base=plain("Base");
    let mut added=base.nodes[1].clone();
    added.parent=Some(base.root);
    let overrides=VariantOverrides{added:vec![AddedSubtree{parent:base.root.0,index:0,nodes:vec![added]}],..Default::default()};
    let mut catalog=PrefabCatalog::default();
    catalog.insert("db://assets/Base.prefab".into(),PrefabFile::Prefab(base)).unwrap();
    catalog.insert("db://assets/Variant.prefab".into(),variant("db://assets/Base.prefab",overrides)).unwrap();
    assert!(catalog.resolve_all().unwrap_err().message.contains("ambiguous added node ID"));
}

#[test]
fn scene_flatten_keeps_snapshot_and_native_scene_default_rejects() {
    let mut scene=Scene::new("Scene");
    let child=scene.create_node(scene.root,"Instance",None).unwrap();
    scene.node_mut(child).unwrap().prefab=Some(link("db://assets/Root.prefab"));
    let before=scene.clone();
    assert!(export_scene(&scene,"scene",&ProjectRegistry::default()).is_err());
    let out=export_scene_with_policy(&scene,"scene",&ProjectRegistry::default(),LinkPolicy::Flatten).unwrap();
    assert_eq!(node(&out.table,"Instance")["_prefab"],Json::Null);
    assert_eq!(scene,before);
}

#[test]
fn build_prefab_preflight_keeps_source_and_old_output() {
    let root=std::env::temp_dir().join(format!("cocos-prefab-export-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let assets=root.join("assets");
    std::fs::create_dir_all(assets.join("prefabs")).unwrap();
    let source=assets.join("prefabs/Root.prefab");
    let text=plain("Root").to_json();
    std::fs::write(&source,&text).unwrap();
    let builder=FsBuilder{paths:ProjectPaths{root:root.clone()}};
    let scene=Scene::new("Build");
    let input=BuildInput{project_name:"Test".into(),scene:&scene,scene_url:None,design:(640.0,480.0),interfaces:Default::default(),implementations:Default::default()};
    let opts=BuildOptions{native_prefabs:true,..Default::default()};
    let out=builder.build(&input,&opts).unwrap();
    assert_eq!(out.native_prefabs.len(),1);
    let native=out.native_prefabs[0].clone();
    assert!(native.ends_with("native-prefabs/prefabs/Root.prefab"));
    assert_eq!(std::fs::read_to_string(&source).unwrap(),text);
    std::fs::write(assets.join("prefabs/Broken.prefab"),"invalid").unwrap();
    assert!(builder.build(&input,&opts).is_err());
    assert!(native.is_file());
    let preview=builder.build(&input,&BuildOptions{preview:true,..opts}).unwrap();
    assert!(preview.native_prefabs.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

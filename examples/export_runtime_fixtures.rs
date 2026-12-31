//! Generate deterministic fixtures with the real Rust exporter for Engine E2.
use std::{collections::BTreeMap, error::Error, fs, path::Path};
use cocos_editor_rs::domain::{Component, ComponentId, NodeId, Scene, Value, Vec2, Vec3};
use cocos_editor_rs::domain::asset::uuid_for_url;
use cocos_editor_rs::domain::prefab::{PrefabAsset, PrefabFile, PrefabLink, PrefabVariant, NodeOverride, VariantOverrides, ComponentOverride, ComponentKey};
use cocos_editor_rs::infrastructure::scene_export::{export_scene_with_policy, LinkPolicy, SceneExport, prefab::{PrefabCatalog, export_prefab}, registry::ProjectRegistry};
use serde_json::json;
#[path="support/s6_native_fixtures.rs"] mod s6_native_fixtures;

const BASE: &str = "db://assets/Base.prefab";
const VARIANT: &str = "db://assets/Variant.prefab";
const FRAME_UUID: &str = "70f6c2d4-9921-4e87-8d23-b79a2404f211@f9941";
const PREFAB_UUID: &str = "70f6c2d4-9921-4e87-8d23-b79a2404f212";

fn component(scene: &mut Scene, node: NodeId, kind: &str, props: impl IntoIterator<Item=(&'static str, Value)>) {
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(node).unwrap().components.push(Component { id, type_id:kind.into(), enabled:true,
        props:props.into_iter().map(|(k,v)|(k.into(),v)).collect() });
}
fn label(scene: &mut Scene, node: NodeId, text: &str) {
    component(scene,node,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(120.0,40.0))),
        ("anchorPoint",Value::Vec2(Vec2::new(0.5,0.5)))]);
    component(scene,node,"cc.Label",[("string",Value::String(text.into())),("fontSize",Value::Float(24.0))]);
}
fn write(out:&Path,name:&str,artifact:SceneExport)->Result<(),Box<dyn Error>> {
    for warning in artifact.warnings { eprintln!("{name}: {warning}"); }
    fs::write(out.join(name),serde_json::to_vec_pretty(&artifact.table)?)?;
    Ok(())
}
fn main()->Result<(),Box<dyn Error>> {
    let out=std::env::args_os().nth(1).ok_or("usage: cargo run --example export_runtime_fixtures -- <output-dir>")?;
    let out=Path::new(&out);
    fs::create_dir_all(out)?;
    // The manifest is written last, so a failed generation cannot claim success.
    let manifest=out.join("manifest.json");
    if manifest.exists() { fs::remove_file(&manifest)?; }

    let mut registry:ProjectRegistry=serde_json::from_value(json!({
        "assets":{
            "test-frame":{"runtimeUuid":FRAME_UUID,"assetClass":"cc.SpriteFrame"},
            "test-prefab":{"runtimeUuid":PREFAB_UUID,"assetClass":"cc.Prefab"}
        },
        "classes":{
            "E2Probe":{"classId":"E2Probe","fields":{
                "hp":{"target":"hp","kind":"int"},
                "title":{"target":"title","kind":"string"},
                "armed":{"target":"armed","kind":"bool"},
                "velocity":{"target":"velocity","kind":"vec3"},
                "target":{"target":"target","kind":"node-ref"},
                "targets":{"target":"targets","kind":"array","element":{"target":"item","kind":"node-ref"}},
                "stats":{"target":"stats","kind":"object","objectType":"E2Stats"},
                "spawnPrefab":{"target":"spawnPrefab","kind":"asset-ref","assetClass":"cc.Prefab"}
            }},
            "E2Stats":{"classId":"E2Stats","fields":{"speed":{"target":"speed","kind":"float"}}}
        }
    }))?;
    registry.restrict_assets(["test-frame".to_owned(),"test-prefab".to_owned()].into_iter().collect());

    let mut base=Scene::new("Base");
    let child=base.create_node(base.root,"Caption",None).map_err(|e|e.to_string())?;
    let root=base.root;
    label(&mut base,child,"Base label");
    use cocos_editor_rs::domain::signals::{Action,Binding,PROPERTY,encode};
    let bindings=vec![
        Binding{id:"click-1".into(),enabled:true,target:Some(child),action:Action::LabelText,arg:Value::String("Signal first".into())},
        Binding{id:"click-2".into(),enabled:true,target:Some(child),action:Action::LabelText,arg:Value::String("Signal last".into())},
        Binding{id:"size".into(),enabled:true,target:Some(child),action:Action::LabelFontSize,arg:Value::Float(32.0)},
        Binding{id:"disabled".into(),enabled:false,target:Some(child),action:Action::LabelText,arg:Value::String("DO NOT RUN".into())},
        Binding{id:"missing".into(),enabled:false,target:None,action:Action::LabelText,arg:Value::String("DO NOT RUN".into())},
        Binding{id:"disable-button".into(),enabled:true,target:Some(root),action:Action::ButtonInteractable,arg:Value::Bool(false)},
    ];
    component(&mut base,root,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(120.,40.)))]);
    component(&mut base,root,"cc.Button",[("target",Value::Node(Some(child))),("interactable",Value::Bool(false)),(PROPERTY,encode(&bindings))]);
    let (root,nodes)=base.prefab_parts();
    let asset=PrefabAsset{kind:"prefab".into(),root,nodes};
    let mut overrides=VariantOverrides::default();
    overrides.nodes.insert(root.0,NodeOverride{name:Some("Variant".into()),scale:Some(Vec3::new(2.0,2.0,1.0)),..Default::default()});
    overrides.nodes.insert(child.0,NodeOverride{components:vec![ComponentOverride{
        key:ComponentKey{type_id:"cc.Label".into(),nth:0},enabled:None,
        props:BTreeMap::from([("string".into(),Value::String("Variant label".into()))])
    }],..Default::default()});
    let mut catalog=PrefabCatalog::default();
    catalog.insert(BASE.into(),PrefabFile::Prefab(asset))?;
    catalog.insert(VARIANT.into(),PrefabFile::Variant(PrefabVariant::new(&uuid_for_url(BASE),BASE,overrides)))?;
    let prefabs=catalog.resolve_all()?;
    write(out,"base.prefab",export_prefab(&prefabs[BASE],"Base",BASE,&registry,LinkPolicy::Reject)?)?;
    write(out,"variant.prefab",export_prefab(&prefabs[VARIANT],"Variant",VARIANT,&registry,LinkPolicy::Flatten)?)?;

    let mut scene=Scene::new("E2 Scene");
    let canvas=scene.create_node(scene.root,"Canvas",None).map_err(|e|e.to_string())?;
    let camera=scene.create_node(canvas,"Camera",None).map_err(|e|e.to_string())?;
    let actor=scene.create_node(canvas,"Actor",None).map_err(|e|e.to_string())?;
    let inactive=scene.create_node(canvas,"Inactive",None).map_err(|e|e.to_string())?;
    scene.node_mut(inactive).unwrap().active=false;
    scene.node_mut(actor).unwrap().position=Vec3::new(12.0,34.0,5.0);
    scene.node_mut(actor).unwrap().rotation=Vec3::new(30.0,45.0,60.0);
    scene.node_mut(actor).unwrap().scale=Vec3::new(2.0,3.0,1.0);
    component(&mut scene,canvas,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(640.0,480.0)))]);
    component(&mut scene,canvas,"cc.Canvas",[("cameraComponent",Value::Node(Some(camera))),("alignCanvasWithScreen",Value::Bool(false))]);
    component(&mut scene,camera,"cc.Camera",[("projection",Value::Enum(0)),("priority",Value::Int(7))]);
    component(&mut scene,actor,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(64.0,48.0)))]);
    component(&mut scene,actor,"cc.Sprite",[("spriteFrame",Value::Asset(Some("test-frame".into())))]);
    component(&mut scene,actor,"E2Probe",[
        ("hp",Value::Int(42)),("title",Value::String("probe".into())),("armed",Value::Bool(true)),
        ("velocity",Value::Vec3(Vec3::new(1.0,2.0,3.0))),("target",Value::Node(Some(inactive))),
        ("targets",Value::Array(vec![Value::Node(Some(camera)),Value::Node(Some(inactive))])),
        ("stats",Value::Object{type_id:"E2Stats".into(),fields:BTreeMap::from([("speed".into(),Value::Float(3.5))])}),
        ("spawnPrefab",Value::Asset(Some("test-prefab".into())))
    ]);
    let snapshot=scene.create_node(scene.root,"Nested snapshot",None).map_err(|e|e.to_string())?;
    scene.node_mut(snapshot).unwrap().prefab=Some(PrefabLink{asset:uuid_for_url(VARIANT),url:VARIANT.into(),file_id:root.0,root:true,file_components:Default::default(),outer_scopes:Default::default()});
    label(&mut scene,snapshot,"Instance override");
    write(out,"scene.scene",export_scene_with_policy(&scene,"db://assets/E2.scene",&registry,LinkPolicy::Flatten)?)?;
    let s6=s6_native_fixtures::generate(out)?;
    fs::write(manifest,serde_json::to_vec_pretty(&json!({
        "version":1,"generator":"rust-export-runtime-fixtures","scene":"scene.scene",
        "base":"base.prefab","variant":"variant.prefab","frameUuid":FRAME_UUID,"prefabUuid":PREFAB_UUID,"s6":s6
    }))?)?;
    println!("Generated runtime acceptance fixtures in {}",out.display());
    Ok(())
}

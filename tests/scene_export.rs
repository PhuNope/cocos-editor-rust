//! Phase 3.2: structural native exporter checks; actual Cocos deserialization is phase 3.4.
use std::collections::BTreeMap;
use cocos_editor_rs::domain::{Component,ComponentId,NodeId,Scene,Value,Vec2,Vec3};
use cocos_editor_rs::infrastructure::scene_export::{export_scene,registry::ProjectRegistry};
use serde_json::{Value as Json,json};

fn add(scene:&mut Scene,node:NodeId,kind:&str,props:impl IntoIterator<Item=(&'static str,Value)>) -> ComponentId {
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(node).unwrap().components.push(Component {
        id,type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect(),
    });
    id
}

fn record<'a>(table:&'a [Json],kind:&str)->&'a Json {
    table.iter().find(|r|r["__type__"]==kind).unwrap()
}
fn index(value:&Json)->usize { value["__id__"].as_u64().unwrap() as usize }

#[test]
fn graph_and_forward_component_ref_are_deterministic() {
    let mut scene=Scene::new("Native");
    let canvas=scene.create_node(scene.root,"Canvas",None).unwrap();
    let camera=scene.create_node(canvas,"Camera",None).unwrap();
    let child=scene.create_node(scene.root,"Second",None).unwrap();
    add(&mut scene,canvas,"cc.UITransform",[("contentSize",Value::Vec2(Vec2::new(640.0,480.0))),("anchorPoint",Value::Vec2(Vec2::new(0.5,0.5)))]);
    add(&mut scene,canvas,"cc.Canvas",[("cameraComponent",Value::Node(Some(camera))),("alignCanvasWithScreen",Value::Bool(true))]);
    add(&mut scene,camera,"cc.Camera",[("projection",Value::Enum(0))]);
    scene.node_mut(child).unwrap().active=false;
    let before=scene.clone();
    let table=export_scene(&scene,"db://assets/native.scene",&ProjectRegistry::default()).unwrap().table;
    assert_eq!(table,export_scene(&scene,"db://assets/native.scene",&ProjectRegistry::default()).unwrap().table);
    assert_eq!(before,scene);
    assert_eq!(table[0]["scene"],json!({"__id__":1}));
    let root=&table[1];
    let a=index(&root["_children"][0]); let b=index(&root["_children"][1]);
    assert_eq!(table[a]["_name"],"Canvas"); assert_eq!(table[b]["_active"],false);
    assert_eq!(table[a]["_parent"],json!({"__id__":1}));
    let canvas_component=record(&table,"cc.Canvas");
    let camera_index=index(&canvas_component["_cameraComponent"]);
    assert_eq!(table[camera_index]["__type__"],"cc.Camera");
    assert_eq!(table[index(&table[camera_index]["node"])]["_name"],"Camera");
    assert_eq!(record(&table,"cc.UITransform")["_contentSize"],json!({"__type__":"cc.Size","width":640.0,"height":480.0}));
    let globals=index(&root["_globals"]);
    assert_eq!(table[globals]["__type__"],"cc.SceneGlobals");
    assert_eq!(table[index(&table[globals]["ambient"])]["__type__"],"cc.AmbientInfo");
}

#[test]
fn hierarchy_duplicate_exports_forward_component_and_node_refs_to_each_copy(){
    use cocos_editor_rs::application::{EditorContext,Selection,profile::EditorProfile,hierarchy_edit::{HierarchyEditPlan,HierarchyOperation,HierarchyDestination}};
    use cocos_editor_rs::infrastructure::fs_repos::{FsSceneRepository,FsAssetRepository,ProjectPaths};
    let paths=ProjectPaths{root:std::env::temp_dir()};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),
        Box::new(FsAssetRepository{paths,types:Default::default(),max_entries:0}));
    let canvas=ctx.scene.create_node(ctx.scene.root,"Canvas",None).unwrap();
    let camera=ctx.scene.create_node(canvas,"Camera",None).unwrap();
    let marker=ctx.scene.create_node(ctx.scene.root,"Marker",None).unwrap();
    add(&mut ctx.scene,canvas,"cc.UITransform",[]);
    add(&mut ctx.scene,canvas,"cc.Canvas",[("cameraComponent",Value::Node(Some(camera)))]);
    add(&mut ctx.scene,camera,"cc.Camera",[("projection",Value::Enum(0))]);
    add(&mut ctx.scene,marker,"Health",[("targets",Value::Array(vec![Value::Node(Some(camera)),Value::Node(Some(marker))]))]);
    let registry:ProjectRegistry=serde_json::from_value(json!({"classes":{"Health":{"classId":"runtime-health","fields":{
        "targets":{"target":"targets","kind":"array","element":{"target":"item","kind":"node-ref"}}
    }}}})).unwrap();
    ctx.selection.set(Selection::Nodes(vec![marker,canvas]));
    HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Duplicate{copies:1}).unwrap().apply(&mut ctx).unwrap();
    let copied_canvas=ctx.scene.node(ctx.scene.root).unwrap().children[1];
    let copied_camera=ctx.scene.node(copied_canvas).unwrap().children[0];
    let copied_marker=ctx.scene.node(ctx.scene.root).unwrap().children[3];
    assert_eq!(ctx.scene.node(copied_marker).unwrap().components[0].props["targets"],
        Value::Array(vec![Value::Node(Some(copied_camera)),Value::Node(Some(copied_marker))]));
    // Reparent camera without changing its identity; exported Canvas component
    // reference must still point to the camera component on the copied node.
    ctx.selection.select_node(copied_camera);
    HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Reparent(HierarchyDestination{parent:copied_marker,index:0})).unwrap().apply(&mut ctx).unwrap();
    let table=export_scene(&ctx.scene,"db://assets/refs.scene",&registry).unwrap().table;
    let copied_canvas_component=table.iter().find(|record|record["__type__"]=="cc.Canvas"
        && table[index(&record["node"])]["_name"]=="Canvas-001").unwrap();
    let camera_component=&table[index(&copied_canvas_component["_cameraComponent"])];
    let camera_node=&table[index(&camera_component["node"])];
    assert_eq!(camera_component["__type__"],"cc.Camera");
    assert_eq!(table[index(&camera_node["_parent"])]["_name"],"Marker-001");
    let script=table.iter().find(|record|record["__type__"]=="runtime-health"
        &&table[index(&record["node"])]["_name"]=="Marker-001").unwrap();
    assert_eq!(script["targets"][0],camera_component["node"]);
    assert_eq!(script["targets"][1],script["node"]);
    ctx.undo();
    assert_eq!(ctx.scene.node(copied_camera).unwrap().parent,Some(copied_canvas));
    ctx.redo();
    assert_eq!(ctx.scene.node(copied_camera).unwrap().parent,Some(copied_marker));
}

#[test]
fn mixed_euler_and_widget_flags() {
    let mut scene=Scene::new("Rotation");
    let n=scene.create_node(scene.root,"Rotated",None).unwrap();
    scene.node_mut(n).unwrap().rotation=Vec3::new(30.0,45.0,60.0);
    add(&mut scene,n,"cc.Widget",[("isAlignTop",Value::Bool(true)),("isAlignBottom",Value::Bool(true)),("isAlignLeft",Value::Bool(true)),("isAlignRight",Value::Bool(true))]);
    let out=export_scene(&scene,"test",&ProjectRegistry::default()).unwrap();
    let q=&record(&out.table,"cc.Node")["_lrot"];
    // Cocos Quat.fromEuler(30,45,60), YZX convention.
    for (key,expected) in [("x",0.3919038373291199),("y",0.43967973954090955),("z",0.3604234056503559),("w",0.7233174113647118)] {
        assert!((q[key].as_f64().unwrap()-expected).abs()<1e-12,"{key}");
    }
    assert_eq!(record(&out.table,"cc.Widget")["_alignFlags"],45);
}

#[test]
fn explicit_registry_resolves_sprite_script_and_nested_values() {
    let mut scene=Scene::new("Refs");
    let node=scene.create_node(scene.root,"Sprite",None).unwrap();
    add(&mut scene,node,"cc.Sprite",[("spriteFrame",Value::Asset(Some("editor-uuid".into())))]);
    add(&mut scene,node,"Health",[
        ("hp",Value::Int(42)),
        ("stats",Value::Object{type_id:"Stats".into(),fields:BTreeMap::from([("speed".into(),Value::Float(3.5))])}),
        ("targets",Value::Array(vec![Value::Node(Some(node))]))
    ]);
    let mut registry:ProjectRegistry=serde_json::from_value(json!({
        "assets":{"editor-uuid":{"runtimeUuid":"57520716-48c8-4a19-8acf-41c9f8777fb0@f9941","assetClass":"cc.SpriteFrame"}},
        "classes":{
            "Health":{"classId":"runtime-health","fields":{
                "hp":{"target":"hp","kind":"int"},
                "stats":{"target":"stats","kind":"object","objectType":"Stats"},
                "targets":{"target":"targets","kind":"array","element":{"target":"item","kind":"node-ref"}}
            }},
            "Stats":{"classId":"runtime-stats","fields":{"speed":{"target":"speed","kind":"float"}}}
        }
    })).unwrap();
    assert!(export_scene(&scene,"test",&registry).unwrap_err().message.contains("unresolved runtime"));
    registry.restrict_assets(["editor-uuid".to_owned()].into_iter().collect());
    let out=export_scene(&scene,"test",&registry).unwrap();
    assert_eq!(record(&out.table,"cc.Sprite")["_spriteFrame"]["__uuid__"],"57520716-48c8-4a19-8acf-41c9f8777fb0@f9941");
    let script=record(&out.table,"runtime-health");
    assert_eq!(script["hp"],42);
    assert_eq!(script["stats"],json!({"__type__":"runtime-stats","speed":3.5}));
    assert_eq!(script["targets"][0],script["node"]);
}

#[test]
fn invalid_graph_and_nonfinite_values_are_rejected() {
    let mut scene=Scene::new("Bad");
    let n=scene.create_node(scene.root,"N",None).unwrap();
    scene.node_mut(n).unwrap().children.push(n);
    assert!(export_scene(&scene,"test",&ProjectRegistry::default()).is_err());
    scene.node_mut(n).unwrap().children.clear();
    scene.node_mut(n).unwrap().position.x=f64::NAN;
    assert!(export_scene(&scene,"test",&ProjectRegistry::default()).unwrap_err().message.contains("non-finite"));
}

#[test]
fn unsupported_fields_and_missing_class_are_diagnostic() {
    let mut scene=Scene::new("Bad");
    let n=scene.create_node(scene.root,"N",None).unwrap();
    add(&mut scene,n,"cc.Graphics",[]);
    assert!(export_scene(&scene,"test",&ProjectRegistry::default()).unwrap_err().message.contains("unsupported built-in"));
    scene.node_mut(n).unwrap().components.clear();
    add(&mut scene,n,"Unregistered",[]);
    assert!(export_scene(&scene,"test",&ProjectRegistry::default()).unwrap_err().message.contains("unregistered script"));
    scene.node_mut(n).unwrap().components.clear();
    add(&mut scene,n,"cc.Label",[("unknown",Value::Int(1))]);
    let error=export_scene(&scene,"test",&ProjectRegistry::default()).unwrap_err();
    assert!(error.path.ends_with(".unknown"));
}

#[test]
fn opt_in_build_keeps_legacy_preview_and_previous_output_on_preflight_error() {
    use cocos_editor_rs::application::build::{BuildInput,BuildOptions,Builder};
    use cocos_editor_rs::infrastructure::{build::FsBuilder,fs_repos::ProjectPaths};
    let root=std::env::temp_dir().join(format!("cocos-native-export-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("assets")).unwrap();
    let builder=FsBuilder{paths:ProjectPaths{root:root.clone()}};
    let mut scene=Scene::new("Build");
    let n=scene.create_node(scene.root,"N",None).unwrap();
    fn input(scene:&Scene)->BuildInput<'_> { BuildInput{project_name:"Test".into(),scene,scene_url:None,design:(640.0,480.0),interfaces:Default::default(),implementations:Default::default()} }
    let opts=BuildOptions{native_scene:true,..Default::default()};
    let report=builder.build(&input(&scene),&opts).unwrap();
    let native=report.native_scene.unwrap();
    assert!(native.is_file());
    assert!(report.out_dir.join("scenes/current.scene.json").is_file());
    add(&mut scene,n,"cc.Graphics",[]);
    assert!(builder.build(&input(&scene),&opts).is_err());
    assert!(native.is_file(),"previous native artifact survives failed preflight");
    let preview=builder.build(&input(&scene),&BuildOptions{preview:true,..opts}).unwrap();
    assert!(preview.native_scene.is_none());
    assert!(preview.out_dir.join("scenes/current.scene.json").is_file());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn physics_web_export_verifies_package_and_preserves_previous_output() {
    use cocos_editor_rs::application::build::{BuildInput,BuildOptions,Builder};
    use cocos_editor_rs::infrastructure::{build::FsBuilder,fs_repos::ProjectPaths};
    use sha2::{Digest,Sha256};
    use std::fs;
    let root=std::env::temp_dir().join(format!("cocos-physics-export-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let package=root.join("settings/physics-package");
    fs::create_dir_all(&package).unwrap();fs::create_dir_all(root.join("assets")).unwrap();
    let sha=|bytes:&[u8]|format!("{:x}",Sha256::digest(bytes));
    // Structural fixture only: not a real Emscripten solver or runnable player.
    let files:[(&str,&[u8]);3]=[("cocos-box2d-wasm-host.mjs",b"export default async()=>({});"),
        ("cocos-box2d-wasm-host.wasm",b"\0asm\x01\0\0\0"),("LICENSE.box2d",b"fixture license")];
    let inventory:Vec<_>=files.iter().map(|(name,bytes)|{
        fs::write(package.join(name),bytes).unwrap();
        json!({"path":name,"bytes":bytes.len(),"sha256":sha(bytes)})
    }).collect();
    let manifest=serde_json::to_vec(&json!({"version":1,"backend":"box2d-v3","solverVersion":"3.2.0","abiVersion":1,
        "target":"wasm32-scalar-single-thread","toolchain":"emscripten-4.0.10","sourceCommit":"a".repeat(40),
        "sourceInventorySha256":"b".repeat(64),"initialMemoryBytes":16777216,"maximumMemoryBytes":268435456,"files":inventory})).unwrap();
    fs::write(package.join("manifest.json"),&manifest).unwrap();
    let settings=json!({"expectedManifestSha256":sha(&manifest),"capacity":48,"solverSubsteps":4,"collisionMatrix":{"0":1,"31":0}});
    fs::write(root.join("settings/physics-web.json"),serde_json::to_vec(&settings).unwrap()).unwrap();
    let builder=FsBuilder{paths:ProjectPaths{root:root.clone()}};
    let scene=Scene::new("Physics");
    let input=BuildInput{project_name:"Physics".into(),scene:&scene,scene_url:None,design:(640.0,480.0),
        interfaces:Default::default(),implementations:Default::default()};
    let opts=BuildOptions{native_scene:true,..Default::default()};
    assert!(builder.build(&input,&BuildOptions::default()).is_err());
    assert!(builder.build(&input,&BuildOptions{preview:true,..opts.clone()}).is_err());
    let report=builder.build(&input,&opts).unwrap();
    let out=&report.out_dir;
    let bootstrap=fs::read_to_string(out.join("physics-player-bootstrap.mjs")).unwrap();
    assert!(bootstrap.contains("installBox2DWasmStartup")&&bootstrap.contains(&sha(&manifest)));
    assert_eq!(fs::read(out.join("physics/manifest.json")).unwrap(),manifest);
    for (name,bytes) in files {assert_eq!(fs::read(out.join("physics").join(name)).unwrap(),bytes);}
    let exported:Json=serde_json::from_slice(&fs::read(out.join("physics-settings.json")).unwrap()).unwrap();
    assert_eq!(exported["physics"]["backend2D"],"cocos.box2d-v3-components");
    assert_eq!(exported["physics"]["box2DWasm"]["capacity"],48);
    assert_eq!(exported["physics"]["collisionMatrix"].as_object().unwrap().len(),32);
    assert_eq!(exported["physics"]["collisionMatrix"]["0"],1);
    assert_eq!(exported["physics"]["collisionMatrix"]["31"],0);
    assert!(bootstrap.contains("collisionMatrix"));
    assert!(report.warnings.iter().any(|w|w.contains("runtime not qualified")));
    let mut incompatible=scene.clone();
    let node=incompatible.create_node(incompatible.root,"UnknownCategory",None).unwrap();
    add(&mut incompatible,node,"cc.RigidBody2D",[("group",Value::Int(4))]);
    let incompatible_input=BuildInput{project_name:"Physics".into(),scene:&incompatible,scene_url:None,design:(640.0,480.0),
        interfaces:Default::default(),implementations:Default::default()};
    assert!(builder.build(&incompatible_input,&opts).unwrap_err().contains("collisionMatrix[2]"));
    assert_eq!(fs::read_to_string(out.join("physics-player-bootstrap.mjs")).unwrap(),bootstrap);
    let mut unsupported=scene.clone();
    let node=unsupported.create_node(unsupported.root,"Animated",None).unwrap();
    add(&mut unsupported,node,"cc.RigidBody2D",[("type",Value::Enum(3))]);
    let bad_input=BuildInput{scene:&unsupported,..input};
    assert!(builder.build(&bad_input,&opts).unwrap_err().contains("Animated"));
    assert_eq!(fs::read_to_string(out.join("physics-player-bootstrap.mjs")).unwrap(),bootstrap);
    let input=BuildInput{project_name:"Physics".into(),scene:&scene,scene_url:None,design:(640.0,480.0),
        interfaces:Default::default(),implementations:Default::default()};
    fs::write(package.join("cocos-box2d-wasm-host.mjs"),b"tampered").unwrap();
    assert!(builder.build(&input,&opts).is_err());
    assert_eq!(fs::read_to_string(out.join("physics-player-bootstrap.mjs")).unwrap(),bootstrap);
    fs::remove_file(root.join("settings/physics-web.json")).unwrap();
    let legacy=builder.build(&input,&opts).unwrap();
    assert!(!legacy.out_dir.join("physics").exists());
    assert!(!legacy.out_dir.join("physics-player-bootstrap.mjs").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn physics_component_fields_and_forward_body_reference_are_serialized() {
    let mut scene=Scene::new("Physics");
    let mover=scene.create_node(scene.root,"Mover",None).unwrap();
    let anchor=scene.create_node(scene.root,"Anchor",None).unwrap();
    add(&mut scene,mover,"cc.RigidBody2D",[("type",Value::Enum(2)),("linearVelocity",Value::Vec2(Vec2::new(0.5,-0.25)))]);
    add(&mut scene,mover,"cc.CircleCollider2D",[("radius",Value::Float(8.0)),("density",Value::Float(2.0))]);
    add(&mut scene,mover,"cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(12.0,24.0)))]);
    add(&mut scene,mover,"cc.SpringJoint2D",[("connectedBody",Value::Node(Some(anchor))),("frequency",Value::Float(4.0)),("autoCalcDistance",Value::Bool(false))]);
    add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0))]);
    let table=export_scene(&scene,"physics",&ProjectRegistry::default()).unwrap().table;
    let joint=record(&table,"cc.SpringJoint2D");
    let body=&table[index(&joint["connectedBody"])];
    assert_eq!(body["__type__"],"cc.RigidBody2D");
    assert_eq!(body["_type"],0);
    assert_eq!(table[index(&body["node"])]["_name"],"Anchor");
    assert_eq!(record(&table,"cc.BoxCollider2D")["_size"],json!({"__type__":"cc.Size","width":12.0,"height":24.0}));
    assert_eq!(record(&table,"cc.CircleCollider2D")["_radius"],8.0);
    scene.node_mut(anchor).unwrap().components.clear();
    assert!(export_scene(&scene,"physics",&ProjectRegistry::default()).unwrap_err().message.contains("no cc.RigidBody2D"));
}

#[test]
fn all_joint_schema_defaults_roundtrip_to_native_fields_and_component_refs() {
    use cocos_editor_rs::domain::schema::ComponentSchema;
    let package:Json=serde_json::from_str(include_str!("../data/builtin/package.json")).unwrap();
    let mapping:Json=serde_json::from_str(include_str!("../data/export/physics2d-mapping.json")).unwrap();
    let fixture:Vec<Json>=serde_json::from_str(include_str!("fixtures/physics/physics.scene")).unwrap();
    let mut scene=Scene::new("AllJointSchemas");
    let mover=scene.create_node(scene.root,"Mover",None).unwrap();
    let anchor=scene.create_node(scene.root,"Anchor",None).unwrap();
    add(&mut scene,mover,"cc.RigidBody2D",[("type",Value::Enum(2))]);
    add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0))]);
    let mut count=0;
    for entry in package["contributions"]["components"].as_array().unwrap() {
        let id=entry["id"].as_str().unwrap();
        if !id.ends_with("Joint2D") {continue;}
        let schema:ComponentSchema=serde_json::from_value(entry.clone()).unwrap();
        let mut props=schema.default_props();
        props.insert("connectedBody".into(),Value::Node(Some(anchor)));
        let id=ComponentId(scene.alloc_id());
        scene.node_mut(mover).unwrap().components.push(Component{id,type_id:schema.id,enabled:true,props});
        count+=1;
    }
    assert_eq!(count,8);
    let out=export_scene(&scene,"joint-schema",&ProjectRegistry::default()).unwrap();
    for (class,fields) in mapping["components"].as_object().unwrap() {
        if !class.ends_with("Joint2D") {continue;}
        let actual=record(&out.table,class);
        let expected=record(&fixture,class);
        for rule in fields.as_object().unwrap().values() {
            let field=rule["target"].as_str().unwrap();
            if field=="connectedBody" {
                let body=&out.table[index(&actual[field])];
                assert_eq!(body["__type__"],"cc.RigidBody2D");
                assert_eq!(out.table[index(&body["node"])]["_name"],"Anchor");
            } else {
                // JSON represents float defaults such as 5.0 and 5 with
                // different number variants; compare scalar numeric values.
                if let (Some(a),Some(b))=(actual[field].as_f64(),expected[field].as_f64()) {
                    assert_eq!(a,b,"{class}.{field}");
                } else if actual[field]["__type__"]=="cc.Vec2" {
                    for axis in ["x","y"] {assert_eq!(actual[field][axis].as_f64(),expected[field][axis].as_f64(),"{class}.{field}.{axis}");}
                } else {assert_eq!(actual[field],expected[field],"{class}.{field}");}
            }
        }
    }
    assert!(record(&out.table,"cc.MouseJoint2D").get("_target").is_none());
}

#[test]
fn gd6b_shape_arrays_roundtrip_and_unqualified_builtin_export_is_rejected(){
    let mut scene=Scene::new("Shape Authoring");
    let node=scene.create_node(scene.root,"Spline",None).unwrap();
    let points=Value::Array(vec![Value::Vec3(Vec3::new(1.,2.,3.)),Value::Vec3(Vec3::new(4.,5.,6.))]);
    add(&mut scene,node,"game.Path", [("points",points.clone())]);
    let reopened:Scene=serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();
    assert_eq!(reopened,scene);
    let registry:ProjectRegistry=serde_json::from_value(json!({"classes":{"game.Path":{"classId":"path-runtime","fields":{
        "points":{"target":"points","kind":"array","element":{"target":"item","kind":"vec3"}}
    }}}})).unwrap();
    let table=export_scene(&reopened,"db://assets/path.scene",&registry).unwrap().table;
    assert_eq!(record(&table,"path-runtime")["points"],json!([{"__type__":"cc.Vec3","x":1.,"y":2.,"z":3.},{"__type__":"cc.Vec3","x":4.,"y":5.,"z":6.}]));
    for class in ["cc.Line","cc.PolygonCollider2D"]{
        let mut unsupported=scene.clone();add(&mut unsupported,node,class,[]);
        assert!(export_scene(&unsupported,"db://assets/path.scene",&registry).unwrap_err().message.contains("unsupported built-in"));
    }
}

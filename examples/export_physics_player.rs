//! Exercise the production Rust staged Web exporter with an actual Engine
//! solver package. The expected digest is supplied by the trusted packager.
use std::{error::Error, fs, path::PathBuf};
use cocos_editor_rs::application::build::{BuildInput, BuildOptions, Builder};
use cocos_editor_rs::domain::{Scene, Component, ComponentId, NodeId, Value, Vec2, Vec3};
use cocos_editor_rs::infrastructure::{build::FsBuilder, fs_repos::ProjectPaths};
use serde_json::json;
use cocos_editor_rs::domain::prefab::PrefabAsset;

fn add(scene:&mut Scene,node:NodeId,kind:&str,props:impl IntoIterator<Item=(&'static str,Value)>) {
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(node).expect("fixture node").components.push(Component{
        id,type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()
    });
}

fn joint_prefab() -> Result<PrefabAsset, String> {
    let mut scene=Scene::new("AllJoints");
    let root=scene.root;
    let anchor=scene.create_node(root,"Anchor",None).map_err(|e|e.to_string())?;
    add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0))]);
    let specs: [(&str, Vec<(&str,Value)>);7]=[
        ("Distance",vec![("autoCalcDistance",Value::Bool(false)),("maxLength",Value::Float(64.0))]),
        ("Spring",vec![("autoCalcDistance",Value::Bool(false)),("distance",Value::Float(64.0)),
            ("frequency",Value::Float(4.0)),("dampingRatio",Value::Float(0.6))]),
        ("Fixed",vec![("frequency",Value::Float(3.0)),("dampingRatio",Value::Float(0.4))]),
        ("Hinge",vec![("enableLimit",Value::Bool(true)),("lowerAngle",Value::Float(-30.0)),("upperAngle",Value::Float(45.0)),
            ("enableMotor",Value::Bool(true)),("motorSpeed",Value::Float(90.0)),("maxMotorTorque",Value::Float(7.0))]),
        ("Slider",vec![("autoCalcAngle",Value::Bool(false)),("angle",Value::Float(0.0)),("enableLimit",Value::Bool(true)),
            ("lowerLimit",Value::Float(-32.0)),("upperLimit",Value::Float(64.0)),("enableMotor",Value::Bool(true)),
            ("motorSpeed",Value::Float(1.5)),("maxMotorForce",Value::Float(12.0))]),
        ("Wheel",vec![("angle",Value::Float(90.0)),("enableMotor",Value::Bool(true)),("motorSpeed",Value::Float(60.0)),
            ("maxMotorTorque",Value::Float(9.0)),("frequency",Value::Float(6.0)),("dampingRatio",Value::Float(0.5))]),
        ("Relative",vec![("autoCalcOffset",Value::Bool(false)),("linearOffset",Value::Vec2(Vec2::new(-64.0,-576.0))),
            ("angularOffset",Value::Float(15.0)),("maxForce",Value::Float(40.0)),("maxTorque",Value::Float(8.0)),
            ("correctionFactor",Value::Float(0.5))]),
    ];
    for (i,(name,mut props)) in specs.into_iter().enumerate() {
        let node=scene.create_node(root,name,None).map_err(|e|e.to_string())?;
        let y=(i as f64)*96.0;
        scene.node_mut(node).ok_or("Missing joint node")?.position=Vec3::new(64.0,y,0.0);
        add(&mut scene,node,"cc.RigidBody2D",[("type",Value::Enum(2)),("gravityScale",Value::Float(0.0))]);
        add(&mut scene,node,"cc.CircleCollider2D",[("radius",Value::Float(8.0))]);
        props.push(("connectedBody",Value::Node(Some(anchor))));
        props.push(("connectedAnchor",Value::Vec2(Vec2::new(if i<2 {0.0}else{64.0},y))));
        add(&mut scene,node,&format!("cc.{name}Joint2D"),props);
    }
    let mouse=scene.create_node(root,"Mouse",None).map_err(|e|e.to_string())?;
    add(&mut scene,mouse,"cc.MouseJoint2D",[("frequency",Value::Float(7.0)),("dampingRatio",Value::Float(0.45)),
        ("maxForce",Value::Float(20.0))]);
    // The fixture uses authored IDs directly, as a plain prefab file.
    // No subtree clone or reference rewrite outside the production exporter.
    let (root,nodes)=scene.prefab_parts();
    Ok(PrefabAsset{kind:"prefab".into(),root,nodes})
}

// Two overlapping pairs, separated spatially. Only the inherited high-bit
// category is allowed to contact group 2; explicit group 4 overrides it.
fn collision_prefab() -> Result<PrefabAsset,String> {
    let mut scene=Scene::new("CollisionPairs");
    let root=scene.root;
    for (name,x,override_group) in [("Allowed",0.0,1),("Blocked",256.0,4)] {
        let anchor=scene.create_node(root,&format!("{name}Anchor"),None).map_err(|e|e.to_string())?;
        let mover=scene.create_node(root,&format!("{name}Mover"),None).map_err(|e|e.to_string())?;
        scene.node_mut(anchor).ok_or("Missing anchor")?.position=Vec3::new(x,0.0,0.0);
        scene.node_mut(mover).ok_or("Missing mover")?.position=Vec3::new(x+12.0,0.0,0.0);
        add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0)),("group",Value::Int(2)),("enabledContactListener",Value::Bool(true))]);
        add(&mut scene,anchor,"cc.CircleCollider2D",[("radius",Value::Float(8.0))]);
        add(&mut scene,mover,"cc.RigidBody2D",[("type",Value::Enum(2)),("group",Value::Int(-2147483648)),
            ("gravityScale",Value::Float(0.0)),("enabledContactListener",Value::Bool(true))]);
        add(&mut scene,mover,"cc.CircleCollider2D",[("radius",Value::Float(8.0)),("group",Value::Int(override_group))]);
    }
    let (root,nodes)=scene.prefab_parts();
    Ok(PrefabAsset{kind:"prefab".into(),root,nodes})
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("usage: export_physics_player <new-project-dir> <engine-package-dir> <trusted-manifest-sha256>".into());
    }
    let root = PathBuf::from(&args[0]);
    let package = PathBuf::from(&args[1]);
    let digest = args[2].to_str().ok_or("Invalid manifest digest encoding")?;
    // Never overwrite an existing project or accept a self-derived trust root.
    fs::create_dir(&root)?;
    fs::create_dir(root.join("assets"))?;
    let input_package = root.join("settings/physics-package");
    fs::create_dir_all(&input_package)?;
    for entry in fs::read_dir(package)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            return Err("Expected plain package file".into());
        }
        fs::copy(entry.path(), input_package.join(entry.file_name()))?;
    }
    fs::write(root.join("settings/physics-web.json"), serde_json::to_vec_pretty(&json!({
        "expectedManifestSha256": digest, "capacity": 48, "solverSubsteps": 4, "timeoutMs": 30000,
        "collisionMatrix":{"0":1,"1":-2147483648i64,"2":0,"31":2}
    }))?)?;
    let mut scene = Scene::new("PhysicsPlayerExport");
    let anchor = scene.create_node(scene.root,"Anchor",None).map_err(|e| e.to_string())?;
    let mover = scene.create_node(scene.root,"Mover",None).map_err(|e| e.to_string())?;
    scene.node_mut(mover).ok_or("Missing mover")?.position=Vec3::new(64.0,0.0,0.0);
    add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0))]);
    add(&mut scene,anchor,"cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(12.0,24.0))),
        ("density",Value::Float(1.5)),("friction",Value::Float(0.3)),("restitution",Value::Float(0.2))]);
    add(&mut scene,mover,"cc.RigidBody2D",[("type",Value::Enum(2)),("gravityScale",Value::Float(0.0)),
        ("linearDamping",Value::Float(0.25)),("linearVelocity",Value::Vec2(Vec2::new(0.5,-0.25))),("enabledContactListener",Value::Bool(true))]);
    add(&mut scene,mover,"cc.CircleCollider2D",[("radius",Value::Float(8.0)),("density",Value::Float(2.0)),
        ("friction",Value::Float(0.4)),("restitution",Value::Float(0.1)),("offset",Value::Vec2(Vec2::new(2.0,0.0)))]);
    add(&mut scene,mover,"cc.SpringJoint2D",[("connectedBody",Value::Node(Some(anchor))),("autoCalcDistance",Value::Bool(false)),
        ("distance",Value::Float(64.0)),("frequency",Value::Float(4.0)),("dampingRatio",Value::Float(0.6))]);
    fs::write(root.join("assets/AllJoints.prefab"),joint_prefab()?.to_json())?;
    fs::write(root.join("assets/CollisionPairs.prefab"),collision_prefab()?.to_json())?;
    let builder = FsBuilder { paths: ProjectPaths { root } };
    let report = builder.build(&BuildInput {
        project_name: "PhysicsPlayerExport".into(), scene: &scene, scene_url: None,
        design: (640.0, 480.0), interfaces: Default::default(), implementations: Default::default(),
    }, &BuildOptions { native_scene: true, native_prefabs: true, ..Default::default() })?;
    if !report.out_dir.join("physics-player-bootstrap.mjs").is_file()
        || !report.out_dir.join("physics-settings.json").is_file()
        || !report.out_dir.join("physics/manifest.json").is_file()
        || !report.out_dir.join("scenes/current.cocos.scene").is_file()
        || !report.out_dir.join("native-prefabs/AllJoints.prefab").is_file()
        || !report.out_dir.join("native-prefabs/CollisionPairs.prefab").is_file() {
        return Err("Incomplete physics player export".into());
    }
    println!("{}", report.out_dir.display());
    Ok(())
}

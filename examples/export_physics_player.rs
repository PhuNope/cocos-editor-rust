//! Exercise the production Rust staged Web exporter with an actual Engine
//! solver package. The expected digest is supplied by the trusted packager.
use std::{error::Error, fs, path::PathBuf};
use cocos_editor_rs::application::build::{BuildInput, BuildOptions, Builder};
use cocos_editor_rs::domain::{Scene, Component, ComponentId, NodeId, Value, Vec2, Vec3};
use cocos_editor_rs::infrastructure::{build::FsBuilder, fs_repos::ProjectPaths};
use serde_json::json;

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
        "expectedManifestSha256": digest, "capacity": 48, "solverSubsteps": 4, "timeoutMs": 30000
    }))?)?;
    let mut scene = Scene::new("PhysicsPlayerExport");
    let anchor = scene.create_node(scene.root,"Anchor",None).map_err(|e| e.to_string())?;
    let mover = scene.create_node(scene.root,"Mover",None).map_err(|e| e.to_string())?;
    scene.node_mut(mover).ok_or("Missing mover")?.position=Vec3::new(64.0,0.0,0.0);
    fn add(scene:&mut Scene,node:NodeId,kind:&str,props:impl IntoIterator<Item=(&'static str,Value)>) {
        let id=ComponentId(scene.alloc_id());
        scene.node_mut(node).expect("fixture node").components.push(Component{
            id,type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()
        });
    }
    add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0))]);
    add(&mut scene,anchor,"cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(12.0,24.0))),
        ("density",Value::Float(1.5)),("friction",Value::Float(0.3)),("restitution",Value::Float(0.2))]);
    add(&mut scene,mover,"cc.RigidBody2D",[("type",Value::Enum(2)),("gravityScale",Value::Float(0.0)),
        ("linearDamping",Value::Float(0.25)),("linearVelocity",Value::Vec2(Vec2::new(0.5,-0.25))),("enabledContactListener",Value::Bool(true))]);
    add(&mut scene,mover,"cc.CircleCollider2D",[("radius",Value::Float(8.0)),("density",Value::Float(2.0)),
        ("friction",Value::Float(0.4)),("restitution",Value::Float(0.1)),("offset",Value::Vec2(Vec2::new(2.0,0.0)))]);
    add(&mut scene,mover,"cc.SpringJoint2D",[("connectedBody",Value::Node(Some(anchor))),("autoCalcDistance",Value::Bool(false)),
        ("distance",Value::Float(64.0)),("frequency",Value::Float(4.0)),("dampingRatio",Value::Float(0.6))]);
    let builder = FsBuilder { paths: ProjectPaths { root } };
    let report = builder.build(&BuildInput {
        project_name: "PhysicsPlayerExport".into(), scene: &scene, scene_url: None,
        design: (640.0, 480.0), interfaces: Default::default(), implementations: Default::default(),
    }, &BuildOptions { native_scene: true, ..Default::default() })?;
    if !report.out_dir.join("physics-player-bootstrap.mjs").is_file()
        || !report.out_dir.join("physics-settings.json").is_file()
        || !report.out_dir.join("physics/manifest.json").is_file()
        || !report.out_dir.join("scenes/current.cocos.scene").is_file() {
        return Err("Incomplete physics player export".into());
    }
    println!("{}", report.out_dir.display());
    Ok(())
}

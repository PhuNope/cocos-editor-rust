//! End-to-end: data-driven extensions, templates, message actions and undo, without a window.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use cocos_editor_rs::application::messages::{MessageRouter, register_builtin};
use cocos_editor_rs::application::ports::{AssetRepository, SceneRepository};
use cocos_editor_rs::application::profile::EditorProfile;
use cocos_editor_rs::application::EditorContext;
use cocos_editor_rs::domain::asset::AssetInfo;
use cocos_editor_rs::domain::{Scene, Value};
use cocos_editor_rs::extension::data_driven::DataExtension;
use cocos_editor_rs::extension::registry::{EditorExtension, Registries, activate_all};
use cocos_editor_rs::infrastructure::loader::BUILTIN_MANIFEST;
use cocos_editor_rs::infrastructure::manifest::{ExtensionManifest, LoadedManifest};

#[derive(Default, Clone)]
struct MemScenes(Rc<RefCell<BTreeMap<String, String>>>);

impl SceneRepository for MemScenes {
    fn load(&self, url: &str) -> Result<Scene, String> {
        let t = self.0.borrow().get(url).cloned().ok_or("missing")?;
        serde_json::from_str(&t).map_err(|e| e.to_string())
    }
    fn save(&self, url: &str, scene: &Scene) -> Result<(), String> {
        self.0.borrow_mut().insert(url.into(), serde_json::to_string(scene).unwrap());
        Ok(())
    }
    fn save_new(&self, url:&str, scene:&Scene)->Result<(),String> {
        let mut rows=self.0.borrow_mut();
        if rows.contains_key(url) {return Err("exists".into());}
        rows.insert(url.into(),serde_json::to_string(scene).unwrap());
        Ok(())
    }
}

struct NoAssets;
impl AssetRepository for NoAssets {
    fn scan(&self) -> Result<Vec<AssetInfo>, String> {
        Ok(Vec::new())
    }
    fn create_folder(&self, _: &str, _: &str) -> Result<String, String> {
        Err("read-only".into())
    }
    fn create_file(&self, _: &str, _: &str, _: &[u8]) -> Result<String, String> {
        Err("read-only".into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Err("read-only".into())
    }
    fn rename(&self, _: &str, _: &str) -> Result<String, String> {
        Err("read-only".into())
    }
    fn read_text(&self, _: &str) -> Result<String, String> {
        Err("read-only".into())
    }
    fn write_text(&self, _: &str, _: &str) -> Result<(), String> {
        Err("read-only".into())
    }
    fn root_label(&self) -> String {
        "memory".into()
    }
    fn absolute_path(&self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
}

fn manifest(text: &str) -> LoadedManifest {
    LoadedManifest { manifest: serde_json::from_str::<ExtensionManifest>(text).expect("valid manifest"), origin: "test".into(), builtin: false }
}

fn editor(scenes: MemScenes) -> (EditorContext, MessageRouter, Registries) {
    let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(scenes), Box::new(NoAssets));
    let mut router = MessageRouter::default();
    register_builtin(&mut router);
    let mut reg = Registries::default();
    let sample = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/extensions/enemy-editor/package.json")).unwrap();
    let exts: Vec<Box<dyn EditorExtension>> =
        vec![Box::new(DataExtension { loaded: manifest(BUILTIN_MANIFEST) }), Box::new(DataExtension { loaded: manifest(&sample) })];
    activate_all(&exts, &mut reg, &mut router, &mut ctx);
    (ctx, router, reg)
}

#[test]
fn json_extension_drives_components_actions_and_undo() {
    let (mut ctx, router, reg) = editor(MemScenes::default());
    assert!(ctx.schemas.get("game.Enemy").is_some(), "component from JSON");
    assert!(reg.editors_for("game.Enemy").len() == 1, "custom inspector from JSON");
    assert!(reg.panel("enemy-editor").is_some(), "simple-json panel");

    // The template needs a Canvas: one is created, and the enemy goes inside it.
    ctx.post("enemy.create", serde_json::Value::Null);
    router.pump(&mut ctx);
    let enemy = ctx.selection.nodes()[0];
    let node = ctx.scene.node(enemy).unwrap();
    let parent = ctx.scene.node(node.parent.unwrap()).unwrap();
    assert!(parent.component("cc.Canvas").is_some());
    assert!(node.component("cc.UITransform").is_some(), "required component added");
    let hp = |c: &EditorContext| c.scene.node(enemy).unwrap().component("game.Enemy").unwrap().get("hp").cloned();
    assert_eq!(hp(&ctx), Some(Value::Int(100)));

    ctx.post("enemy.damage", serde_json::Value::Null);
    ctx.post("enemy.damage", serde_json::Value::Null);
    router.pump(&mut ctx);
    assert_eq!(hp(&ctx), Some(Value::Int(80)));

    ctx.undo();
    assert_eq!(hp(&ctx), Some(Value::Int(90)));
    ctx.post("enemy.heal", serde_json::Value::Null);
    router.pump(&mut ctx);
    assert_eq!(hp(&ctx), Some(Value::Int(100)));

    // Store actions.
    ctx.post("enemy.next-wave", serde_json::Value::Null);
    router.pump(&mut ctx);
    assert_eq!(ctx.store_get("wave").as_f64(), Some(2.0));
}

#[test]
fn hierarchy_batch_duplicate_remaps_cross_root_nested_and_external_references(){
    use cocos_editor_rs::application::hierarchy_edit::{HierarchyEditPlan,HierarchyOperation};
    use cocos_editor_rs::domain::{NodeId,Component,ComponentId};
    let (mut ctx,router,_)=editor(MemScenes::default());
    let root=ctx.scene.root;
    let p=ctx.scene.create_node(root,"P",None).unwrap();
    let q=ctx.scene.create_node(root,"Q",None).unwrap();
    let a=ctx.scene.create_node(p,"Item",None).unwrap();
    let ac=ctx.scene.create_node(a,"Child",None).unwrap();
    let b=ctx.scene.create_node(q,"Item",None).unwrap();
    let outside=ctx.scene.create_node(root,"Outside",None).unwrap();
    let c=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(a).unwrap().components.push(Component{id:c,type_id:"game.Reference".into(),enabled:true,
        props:BTreeMap::from([
            ("target".into(),Value::Node(Some(b))),
            ("nested".into(),Value::Object{type_id:"Data".into(),fields:BTreeMap::from([
                ("list".into(),Value::Array(vec![Value::Node(Some(ac)),Value::Node(Some(outside)),Value::Node(Some(NodeId(999_999))),Value::Int(b.0 as i64)]))
            ])})
        ])});
    let back=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(b).unwrap().components.push(Component{id:back,type_id:"game.Reference".into(),enabled:true,props:BTreeMap::from([("target".into(),Value::Node(Some(a)))])});
    ctx.selection.set(cocos_editor_rs::application::Selection::Nodes(vec![b,ac,a]));
    let before=ctx.scene.clone();let history=ctx.history.version();
    let plan=HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Duplicate{copies:2}).unwrap();
    assert_eq!(plan.rows().len(),4);
    assert_eq!(plan.reference_stats().remapped,6);
    assert_eq!(plan.reference_stats().retained,2);
    assert_eq!(plan.reference_stats().cleared,2);
    assert_eq!(ctx.scene,before);assert_eq!(ctx.history.version(),history);
    assert_eq!(plan.apply(&mut ctx).unwrap(),4);
    let copies_a=ctx.scene.node(p).unwrap().children.clone();
    let copies_b=ctx.scene.node(q).unwrap().children.clone();
    assert_eq!(copies_a[0],a);assert_eq!(copies_b[0],b);
    assert_eq!(copies_a.len(),3);assert_eq!(copies_b.len(),3);
    for i in 1..3{
        let ca=ctx.scene.node(copies_a[i]).unwrap();
        let cb=ctx.scene.node(copies_b[i]).unwrap();
        assert_eq!(ca.name,format!("Item-{i:03}"));
        assert_eq!(cb.name,format!("Item-{i:03}"));
        assert_ne!(ca.components[0].id,c);
        assert_eq!(ca.components[0].props["target"],Value::Node(Some(cb.id)));
        assert_eq!(cb.components[0].props["target"],Value::Node(Some(ca.id)));
        let Value::Object{fields,..}=&ca.components[0].props["nested"]else{panic!("missing object")};
        assert_eq!(fields["list"],Value::Array(vec![Value::Node(Some(ca.children[0])),Value::Node(Some(outside)),Value::Node(None),Value::Int(b.0 as i64)]));
    }
    assert_eq!(ctx.scene.node(a).unwrap(),before.node(a).unwrap());
    let duplicated=ctx.scene.clone();
    ctx.undo();
    assert_eq!(ctx.scene.node(p).unwrap().children,vec![a]);
    assert_eq!(ctx.scene.node(q).unwrap().children,vec![b]);
    ctx.redo();assert_eq!(ctx.scene,duplicated);
    // Paste the same selected forest to a single destination, remapping both roots together.
    ctx.selection.set(cocos_editor_rs::application::Selection::Nodes(vec![a,b]));
    router.pump(&mut ctx);
    ctx.copy_selected();
    ctx.selection.select_node(outside);
    ctx.paste(true);
    let pasted=&ctx.scene.node(outside).unwrap().children;
    assert_eq!(pasted.len(),2);
    assert_eq!(ctx.scene.node(pasted[0]).unwrap().components[0].props["target"],Value::Node(Some(pasted[1])));
    assert_eq!(ctx.scene.node(pasted[1]).unwrap().name,"Item-001");
}

#[test]
fn hierarchy_copy_partial_prefab_detaches_only_incomplete_instance_links(){
    use cocos_editor_rs::application::{hierarchy_edit::{HierarchyEditPlan,HierarchyOperation},Selection};
    use cocos_editor_rs::domain::prefab::PrefabLink;
    let (mut ctx,_,_)=editor(MemScenes::default());
    let root=ctx.scene.root;
    let outer=ctx.scene.create_node(root,"Outer",None).unwrap();
    let partial=ctx.scene.create_node(outer,"Part",None).unwrap();
    let nested=ctx.scene.create_node(partial,"Nested",None).unwrap();
    let leaf=ctx.scene.create_node(nested,"Leaf",None).unwrap();
    let link=|asset:&str,file_id:u64,is_root:bool|PrefabLink{asset:asset.into(),url:format!("db://assets/{asset}.prefab"),file_id,root:is_root,file_components:Default::default(),outer_scopes:Default::default()};
    ctx.scene.node_mut(outer).unwrap().prefab=Some(link("outer",1,true));
    ctx.scene.node_mut(partial).unwrap().prefab=Some(link("outer",2,false));
    ctx.scene.node_mut(nested).unwrap().prefab=Some(link("nested",1,true));
    ctx.scene.node_mut(leaf).unwrap().prefab=Some(link("nested",2,false));
    ctx.selection.set(Selection::Nodes(vec![partial]));
    let plan=HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Duplicate{copies:1}).unwrap();
    assert_eq!(plan.reference_stats().detached_prefab_links,1);
    plan.apply(&mut ctx).unwrap();
    let copy=ctx.selection.nodes()[0];
    let n=ctx.scene.node(copy).unwrap();
    assert!(n.prefab.is_none());
    let nested_copy=ctx.scene.node(n.children[0]).unwrap();
    assert_eq!(nested_copy.prefab,ctx.scene.node(nested).unwrap().prefab);
    assert_eq!(ctx.scene.node(nested_copy.children[0]).unwrap().prefab,ctx.scene.node(leaf).unwrap().prefab);
    assert!(ctx.scene.node(partial).unwrap().prefab.is_some());
}

#[test]
fn hierarchy_batch_rename_reparent_stale_guards_and_exact_undo(){
    use cocos_editor_rs::application::{hierarchy_edit::{HierarchyEditPlan,HierarchyOperation,HierarchyDestination,RenameSpec},Selection};
    let (mut ctx,_,_)=editor(MemScenes::default());
    let r=ctx.scene.root;
    let a=ctx.scene.create_node(r,"A",None).unwrap();
    let b=ctx.scene.create_node(r,"B",None).unwrap();
    let c=ctx.scene.create_node(r,"C",None).unwrap();
    let d=ctx.scene.create_node(r,"D",None).unwrap();
    let child=ctx.scene.create_node(a,"Child",None).unwrap();
    let graph=ctx.scene.clone();
    ctx.selection.set(Selection::Nodes(vec![c,a]));
    let rename=HierarchyOperation::Rename(RenameSpec{pattern:"Part_{n}".into(),find:String::new(),replace:String::new(),start:7,padding:2});
    let plan=HierarchyEditPlan::prepare(&ctx,rename.clone()).unwrap();
    assert_eq!(plan.rows()[0].node,a);
    assert_eq!(plan.rows()[0].after,"Part_07");
    assert_eq!(plan.rows()[1].after,"Part_08");
    assert!(ctx.set_editor_node_locked(c,true));
    assert!(plan.apply(&mut ctx).is_err());
    assert_eq!(ctx.scene,graph);
    ctx.unlock_all_editor_nodes();
    ctx.selection.set(Selection::Nodes(vec![c,a]));
    assert!(HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Rename(RenameSpec{pattern:"Same".into(),..Default::default()})).is_err());
    HierarchyEditPlan::prepare(&ctx,rename).unwrap().apply(&mut ctx).unwrap();
    assert_eq!(ctx.scene.node(a).unwrap().name,"Part_07");
    ctx.undo();assert_eq!(ctx.scene,graph);
    ctx.selection.set(Selection::Nodes(vec![c,a,child]));
    assert!(HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Reparent(HierarchyDestination{parent:child,index:0})).is_err());
    let move_plan=HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Reparent(HierarchyDestination{parent:r,index:4})).unwrap();
    assert_eq!(move_plan.rows().len(),2);
    move_plan.apply(&mut ctx).unwrap();
    assert_eq!(ctx.scene.node(r).unwrap().children,vec![b,d,a,c]);
    assert_eq!(ctx.scene.node(child).unwrap().parent,Some(a));
    let moved=ctx.scene.clone();
    ctx.undo();assert_eq!(ctx.scene,graph);
    ctx.redo();assert_eq!(ctx.scene,moved);
    ctx.selection.set(Selection::Nodes(vec![c,a]));
    let plan=HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Reparent(HierarchyDestination{parent:b,index:0})).unwrap();
    plan.apply(&mut ctx).unwrap();
    assert_eq!(ctx.scene.node(b).unwrap().children,vec![a,c]);
    ctx.undo();assert_eq!(ctx.scene,moved);
    let raw_stale=HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Duplicate{copies:1}).unwrap();
    ctx.scene.node_mut(d).unwrap().name="Outside history".into();
    let raw=ctx.scene.clone();
    assert!(raw_stale.apply(&mut ctx).is_err());
    assert_eq!(ctx.scene,raw);
    ctx.scene.node_mut(d).unwrap().name="D".into();
    let stale=HierarchyEditPlan::prepare(&ctx,HierarchyOperation::Duplicate{copies:1}).unwrap();
    ctx.new_scene_document();
    let other=ctx.scene.clone();
    assert!(stale.apply(&mut ctx).is_err());
    assert_eq!(ctx.scene,other);
}

#[test]
fn copy_paste_duplicate_delete_and_save_roundtrip() {
    let scenes = MemScenes::default();
    let (mut ctx, router, _) = editor(scenes.clone());
    let sprite = ctx.create_from_template("sprite", None).unwrap();
    ctx.post("duplicate-node", serde_json::Value::Null);
    router.pump(&mut ctx);
    let dup = ctx.selection.nodes()[0];
    assert_ne!(dup, sprite);
    assert_eq!(ctx.scene.node(dup).unwrap().name, "Sprite-001");

    ctx.post("remove-node", serde_json::Value::Null);
    router.pump(&mut ctx);
    assert!(!ctx.scene.contains(dup));
    ctx.undo();
    assert!(ctx.scene.contains(dup));

    ctx.save_scene_as("db://assets/t.scene");
    let count = ctx.scene.len();
    ctx.new_scene();
    ctx.open_scene("db://assets/t.scene");
    assert_eq!(ctx.scene.len(), count);
    assert!(!ctx.history.is_dirty());
}

/// In-memory project files, enough for scripts and data assets.
#[derive(Default, Clone)]
struct MemAssets(Rc<RefCell<BTreeMap<String, String>>>);

impl AssetRepository for MemAssets {
    fn scan(&self) -> Result<Vec<AssetInfo>, String> {
        Ok(self
            .0
            .borrow()
            .iter()
            .map(|(url, text)| {
                let name = url.rsplit('/').next().unwrap().to_owned();
                let (asset_type, sub_type) = if url.ends_with(".ts") {
                    ("script".to_owned(), None)
                } else if url.ends_with(".effect") {
                    ("effect".to_owned(), None)
                } else if url.ends_with(".mtl") {
                    ("material".to_owned(), None)
                } else if url.ends_with(".prefab") {
                    ("prefab".to_owned(), None)
                } else {
                    let j: serde_json::Value = serde_json::from_str(text).unwrap();
                    ("scriptable".to_owned(), j["__type__"].as_str().map(str::to_owned))
                };
                AssetInfo { uuid: url.clone(), url: url.clone(), name, asset_type, is_dir: false, size: text.len() as u64, children: vec![], sub_type, editor_only: false }
            })
            .collect())
    }
    fn create_folder(&self, _: &str, _: &str) -> Result<String, String> {
        Err("no folders".into())
    }
    fn create_file(&self, parent: &str, name: &str, contents: &[u8]) -> Result<String, String> {
        let url = format!("{parent}/{name}");
        self.0.borrow_mut().insert(url.clone(), String::from_utf8_lossy(contents).into_owned());
        Ok(url)
    }
    fn delete(&self, url: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(url);
        Ok(())
    }
    fn rename(&self, _: &str, _: &str) -> Result<String, String> {
        Err("no rename".into())
    }
    fn read_text(&self, url: &str) -> Result<String, String> {
        self.0.borrow().get(url).cloned().ok_or_else(|| "missing".into())
    }
    fn write_text(&self, url: &str, text: &str) -> Result<(), String> {
        self.0.borrow_mut().insert(url.into(), text.into());
        Ok(())
    }
    fn root_label(&self) -> String {
        "memory".into()
    }
    fn absolute_path(&self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
}

#[test]
fn typescript_scriptable_object_create_edit_undo() {
    let files = MemAssets::default();
    files.0.borrow_mut().insert(
        "db://assets/Cfg.ts".into(),
        "@ccclass('Cfg') export class Cfg extends ScriptableObject { @property({ type: CCInteger, min: 0 }) hp = 7; }\n\
         @ccclass('Mover') export class Mover extends Component { @property({ type: Cfg }) cfg: Cfg | null = null; @property speed = 2; }"
            .into(),
    );
    let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(MemScenes::default()), Box::new(files.clone()));
    ctx.set_script_parser(Box::new(cocos_editor_rs::infrastructure::ts_scripts::TsSchemaParser));
    ctx.refresh_assets();
    assert!(ctx.schemas.get("Cfg").unwrap().scriptable);
    assert!(ctx.schemas.components().any(|s| s.id == "Mover"));
    assert_eq!(ctx.schemas.get("Mover").unwrap().property("cfg").unwrap().asset_type.as_deref(), Some("so:Cfg"));

    let url = ctx.create_scriptable("db://assets", "Cfg").unwrap();
    assert!(ctx.asset(&url).unwrap().matches(Some("so:Cfg")));
    let mut a = ctx.load_scriptable(&url).unwrap();
    assert_eq!(a.props.get("hp"), Some(&Value::Int(7)));
    a.props.insert("hp".into(), Value::Int(9));
    assert!(ctx.save_scriptable(&url, &a, Some(1)));
    assert_eq!(ctx.load_scriptable(&url).unwrap().props.get("hp"), Some(&Value::Int(9)));
    ctx.undo();
    assert_eq!(ctx.load_scriptable(&url).unwrap().props.get("hp"), Some(&Value::Int(7)));
    ctx.redo();
    assert_eq!(ctx.load_scriptable(&url).unwrap().props.get("hp"), Some(&Value::Int(9)));
}

// Reused process IDs can otherwise inherit generated files from a previous run.
struct TestProject(std::path::PathBuf);

impl TestProject {
    fn new(tag: &str) -> Self {
        let mut nonce = [0; 8];
        getrandom::fill(&mut nonce).unwrap();
        let name = format!("cocos-editor-rs-{tag}-{:016x}", u64::from_le_bytes(nonce));
        let root = std::env::temp_dir().join(name);
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn build_strips_editor_code_and_rewrites_get_component() {
    use cocos_editor_rs::application::build::BuildOptions;
    use cocos_editor_rs::infrastructure::build::FsBuilder;
    use cocos_editor_rs::infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths};
    use cocos_editor_rs::infrastructure::ts_scripts::TsSchemaParser;

    let project = TestProject::new("build");
    let root = &project.0;
    let scripts = root.join("assets").join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/sample-project/assets/scripts/Combat.ts"), scripts.join("Combat.ts")).unwrap();
    let paths = ProjectPaths { root: root.clone() };
    let mut ctx = EditorContext::new(
        EditorProfile::default(),
        Box::new(FsSceneRepository { paths: paths.clone() }),
        Box::new(FsAssetRepository { paths: paths.clone(), types: Default::default(), max_entries: 1000 }),
    );
    let mut types = cocos_editor_rs::domain::asset::AssetTypeTable::default();
    types.types.push(serde_json::from_str(r#"{ "id": "script", "label": "TS", "extensions": ["ts"] }"#).unwrap());
    let mut ctx2 = EditorContext::new(
        EditorProfile::default(),
        Box::new(FsSceneRepository { paths: paths.clone() }),
        Box::new(FsAssetRepository { paths: paths.clone(), types, max_entries: 1000 }),
    );
    std::mem::swap(&mut ctx, &mut ctx2);
    ctx.set_script_parser(Box::new(TsSchemaParser));
    ctx.set_builder(Box::new(FsBuilder { paths: paths.clone() }), Box::new(cocos_editor_rs::infrastructure::programs::SystemLauncher));
    ctx.refresh_assets();

    // Serializable class detected and linked as a nested object field.
    assert!(ctx.schemas.get("Stats").unwrap().serializable);
    let health = ctx.schemas.get("Health").unwrap();
    assert_eq!(health.implements, vec!["IDamageable".to_string()]);
    assert_eq!(health.property("stats").unwrap().kind, cocos_editor_rs::domain::ValueKind::Object);
    assert!(ctx.script_interfaces.contains("IDamageable"));

    let r = ctx.build(&BuildOptions { mode: cocos_editor_rs::application::build::BuildMode::Release, ..Default::default() }).expect("build");
    let out = std::fs::read_to_string(r.out_dir.join("scripts").join("scripts").join("Combat.ts")).unwrap();
    assert!(!out.contains("[editor] Health ready"), "if (EDITOR) block removed");
    assert!(!out.contains("debug build"), "#if DEBUG region removed in release");
    assert!(out.contains("getComponentByInterface(this.node, \"IDamageable\")"));
    assert!(out.contains("this.getComponent(Health)"));
    let reg = std::fs::read_to_string(r.out_dir.join("scripts").join("__generated__").join("interfaces.gen.ts")).unwrap();
    assert!(reg.contains("\"IDamageable\": [\"Health\"]"));
    assert!(r.entry.unwrap().exists());
}

#[test]
fn engine_located_and_ide_files_written() {
    use cocos_editor_rs::application::engine::{EngineKind, EngineTools};
    use cocos_editor_rs::infrastructure::engine::FsEngineTools;
    use cocos_editor_rs::infrastructure::fs_repos::ProjectPaths;

    let project = TestProject::new("ide");
    let root = &project.0;
    std::fs::create_dir_all(root.join("assets")).unwrap();
    // A custom engine beside the project wins over any installed Creator.
    let engine = root.join("engine");
    std::fs::create_dir_all(engine.join("editor-bridge")).unwrap();
    std::fs::write(engine.join("package.json"), r#"{ "name": "my-engine", "version": "1.2.3", "scripts": { "build": "tsc" } }"#).unwrap();
    std::fs::create_dir_all(engine.join("bin/.declarations")).unwrap();
    std::fs::write(engine.join("bin/.declarations/cc.d.ts"), "declare module 'cc' { export class Node {} }").unwrap();
    let tools = FsEngineTools { project: ProjectPaths { root: root.clone() }, editor_dir: root.clone() };
    let info = tools.locate("", "");
    assert_eq!(info.kind, EngineKind::Custom);
    assert_eq!((info.name.as_str(), info.version.as_str()), ("my-engine", "1.2.3"));
    assert!(info.changed, "never compiled yet");
    tools.mark_compiled(&info).unwrap();
    assert!(!tools.locate("", "").changed);
    std::fs::write(engine.join("editor-bridge/New.ts"), "export const x = 1;").unwrap();
    assert!(tools.locate("", "").changed, "a new engine source is noticed");

    // Engine features go into the engine and its 'cc' exports, once.
    std::fs::create_dir_all(engine.join("exports")).unwrap();
    std::fs::write(engine.join("exports/base.ts"), "export * from '../cocos/core';\n").unwrap();
    let changed = tools.sync_features(&engine).unwrap();
    assert!(changed.iter().any(|c| c.contains("ScriptableObject.ts")));
    assert!(std::fs::read_to_string(engine.join("exports/base.ts")).unwrap().contains("export * from '../engine-features';"));
    assert!(tools.sync_features(&engine).unwrap().is_empty(), "second sync changes nothing");
    // A Cocos engine: features import the engine's own modules, not 'cc'.
    std::fs::create_dir_all(engine.join("cocos/core")).unwrap();
    tools.sync_features(&engine).unwrap();
    let cq = std::fs::read_to_string(engine.join("engine-features/ComponentQuery.ts")).unwrap();
    assert!(cq.contains("from '../cocos/scene-graph'") && !cq.contains("from 'cc'"));

    let ide = cocos_editor_rs::application::profile::IdeProfile { raise_webstorm_file_limit: false, ..Default::default() };
    let files = tools.update_ide_api(&info, &ide).unwrap().written;
    let cc = std::fs::read_to_string(root.join("temp/declarations/cc.d.ts")).unwrap();
    assert!(cc.contains("./engine/cc.d.ts"), "declarations copied into the project");
    assert!(std::fs::read_to_string(root.join("temp/declarations/engine/cc.d.ts")).unwrap().contains("declare module 'cc'"));
    assert!(tools.update_ide_api(&info, &ide).unwrap().written.is_empty(), "nothing rewritten when unchanged");
    assert!(root.join("temp/declarations/cc.env.d.ts").exists(), "cc/env declared for EDITOR / PREVIEW");
    let ts: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("temp/tsconfig.cocos.json")).unwrap()).unwrap();
    assert!(ts["compilerOptions"]["paths"]["db://assets/*"].is_array());
    assert!(root.join("temp/declarations/cc-features.d.ts").exists(), "engine features declared in 'cc'");
    assert!(root.join("tsconfig.json").exists());
    assert!(files.len() >= 4);
}

#[test]
fn prefab_create_instantiate_apply_revert_unlink() {
    let files = MemAssets::default();
    let (mut ctx, router, _) = {
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(MemScenes::default()), Box::new(files.clone()));
        let mut router = MessageRouter::default();
        register_builtin(&mut router);
        let mut reg = Registries::default();
        let exts: Vec<Box<dyn EditorExtension>> = vec![Box::new(DataExtension { loaded: manifest(BUILTIN_MANIFEST) })];
        activate_all(&exts, &mut reg, &mut router, &mut ctx);
        (ctx, router, reg)
    };
    let _ = &router;
    let sprite = ctx.create_from_template("sprite", None).unwrap();
    let url = ctx.create_prefab(sprite, "db://assets").expect("prefab written");
    assert!(url.ends_with("Sprite.prefab"));
    assert!(ctx.scene.node(sprite).unwrap().prefab.as_ref().is_some_and(|l| l.root));
    assert_eq!(ctx.prefab_overrides(sprite), Some(0));

    let scene_root = ctx.scene.root;
    let copy = ctx.instantiate_prefab(&url, Some(scene_root), None).unwrap();
    assert_ne!(copy, sprite);
    assert_eq!(ctx.prefab_root_of(copy), Some(copy));

    // Change the first instance, apply: the file and the other instance follow.
    let cid = ctx.scene.node(sprite).unwrap().component("cc.Sprite").unwrap().id;
    ctx.execute(Box::new(cocos_editor_rs::application::commands::SetProperty::new(sprite, cid, "grayscale", Value::Bool(true))));
    assert_eq!(ctx.prefab_overrides(sprite), Some(1));
    ctx.apply_prefab(sprite);
    assert_eq!(ctx.prefab_overrides(sprite), Some(0));
    let other = ctx.scene.node(copy).unwrap().component("cc.Sprite").unwrap().get("grayscale").cloned();
    assert_eq!(other, Some(Value::Bool(true)), "other instance updated");
    // Undo the apply: file and instance go back.
    ctx.undo();
    assert_eq!(ctx.scene.node(copy).unwrap().component("cc.Sprite").unwrap().get("grayscale").cloned(), Some(Value::Bool(false)));

    // Revert throws away the change; unlink makes plain nodes.
    ctx.revert_prefab(sprite);
    assert_eq!(ctx.prefab_overrides(sprite), Some(0));
    assert!(ctx.scene.contains(sprite), "root keeps its id");
    ctx.unlink_prefab(copy);
    assert!(ctx.scene.node(copy).unwrap().prefab.is_none());

    // ---- Prefab Variant: inherits the base, stores only its own changes.
    let variant = ctx.create_prefab_variant(&url, None).expect("variant written");
    assert!(variant.ends_with("Sprite Variant.prefab"));
    assert_eq!(ctx.prefab_base(&variant).map(|a| a.url), Some(url.clone()));
    let v_inst = ctx.instantiate_prefab(&variant, Some(scene_root), None).unwrap();
    let vcid = ctx.scene.node(v_inst).unwrap().component("cc.Sprite").unwrap().id;
    // Override in the variant: the base file stays as it was.
    let base_text = files.0.borrow()[&url].clone();
    ctx.execute(Box::new(cocos_editor_rs::application::commands::SetProperty::new(v_inst, vcid, "trim", Value::Bool(false))));
    ctx.apply_prefab(v_inst);
    assert_eq!(files.0.borrow()[&url], base_text, "applying a variant never touches its base");
    assert!(files.0.borrow()[&variant].contains("\"trim\""), "the variant stores the override");
    assert!(!files.0.borrow()[&variant].contains("grayscale"), "and nothing else");
    // A base change flows into the variant's instances; the variant's own override stays.
    let bcid = ctx.scene.node(sprite).unwrap().component("cc.Sprite").unwrap().id;
    ctx.execute(Box::new(cocos_editor_rs::application::commands::SetProperty::new(sprite, bcid, "grayscale", Value::Bool(true))));
    ctx.apply_prefab(sprite);
    let vs = ctx.scene.node(v_inst).unwrap().component("cc.Sprite").unwrap().clone();
    assert_eq!(vs.get("grayscale"), Some(&Value::Bool(true)), "base edit inherited");
    assert_eq!(vs.get("trim"), Some(&Value::Bool(false)), "variant override kept");

    // An instance with changes saved as a variant: the instance now links to it.
    let inst = ctx.instantiate_prefab(&url, Some(scene_root), None).unwrap();
    ctx.execute(Box::new(cocos_editor_rs::application::commands::SetNodeField::new(
        inst,
        cocos_editor_rs::application::commands::NodeField::Scale(cocos_editor_rs::domain::Vec3::new(2.0, 2.0, 1.0)),
    )));
    let v2 = ctx.create_variant_from_instance(inst, "db://assets").unwrap();
    let link = ctx.scene.node(inst).unwrap().prefab.clone().unwrap();
    assert_eq!(ctx.asset(&link.asset).map(|a| a.url.clone()), Some(v2.clone()));
    assert_eq!(ctx.prefab_overrides(inst), Some(0), "the instance matches its new variant");
}

#[test]
fn hot_reload_picks_up_script_edits() {
    let files = MemAssets::default();
    files.0.borrow_mut().insert("db://assets/P.ts".into(), "@ccclass('P') export class P extends Component { @property a = 1; }".into());
    let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(MemScenes::default()), Box::new(files.clone()));
    ctx.set_script_parser(Box::new(cocos_editor_rs::infrastructure::ts_scripts::TsSchemaParser));
    ctx.refresh_assets();
    ctx.poll_project_changes();
    assert!(ctx.schemas.get("P").unwrap().property("b").is_none());
    files.0.borrow_mut().insert("db://assets/P.ts".into(), "@ccclass('P') export class P extends Component { @property a = 1; @property b = 'x'; }".into());
    ctx.poll_project_changes();
    assert!(ctx.schemas.get("P").unwrap().property("b").is_some(), "new field after the file changed");
}

#[test]
fn script_dropped_on_hierarchy_adds_component_or_makes_node() {
    let files = MemAssets::default();
    files.0.borrow_mut().insert(
        "db://assets/Hero.ts".into(),
        "@ccclass('game.Hero') export class Hero extends Component { @property({ type: Hero }) buddy: Hero | null = null; }".into(),
    );
    let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(MemScenes::default()), Box::new(files.clone()));
    ctx.set_script_parser(Box::new(cocos_editor_rs::infrastructure::ts_scripts::TsSchemaParser));
    ctx.refresh_assets();
    assert_eq!(ctx.script_components("db://assets/Hero.ts"), vec!["game.Hero".to_owned()]);
    // Component-typed field: remembers which class the node must have.
    assert_eq!(ctx.schemas.get("game.Hero").unwrap().property("buddy").unwrap().component_type.as_deref(), Some("Hero"));

    // Empty space: a new node named after the class, one undo step.
    let count = ctx.scene.len();
    let made = ctx.drop_script("db://assets/Hero.ts", None).unwrap();
    assert_eq!(ctx.scene.node(made).unwrap().name, "Hero");
    assert!(ctx.scene.node(made).unwrap().component("game.Hero").is_some());
    ctx.undo();
    assert_eq!(ctx.scene.len(), count);

    // On a node: the component is added to it.
    let made = ctx.drop_script("db://assets/Hero.ts", None).unwrap();
    let other = ctx.drop_script("db://assets/Hero.ts", None).unwrap();
    assert_ne!(made, other);
    ctx.drop_script("db://assets/Hero.ts", Some(made));
    assert_eq!(ctx.scene.node(made).unwrap().components.iter().filter(|c| c.type_id == "game.Hero").count(), 2);
}

#[derive(Clone, Default)]
struct MemoryProjectSettings {
    value: Rc<RefCell<Option<serde_json::Value>>>,
    fail: Rc<RefCell<bool>>,
}

impl cocos_editor_rs::application::ports::SettingsStore for MemoryProjectSettings {
    fn load(&self, scope: cocos_editor_rs::application::settings::SettingsScope) -> Option<serde_json::Value> {
        use cocos_editor_rs::application::settings::SettingsScope;
        if scope == SettingsScope::Project { self.value.borrow().clone() } else { None }
    }

    fn save(&self, scope: cocos_editor_rs::application::settings::SettingsScope, value: &serde_json::Value) -> Result<(), String> {
        use cocos_editor_rs::application::settings::SettingsScope;
        assert_eq!(scope, SettingsScope::Project);
        if *self.fail.borrow() {
            return Err("simulated write failure".into());
        }
        *self.value.borrow_mut() = Some(value.clone());
        Ok(())
    }

    fn location(&self, _: cocos_editor_rs::application::settings::SettingsScope) -> String {
        "memory project settings".into()
    }
}

#[test]
fn camera_bookmarks_roundtrip_project_settings_and_isolate_projects() {
    use cocos_editor_rs::application::camera_bookmarks::{BookmarkEdit, CameraView};
    use cocos_editor_rs::domain::Vec2;

    let store = MemoryProjectSettings::default();
    *store.value.borrow_mut() = Some(serde_json::json!({"name": "legacy", "design_width": 800}));
    let (mut ctx, _, _) = editor(MemScenes::default());
    ctx.set_settings_store(Box::new(store.clone()));
    ctx.load_settings();
    assert!(ctx.camera_bookmarks().is_empty());
    let view = CameraView { center: Vec2::new(12.0, 34.0), zoom: 0.5 };
    ctx.edit_camera_bookmark(BookmarkEdit::Add { name: "HUD".into(), view }).unwrap();
    let (mut reopened, _, _) = editor(MemScenes::default());
    reopened.set_settings_store(Box::new(store));
    reopened.load_settings();
    assert_eq!(reopened.profile.project.name, "legacy");
    assert_eq!(reopened.profile.project.design_width, 800.0);
    assert_eq!(reopened.camera_bookmarks()[0].view, view);

    let (mut other, _, _) = editor(MemScenes::default());
    other.set_settings_store(Box::new(MemoryProjectSettings::default()));
    other.load_settings();
    assert!(other.camera_bookmarks().is_empty());
}

#[test]
fn failed_camera_bookmark_write_keeps_live_state() {
    use cocos_editor_rs::application::camera_bookmarks::{BookmarkEdit, CameraView};
    use cocos_editor_rs::domain::Vec2;

    let store = MemoryProjectSettings::default();
    let (mut ctx, _, _) = editor(MemScenes::default());
    ctx.set_settings_store(Box::new(store.clone()));
    let view = CameraView { center: Vec2::default(), zoom: 1.0 };
    ctx.edit_camera_bookmark(BookmarkEdit::Add { name: "A".into(), view }).unwrap();
    *store.fail.borrow_mut() = true;
    assert!(ctx.edit_camera_bookmark(BookmarkEdit::Remove { name: "A".into() }).is_err());
    assert_eq!(ctx.camera_bookmarks().len(), 1);
    assert_eq!(store.value.borrow().as_ref().unwrap()["camera_bookmarks"][0]["name"], "A");
}

#[test]
fn shader_input_profile_persists_explicitly_and_failed_save_keeps_previous_settings() {
    use cocos_editor_rs::application::build::ShaderArtifactBuildOptions;
    let store = MemoryProjectSettings::default();
    let (mut ctx, _, _) = editor(MemScenes::default());
    ctx.set_settings_store(Box::new(store.clone()));
    ctx.build_options.shader_artifacts = Some(ShaderArtifactBuildOptions {
        request:"settings/shaders/particle.json".into(),source_store:"settings/shaders/sources".into(),
    });
    ctx.save_shader_build_profile().unwrap();
    let previous = store.value.borrow().clone();
    assert_eq!(previous.as_ref().unwrap()["shader_build"]["request"],"settings/shaders/particle.json");
    assert_eq!(previous.as_ref().unwrap()["shader_build"].as_object().unwrap().len(),2);
    ctx.build_options.shader_artifacts.as_mut().unwrap().request = "settings/shaders/other.json".into();
    *store.fail.borrow_mut() = true;
    assert!(ctx.save_shader_build_profile().is_err());
    assert_eq!(*store.value.borrow(),previous);
    assert_eq!(ctx.profile.project.shader_build.as_ref().unwrap().request,"settings/shaders/particle.json");
    let (mut reopened, _, _) = editor(MemScenes::default());
    reopened.set_settings_store(Box::new(store.clone())); reopened.load_settings();
    assert!(reopened.build_options.shader_artifacts.is_none());
    reopened.build_options.native_scene = true;
    reopened.load_shader_build_profile().unwrap();
    assert_eq!(reopened.build_options.platform,"linux-vulkan");
    assert_eq!(reopened.build_options.shader_artifacts.as_ref().unwrap().request,"settings/shaders/particle.json");
    assert!(reopened.build_options.native_scene);
    assert!(reopened.build_options.validate_module_mode().is_err());
    reopened.profile.project.shader_build.as_mut().unwrap().request = "settings/../bad.json".into();
    assert!(reopened.load_shader_build_profile().is_err());
    assert_eq!(reopened.build_options.shader_artifacts.as_ref().unwrap().request,"settings/shaders/particle.json");
    let (isolated, _, _) = editor(MemScenes::default());
    assert!(isolated.profile.project.shader_build.is_none());
}

fn prefab_edit_fixture() -> (EditorContext, MemAssets) {
    let files = MemAssets::default();
    // MemAssets uses URLs as UUIDs, exercising the base_url fallback.
    files.0.borrow_mut().insert("db://assets/prefabs/Slime.prefab".into(),
        include_str!("../sample-project/assets/prefabs/Slime.prefab").into());
    files.0.borrow_mut().insert("db://assets/Big Slime.prefab".into(),
        include_str!("../sample-project/assets/prefabs/Big Slime.prefab").into());
    let mut ctx = EditorContext::new(EditorProfile::default(),
        Box::new(MemScenes::default()), Box::new(files.clone()));
    ctx.refresh_assets();
    (ctx, files)
}

#[test]
fn variant_edit_saves_only_overrides_and_restores_dirty_scene() {
    use cocos_editor_rs::application::commands::{NodeField, SetNodeField};
    use cocos_editor_rs::domain::prefab::PrefabFile;
    let (mut ctx, files) = prefab_edit_fixture();
    let variant = "db://assets/Big Slime.prefab";
    let base = "db://assets/prefabs/Slime.prefab";
    let original = files.read_text(base).unwrap();
    ctx.execute(Box::new(SetNodeField::new(ctx.scene.root, NodeField::Name("Parked".into()))));
    let parked = ctx.scene.clone();
    ctx.enter_prefab_edit(variant);
    assert_eq!(ctx.prefab_edit_url(), Some(variant));
    assert!(!ctx.history.is_dirty());
    let root = ctx.scene.root;
    ctx.execute(Box::new(SetNodeField::new(root, NodeField::Name("Edited".into()))));
    ctx.undo();
    assert_eq!(ctx.scene.node(root).unwrap().name, "Big Slime");
    ctx.redo();
    ctx.save_scene();
    assert!(!ctx.history.is_dirty());
    assert!(matches!(ctx.prefab_file(variant).unwrap().1, PrefabFile::Variant(_)));
    assert_eq!(files.read_text(base).unwrap(), original);
    ctx.execute(Box::new(SetNodeField::new(root, NodeField::Active(false))));
    ctx.exit_prefab_edit(true);
    assert_eq!(ctx.scene, parked);
    assert!(ctx.history.is_dirty());
    let (_, asset) = ctx.load_prefab(variant).unwrap();
    let node = asset.nodes.iter().find(|n| n.id == asset.root).unwrap();
    assert!(!node.active);
    assert_eq!(node.name, "Edited");
    assert_eq!(node.scale.x, 2.);
    assert!(node.component("game.Enemy").is_some());
    assert_eq!(files.read_text(base).unwrap(), original);
    ctx.undo();
    assert!(!ctx.history.is_dirty());
}

#[test]
fn missing_or_changed_base_never_inserts_or_overwrites_a_variant() {
    use cocos_editor_rs::application::commands::{NodeField, SetNodeField};
    let (mut ctx, files) = prefab_edit_fixture();
    let variant = "db://assets/Big Slime.prefab";
    let base = "db://assets/prefabs/Slime.prefab";
    let original = files.read_text(variant).unwrap();
    let scene = ctx.scene.clone();
    ctx.enter_prefab_edit(variant);
    ctx.execute(Box::new(SetNodeField::new(ctx.scene.root, NodeField::Name("Draft".into()))));
    files.write_text(base, &files.read_text(base).unwrap().replace("Slime", "Changed")).unwrap();
    ctx.exit_prefab_edit(true);
    assert_eq!(ctx.prefab_edit_url(), Some(variant));
    assert!(ctx.history.is_dirty());
    assert_eq!(files.read_text(variant).unwrap(), original);
    ctx.exit_prefab_edit(false);
    files.delete(base).unwrap();
    ctx.refresh_assets();
    ctx.enter_prefab_edit(variant);
    assert!(ctx.prefab_edit_url().is_none());
    assert_eq!(ctx.scene, scene);
    assert!(ctx.history.is_empty());
}

#[test]
fn editor_lock_inherits_and_guards_ancestor_structural_and_transform_edits(){
    use cocos_editor_rs::application::commands::{NodeField,SetNodeField,RemoveNode,Reparent,AddComponent};
    use cocos_editor_rs::domain::{Vec3,Component,ComponentId};
    let (mut ctx,_,_)=editor(MemScenes::default());
    let parent=ctx.scene.create_node(ctx.scene.root,"Parent",None).unwrap();
    let child=ctx.scene.create_node(parent,"Child",None).unwrap();
    let leaf=ctx.scene.create_node(child,"Leaf",None).unwrap();
    let other=ctx.scene.create_node(ctx.scene.root,"Other",None).unwrap();
    ctx.history.clear();
    let original=ctx.scene.clone();
    assert!(ctx.set_editor_node_hidden(parent,true));
    assert!(!ctx.editor_node_visible(child));
    assert!(!ctx.editor_node_visible(leaf));
    assert!(ctx.editor_node_visible(other));
    assert!(ctx.set_editor_node_hidden(parent,false));
    assert!(ctx.set_editor_node_locked(child,true));
    assert!(ctx.editor_node_locked(leaf));
    assert!(!ctx.editor_can_select(leaf));
    assert!(!ctx.execute(Box::new(SetNodeField::new(parent,NodeField::Position(Vec3::new(2.,0.,0.))))));
    assert!(!ctx.execute(Box::new(RemoveNode::new(parent))));
    assert!(!ctx.execute(Box::new(Reparent::new(parent,other,0))));
    assert!(!ctx.execute(Box::new(Reparent::new(other,leaf,0))));
    assert!(!ctx.execute(Box::new(AddComponent{node:leaf,component:Component{id:ComponentId(1000),type_id:"cc.Camera".into(),enabled:true,props:Default::default()}})));
    assert_eq!(ctx.scene,original);
    assert!(!ctx.history.is_dirty());
    assert!(ctx.execute(Box::new(SetNodeField::new(other,NodeField::Name("Edited".into())))));
    assert!(ctx.set_editor_node_locked(other,true));
    ctx.undo(); // Explicit authored history playback bypasses session-only lock.
    assert_eq!(ctx.scene,original);
    assert!(ctx.editor_node_locked(other));
    assert!(!ctx.history.is_dirty());
    ctx.unlock_all_editor_nodes();
    assert!(ctx.set_editor_node_hidden(child,true));
    assert!(ctx.execute(Box::new(RemoveNode::new(parent))));
    ctx.undo();
    assert_eq!(ctx.scene,original);
    assert!(!ctx.editor_node_locked(child));
    assert!(!ctx.editor_node_hidden(child)); // removed IDs do not reacquire flags on undo
}

#[test]
fn reusable_group_and_ungroup_preserve_refs_local_transform_and_exact_order(){
    use cocos_editor_rs::application::{Selection,hierarchy_edit::HierarchyEditPlan};
    use cocos_editor_rs::domain::{Component,ComponentId,Vec3};
    let (mut ctx,_,_)=editor(MemScenes::default());let root=ctx.scene.root;
    let a=ctx.scene.create_node(root,"A",None).unwrap();
    let b=ctx.scene.create_node(root,"B",None).unwrap();
    let c=ctx.scene.create_node(root,"C",None).unwrap();
    ctx.scene.node_mut(a).unwrap().position=Vec3::new(3.,5.,7.);
    let component=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(b).unwrap().components.push(Component{id:component,type_id:"game.Ref".into(),enabled:true,props:BTreeMap::from([("target".into(),Value::Node(Some(c)))])});
    let original=ctx.scene.clone();
    ctx.selection.set(Selection::Nodes(vec![c,a]));
    let plan=HierarchyEditPlan::prepare_group(&ctx).unwrap();
    assert_eq!(ctx.scene,original);
    plan.apply(&mut ctx).unwrap();
    let group=ctx.selection.nodes()[0];
    assert_eq!(ctx.scene.node(root).unwrap().children,vec![group,b]);
    assert_eq!(ctx.scene.node(group).unwrap().children,vec![a,c]);
    assert_eq!(ctx.scene.node(group).unwrap().position,Vec3::ZERO);
    assert_eq!(ctx.scene.node(a).unwrap().position,Vec3::new(3.,5.,7.));
    assert_eq!(ctx.scene.node(b).unwrap().components[0].props["target"],Value::Node(Some(c)));
    ctx.undo();
    assert_eq!(ctx.scene.node(root).unwrap().children,vec![a,b,c]);
    ctx.redo();
    ctx.selection.select_node(group);
    assert!(ctx.set_editor_node_locked(c,true));
    assert!(HierarchyEditPlan::prepare_ungroup(&ctx).is_err());
    ctx.unlock_all_editor_nodes();
    ctx.selection.select_node(group);
    HierarchyEditPlan::prepare_ungroup(&ctx).unwrap().apply(&mut ctx).unwrap();
    assert!(!ctx.scene.contains(group));
    assert_eq!(ctx.scene.node(root).unwrap().children,vec![a,c,b]);
    ctx.undo();
    assert_eq!(ctx.scene.node(group).unwrap().children,vec![a,c]);
}

#[test]
fn reusable_prefab_dependency_cycles_and_stage_override_revert_are_guarded(){
    use cocos_editor_rs::application::commands::{NodeField,SetNodeField};
    use cocos_editor_rs::domain::prefab::{PrefabAsset,PrefabLink,PrefabVariant,PrefabFile,OverrideTarget,OverrideField};
    let (mut ctx,files)=prefab_edit_fixture();
    const BASE:&str="db://assets/prefabs/Slime.prefab";
    const VARIANT:&str="db://assets/Big Slime.prefab";
    let original=files.read_text(VARIANT).unwrap();
    let mut base:PrefabAsset=serde_json::from_str(&files.read_text(BASE).unwrap()).unwrap();
    let saved_base=base.to_json();
    // Prospective dependency cycle: base -> its variant -> base.
    base.nodes[0].prefab=Some(PrefabLink{asset:VARIANT.into(),url:VARIANT.into(),file_id:1,root:true,file_components:Default::default(),outer_scopes:Default::default()});
    files.write_text(BASE,&base.to_json()).unwrap();
    ctx.refresh_assets();
    let error=ctx.reusable_content_report(BASE).unwrap_err();
    assert!(error.contains("cycle"),"{error}");
    let graph=ctx.scene.clone();
    assert!(ctx.instantiate_prefab(VARIANT,None,None).is_none());
    assert!(!ctx.enter_prefab_edit(BASE));
    assert_eq!(ctx.scene,graph);
    base.nodes[0].prefab=Some(PrefabLink{asset:"unknown".into(),url:"db://assets/missing.prefab".into(),file_id:1,root:true,file_components:Default::default(),outer_scopes:Default::default()});
    files.write_text(BASE,&base.to_json()).unwrap();
    assert!(ctx.reusable_content_report(BASE).unwrap_err().contains("Missing"));
    files.write_text(BASE,&saved_base).unwrap();
    ctx.refresh_assets();
    let report=ctx.reusable_content_report(VARIANT).unwrap();
    assert!(report.edges.iter().any(|edge|edge.to==BASE));
    assert!(ctx.enter_prefab_edit(BASE));
    assert!(ctx.instantiate_prefab(VARIANT,Some(ctx.scene.root),None).is_none());
    assert!(!ctx.history.is_dirty());
    ctx.exit_prefab_edit(false);
    assert!(ctx.enter_prefab_edit(VARIANT));
    let id=ctx.scene.root;
    assert!(ctx.stage_node_inherited(id));
    ctx.execute(Box::new(SetNodeField::new(id,NodeField::Name("Draft".into()))));
    let report=ctx.stage_override_rows().unwrap();
    let row=report.iter().find(|r|r.target==OverrideTarget::NodeField{node:id.0,field:OverrideField::Name}).unwrap();
    assert!(ctx.revert_stage_override(&row.target));
    assert_eq!(ctx.scene.node(id).unwrap().name,"Slime");
    assert_eq!(files.read_text(VARIANT).unwrap(),original);
    ctx.undo();
    assert_eq!(ctx.scene.node(id).unwrap().name,"Draft");
    ctx.redo();
    ctx.save_prefab_edit();
    assert!(matches!(ctx.prefab_file(VARIANT).unwrap().1,PrefabFile::Variant(PrefabVariant{..})));
    assert_eq!(files.read_text(BASE).unwrap(),saved_base);
    assert_ne!(files.read_text(VARIANT).unwrap(),original);
}

#[test]
fn prefab_stage_close_is_token_guarded_and_restores_owner() {
    use cocos_editor_rs::application::{commands::{NodeField, SetNodeField}, context::{AuthoringStageId, SceneCloseDecision}, camera_bookmarks::CameraView};
    use cocos_editor_rs::domain::Vec2;
    let (mut ctx, files) = prefab_edit_fixture();
    let url = "db://assets/Big Slime.prefab";
    let base = "db://assets/prefabs/Slime.prefab";
    let original = files.read_text(url).unwrap();
    let mut router = MessageRouter::default();
    register_builtin(&mut router);
    let owner = ctx.active_scene_document_id();
    let owner_root = ctx.scene.root;
    ctx.execute(Box::new(SetNodeField::new(owner_root, NodeField::Name("Owner draft".into()))));
    ctx.selection.select_node(owner_root);
    let camera = CameraView{center:Vec2::new(5.,9.),zoom:2.};
    ctx.set_scene_document_view(camera);
    let owner_graph=ctx.scene.clone();
    let owner_version=ctx.history.version();
    ctx.post("edit-prefab", serde_json::json!({"url":url}));
    ctx.post("undo", serde_json::json!({})); // scene-local queue must not run in prefab
    router.pump(&mut ctx);
    let stage=ctx.authoring_stage_id();
    assert!(matches!(stage,AuthoringStageId::Prefab{owner: id,..} if id==owner));
    assert!(!ctx.history.is_dirty());
    assert!(!ctx.enter_prefab_edit(base)); // no nested graph swap or implicit discard
    assert_eq!(ctx.capture_build_snapshot().scene, owner_graph);
    ctx.toggle_editor_preview();
    assert!(!ctx.playing);
    let root=ctx.scene.root;
    ctx.execute(Box::new(SetNodeField::new(root,NodeField::Name("Prefab draft".into()))));
    ctx.post("exit-prefab-edit",serde_json::json!({}));
    ctx.post("undo",serde_json::json!({}));
    router.pump(&mut ctx);
    let first=ctx.pending_prefab_close().unwrap();
    assert_eq!(first.stage,stage);
    assert!(ctx.history.is_dirty());
    assert!(!ctx.resolve_prefab_close(first.token+1,SceneCloseDecision::Discard));
    assert!(ctx.resolve_prefab_close(first.token,SceneCloseDecision::Cancel));
    assert_eq!(ctx.authoring_stage_id(),stage);
    assert_eq!(files.read_text(url).unwrap(),original);
    assert!(ctx.request_close_prefab(false));
    let second=ctx.pending_prefab_close().unwrap();
    assert!(!ctx.resolve_prefab_close(first.token,SceneCloseDecision::Discard));
    files.write_text(url,&format!("{original}\n")).unwrap(); // external bytes conflict
    assert!(!ctx.resolve_prefab_close(second.token,SceneCloseDecision::Save));
    let retry=ctx.pending_prefab_close().unwrap();
    assert!(retry.error.is_some());
    assert!(ctx.history.is_dirty());
    assert_eq!(files.read_text(url).unwrap(),format!("{original}\n"));
    assert!(ctx.resolve_prefab_close(retry.token,SceneCloseDecision::Discard));
    assert_eq!(ctx.authoring_stage_id(),AuthoringStageId::Scene(owner));
    assert_eq!(ctx.scene,owner_graph);
    assert_eq!(ctx.history.version(),owner_version);
    assert_eq!(ctx.scene_document_view(),Some(camera));
    assert_eq!(ctx.selection.nodes(),&[owner_root]);
    assert!(ctx.history.is_dirty());
    ctx.undo();
    assert!(!ctx.history.is_dirty());
    assert!(ctx.enter_prefab_edit(url));
    assert_ne!(ctx.authoring_stage_id(),stage);
    assert!(!ctx.resolve_prefab_close(retry.token,SceneCloseDecision::Discard));
    assert!(ctx.request_close_prefab(false));
    assert!(ctx.prefab_edit_url().is_none());
}

#[test]
fn material_inspector_switches_pass_and_edits_only_the_selected_variant() {
    use cocos_editor_rs::{
        application::Selection,
        extension::api::{Panel, PanelEnv},
        presentation::{core_extension::CoreExtension, panels::inspector::InspectorPanel},
    };
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
    let files = MemAssets::default();
    let url = "db://assets/prism.mtl";
    let original = include_str!("../sample-project/assets/prism.mtl");
    files.0.borrow_mut().insert("db://assets/prism.effect".into(), include_str!("../sample-project/assets/prism.effect").into());
    files.0.borrow_mut().insert("db://assets/prism.effect.meta".into(), include_str!("../sample-project/assets/prism.effect.meta").into());
    files.0.borrow_mut().insert(url.into(), original.into());
    let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(MemScenes::default()), Box::new(files.clone()));
    let mut reg = Registries::default();
    let mut router = MessageRouter::default();
    let extensions: Vec<Box<dyn EditorExtension>> = vec![Box::new(CoreExtension)];
    activate_all(&extensions, &mut reg, &mut router, &mut ctx);
    ctx.refresh_assets();
    ctx.selection.set(Selection::Asset(url.into()));
    let initial = ctx.scene.clone();
    let mut panel = InspectorPanel::default();
    let gui = egui::Context::default();
    fn locate(shape: &egui::epaint::Shape, name: &str) -> Option<Pos2> {
        match shape {
            egui::epaint::Shape::Text(t) if t.galley.job.text == name => Some(t.pos + t.galley.size() * 0.5),
            egui::epaint::Shape::Vec(items) => items.iter().find_map(|s| locate(s, name)),
            _ => None,
        }
    }
    let mut frame = |events| {
        let mut output = gui.run_ui(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 900.))),
            focused: true, events, ..Default::default()
        }, |ui| panel.ui(ui, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }));
        // This headless test inspects shapes without a texture backend.
        output.textures_delta.clear();
        output
    };
    frame(vec![]);
    let controls = frame(vec![]);
    for name in ["uGain", "uOffset", "uTint", "uScale", "uBias"] {
        assert!(controls.shapes.iter().any(|s| locate(&s.shape, name).is_some()), "{name}");
    }
    for name in ["Pass 1", "RO_FLIP"] {
        let output = frame(vec![]);
        let pos = output.shapes.iter().find_map(|s| locate(&s.shape, name)).expect(name);
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
    }
    let saved = files.read_text(url).unwrap();
    let mut expected: serde_json::Value = serde_json::from_str(original).unwrap();
    expected["_defines"][1]["RO_FLIP"] = false.into();
    assert_eq!(serde_json::from_str::<serde_json::Value>(&saved).unwrap(), expected);
    assert_eq!(ctx.scene, initial);
    ctx.undo();
    assert_eq!(files.read_text(url).unwrap(), original);
    ctx.redo();
    assert_eq!(files.read_text(url).unwrap(), saved);

    files.write_text(url, "external edit").unwrap();
    assert!(ctx.edit_material(url, &saved, 0, "RO_FLIP", &Value::Bool(true), None).is_err());
    ctx.undo();
    assert_eq!(files.read_text(url).unwrap(), "external edit");
    assert!(ctx.history.can_undo());
    files.write_text(url, &saved).unwrap();
    ctx.undo();
    assert!(ctx.edit_material(url, original, 1, "uGain", &Value::Float(3.0), None).is_err());
    let edited = ctx.edit_material(url, original, 1, "uGain", &Value::Float(0.5), None).unwrap();
    let props = &serde_json::from_str::<serde_json::Value>(&edited).unwrap()["_props"];
    assert_eq!(props[1]["uGain"], 0.5);
    assert_eq!(props[0]["uGain"], 1.0);
    ctx.undo();
    assert_eq!(files.read_text(url).unwrap(), original);
}

#[test]
fn render_objects_schema_creates_one_camera_and_caps_undoable_features() {
    let (mut ctx, _, _) = editor(MemScenes::default());
    let id = ctx.scene.root;
    let kind = "v2.RenderObjects";
    let count = |ctx: &EditorContext| ctx.scene.node(id).unwrap().components.iter()
        .filter(|c| c.type_id == kind).count();
    for _ in 0..17 {
        ctx.add_component(id, kind);
    }
    assert_eq!(count(&ctx), 16);
    let node = ctx.scene.node(id).unwrap();
    assert_eq!(node.components.iter().filter(|c| c.type_id == "cc.Camera").count(), 1);
    let feature = node.component(kind).unwrap();
    assert_eq!(feature.get("featureName"), Some(&Value::String("Render Objects".into())));
    assert_eq!(feature.get("injectionPoint"), Some(&Value::Enum(0)));
    ctx.undo();
    assert_eq!(count(&ctx), 15);
    ctx.redo();
    assert_eq!(count(&ctx), 16);
}

const LAYOUT_SCENE_URL: &str = "db://assets/scenes/runtime-shared-mesh.scene";
fn layout_document() -> serde_json::Value {
    // Exact JSON exported by the actual WebGL2 viewer from the canonical
    // Rust-authored scene, including the off-camera Right owner.
    let mut doc: serde_json::Value = serde_json::from_str(include_str!("fixtures/viewer-layout-v1.json")).unwrap();
    // Deliberately use a different array order to verify UUID mapping.
    doc["nodes"].as_array_mut().unwrap().reverse();
    doc
}
fn layout_editor() -> EditorContext {
    let scene: Scene = serde_json::from_str(include_str!("../sample-project/assets/scenes/runtime-shared-mesh.scene")).unwrap();
    let scenes = MemScenes::default();
    scenes.save(LAYOUT_SCENE_URL, &scene).unwrap();
    let (mut ctx, _, _) = editor(scenes);
    ctx.open_scene(LAYOUT_SCENE_URL);
    ctx
}

#[test]
fn layout_import_preview_apply_undo_redo_is_one_native_scene_command() {
    use cocos_editor_rs::application::layout_import::LayoutImportPlan;
    use cocos_editor_rs::domain::{NodeId, Vec3};
    let mut ctx = layout_editor();
    let before = ctx.scene.clone();
    let plan = LayoutImportPlan::prepare(&ctx, &layout_document().to_string()).unwrap();
    assert_eq!(plan.owner_count(), 3);
    assert_eq!(plan.changes().len(), 3);
    assert_eq!(ctx.scene, before);
    assert!(ctx.history.is_empty());
    assert_eq!(plan.apply(&mut ctx).unwrap(), 3);
    assert_eq!(ctx.scene.node(NodeId(4)).unwrap().position, Vec3::new(-9.25, 2.,0.));
    assert_eq!(ctx.scene.node(NodeId(6)).unwrap().position, Vec3::new(1.5,-2.,0.));
    assert_eq!(ctx.scene.node(NodeId(8)).unwrap().position, Vec3::new(90.,0.,0.));
    let mut expected = before.clone();
    expected.node_mut(NodeId(4)).unwrap().position=Vec3::new(-9.25,2.,0.);
    expected.node_mut(NodeId(6)).unwrap().position=Vec3::new(1.5,-2.,0.);
    expected.node_mut(NodeId(8)).unwrap().position=Vec3::new(90.,0.,0.);
    assert_eq!(ctx.scene,expected); // every other node, resource and transform unchanged
    let changed = ctx.scene.clone();
    assert_eq!(ctx.history.len(), 1);
    assert!(ctx.history.is_dirty());
    ctx.undo();
    assert_eq!(ctx.scene,before);
    assert!(!ctx.history.is_dirty());
    ctx.redo();
    assert_eq!(ctx.scene,changed);
    assert_eq!(ctx.history.len(),1);
}

#[test]
fn layout_import_invalid_noop_and_stale_preview_preserve_history_and_scene() {
    use cocos_editor_rs::application::layout_import::LayoutImportPlan;
    use cocos_editor_rs::domain::{NodeId,Vec3};
    use cocos_editor_rs::application::commands::{NodeField, SetNodeField};
    let mut ctx=layout_editor();
    let doc=layout_document();
    LayoutImportPlan::prepare(&ctx,&doc.to_string()).unwrap().apply(&mut ctx).unwrap();
    ctx.undo();
    let before=ctx.scene.clone();
    let history_version=ctx.history.version();
    for field in ["scene","nodes","version","space"] {
        let mut bad=doc.clone();
        bad[field]=serde_json::Value::Null;
        assert!(LayoutImportPlan::prepare(&ctx,&bad.to_string()).is_err());
    }
    for (key,value) in [("uuid", serde_json::json!("unknown")),("name",serde_json::json!("Left")),("position",serde_json::json!({"x":1,"y":2,"z":3})),("position",serde_json::json!({"x":1e100,"y":0,"z":0}))] {
        let mut bad=doc.clone(); bad["nodes"][0][key]=value;
        assert!(LayoutImportPlan::prepare(&ctx,&bad.to_string()).is_err());
    }
    let mut duplicate=doc.clone(); duplicate["nodes"][0]=duplicate["nodes"][1].clone();
    assert!(LayoutImportPlan::prepare(&ctx,&duplicate.to_string()).is_err());
    let mut incomplete=doc.clone(); incomplete["nodes"].as_array_mut().unwrap().pop();
    assert!(LayoutImportPlan::prepare(&ctx,&incomplete.to_string()).is_err());
    assert!(LayoutImportPlan::prepare(&ctx,&" ".repeat(1024*1024+1)).is_err());
    let mut same=doc.clone();
    for owner in same["nodes"].as_array_mut().unwrap() {
        let id = match owner["name"].as_str().unwrap() { "Left" => 4, "Center" => 6, "Right" => 8, _ => unreachable!() };
        owner["position"]=serde_json::to_value(before.node(NodeId(id)).unwrap().position).unwrap();
    }
    assert_eq!(LayoutImportPlan::prepare(&ctx,&same.to_string()).unwrap().apply(&mut ctx).unwrap(),0);
    assert_eq!(ctx.scene,before);
    assert_eq!(ctx.history.version(),history_version);
    assert!(ctx.history.can_redo());
    let stale=LayoutImportPlan::prepare(&ctx,&doc.to_string()).unwrap();
    ctx.execute(Box::new(SetNodeField::new(NodeId(2),NodeField::Position(Vec3::new(2.,0.,100.)))));
    let after=ctx.scene.clone();
    assert!(stale.apply(&mut ctx).is_err());
    assert_eq!(ctx.scene,after);
}

#[test]
fn layout_import_rejects_wrong_namespace_nonidentity_parent_and_busy_context() {
    use cocos_editor_rs::application::layout_import::LayoutImportPlan;
    use cocos_editor_rs::domain::{NodeId,Vec3};
    let doc=layout_document().to_string();
    let mut ctx=layout_editor();
    ctx.scene_url=Some("db://assets/main.scene".into());
    assert!(LayoutImportPlan::prepare(&ctx,&doc).is_err());
    ctx.scene_url=Some(LAYOUT_SCENE_URL.into());
    ctx.scene.node_mut(ctx.scene.root).unwrap().position=Vec3::new(1.,0.,0.);
    assert!(LayoutImportPlan::prepare(&ctx,&doc).is_err());
    ctx.scene.node_mut(ctx.scene.root).unwrap().position=Vec3::ZERO;
    ctx.scene.node_mut(NodeId(8)).unwrap().active=false;
    assert!(LayoutImportPlan::prepare(&ctx,&doc).is_err());
    ctx.scene.node_mut(NodeId(8)).unwrap().active=true;
    let draft=LayoutImportPlan::prepare(&ctx,&doc).unwrap();
    ctx.playing=true;
    assert!(draft.apply(&mut ctx).is_err());
    assert!(LayoutImportPlan::prepare(&ctx,&doc).is_err());
    assert!(ctx.history.is_empty());
}

#[test]
fn layout_export_round_trips_committed_positions_and_preserves_history() {
    use cocos_editor_rs::application::layout_import::{export_layout, LayoutImportPlan};
    use cocos_editor_rs::domain::{NodeId, Vec3};
    let mut ctx = layout_editor();
    ctx.selection.select_node(NodeId(4));
    let selection = ctx.selection.nodes().to_vec();
    let before = ctx.scene.clone();
    let preview = LayoutImportPlan::prepare(&ctx, &layout_document().to_string()).unwrap();
    assert_eq!(preview.changes().len(), 3);
    let json = export_layout(&ctx).unwrap();
    assert_eq!(json, export_layout(&ctx).unwrap(), "deterministic export");
    assert_eq!(LayoutImportPlan::prepare(&ctx, &json).unwrap().changes().len(), 0);
    assert_eq!(ctx.scene, before);
    assert_eq!(ctx.selection.nodes(), selection.as_slice());
    assert!(ctx.history.is_empty());
    preview.apply(&mut ctx).unwrap();
    let changed = ctx.scene.clone();
    let version = ctx.history.version();
    let exported = export_layout(&ctx).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&exported).unwrap();
    let expected = layout_document();
    assert_eq!(doc["scene"], expected["scene"]);
    assert_eq!(doc["format"], "cocos-rust-layout");
    assert_eq!(doc["version"], 1);
    assert_eq!(doc["space"], "world");
    for node in expected["nodes"].as_array().unwrap() {
        let actual = doc["nodes"].as_array().unwrap().iter().find(|n| n["uuid"] == node["uuid"]).unwrap();
        assert_eq!(actual["name"], node["name"]);
        for axis in ["x", "y", "z"] {
            assert_eq!(actual["position"][axis].as_f64(), node["position"][axis].as_f64());
        }
    }
    assert_eq!(ctx.scene, changed);
    assert_eq!(ctx.selection.nodes(), selection.as_slice());
    assert_eq!(ctx.history.version(), version);
    assert!(ctx.history.is_dirty());
    ctx.undo();
    let undone_version = ctx.history.version();
    assert_eq!(export_layout(&ctx).unwrap(), json);
    assert_eq!(ctx.history.version(), undone_version);
    assert!(ctx.history.can_redo());
    assert_eq!(ctx.scene.node(NodeId(8)).unwrap().position, Vec3::new(7.,0.,0.));
    let plan = LayoutImportPlan::prepare(&ctx, &exported).unwrap();
    assert_eq!(plan.changes().len(), 3);
    assert_eq!(plan.apply(&mut ctx).unwrap(), 3);
    assert_eq!(ctx.scene, changed);
}

#[test]
fn layout_export_rejects_invalid_context_and_nonfinite_positions() {
    use cocos_editor_rs::application::layout_import::export_layout;
    use cocos_editor_rs::domain::{NodeId, Vec3};
    let mut ctx = layout_editor();
    ctx.playing = true;
    assert!(export_layout(&ctx).is_err());
    ctx.playing = false;
    ctx.scene_url = None;
    assert!(export_layout(&ctx).is_err());
    ctx.scene_url = Some(LAYOUT_SCENE_URL.into());
    ctx.scene.node_mut(NodeId(8)).unwrap().active = false;
    assert!(export_layout(&ctx).is_err());
    ctx.scene.node_mut(NodeId(8)).unwrap().active = true;
    for invalid in [f64::NAN, f64::INFINITY, 1e100] {
        ctx.scene.node_mut(NodeId(8)).unwrap().position = Vec3::new(invalid, 0., 0.);
        assert!(export_layout(&ctx).is_err());
    }
    ctx.scene.node_mut(NodeId(8)).unwrap().position = Vec3::new(7.,0.,0.);
    let name = ctx.scene.node(NodeId(8)).unwrap().name.clone();
    ctx.scene.node_mut(NodeId(8)).unwrap().name = " ".into();
    assert!(export_layout(&ctx).is_err());
    ctx.scene.node_mut(NodeId(8)).unwrap().name = "x".repeat(1024 * 1024);
    assert!(export_layout(&ctx).is_err());
    ctx.scene.node_mut(NodeId(8)).unwrap().name = name;
    ctx.scene.node_mut(ctx.scene.root).unwrap().position = Vec3::new(1.,0.,0.);
    assert!(export_layout(&ctx).is_err());
    assert!(ctx.history.is_empty());
}

#[test]
fn layout_export_round_trips_decimal_positions_without_a_spurious_change() {
    use cocos_editor_rs::application::layout_import::{export_layout, LayoutImportPlan};
    use cocos_editor_rs::domain::{NodeId, Vec3};
    let mut ctx = layout_editor();
    for p in [
        Vec3::new(0.30000000000000004, -1.2345678901234567, 0.),
        Vec3::new(3.4028234663852886e38, 0.000000000000000012345678901234567, 0.),
        Vec3::new(0.1, 0.2, 0.3),
    ] {
        ctx.scene.node_mut(NodeId(4)).unwrap().position = p;
        let json = export_layout(&ctx).unwrap();
        let plan = LayoutImportPlan::prepare(&ctx, &json).unwrap();
        assert!(plan.changes().is_empty(), "native export should re-import without rounding a position: {p:?}");
    }
}

#[test]
fn native_selection_layout_align_and_distribute_preserve_other_fields_and_history() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutOperation as Op, SelectionLayoutPlan}};
    use cocos_editor_rs::domain::{NodeId, Vec3};
    let mut ctx = layout_editor();
    let (left,center,right) = (NodeId(4),NodeId(6),NodeId(8));
    ctx.scene.node_mut(left).unwrap().position = Vec3::new(-9., 3., 1.);
    ctx.scene.node_mut(center).unwrap().position = Vec3::new(2., -2., 2.);
    ctx.scene.node_mut(right).unwrap().position = Vec3::new(7., 1., 3.);
    let original = ctx.scene.clone();
    // First selected is the anchor, not the first by NodeId or X.
    let selected = Selection::Nodes(vec![center,right,left]);
    ctx.selection.set(selected.clone());
    let align = SelectionLayoutPlan::prepare(&ctx, Op::AlignY).unwrap();
    assert_eq!(align.changes().len(), 2);
    assert_eq!(ctx.scene, original);
    assert!(ctx.history.is_empty());
    assert_eq!(align.apply(&mut ctx).unwrap(), 2);
    let mut expected = original.clone();
    expected.node_mut(left).unwrap().position.y = -2.;
    expected.node_mut(right).unwrap().position.y = -2.;
    assert_eq!(ctx.scene, expected);
    assert_eq!(ctx.selection.current(), &selected);
    assert_eq!(ctx.history.len(), 1);
    ctx.undo();
    assert_eq!(ctx.scene, original);
    ctx.redo();
    assert_eq!(ctx.scene, expected);
    let distribute = SelectionLayoutPlan::prepare(&ctx, Op::DistributeX).unwrap();
    assert_eq!(distribute.changes().len(), 1);
    assert_eq!(distribute.apply(&mut ctx).unwrap(), 1);
    expected.node_mut(center).unwrap().position.x = -1.;
    assert_eq!(ctx.scene, expected);
    assert_eq!(ctx.history.len(), 2);
    ctx.undo();
    assert_eq!(ctx.scene.node(center).unwrap().position.x, 2.);
    ctx.redo();
    assert_eq!(ctx.scene, expected);
}

#[test]
fn native_selection_layout_rejects_stale_busy_and_mixed_selection_and_keeps_redo_for_noop() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutOperation as Op, SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    let mut ctx = layout_editor();
    let (left,center,right) = (NodeId(4),NodeId(6),NodeId(8));
    let original = ctx.scene.clone();
    ctx.selection.set(Selection::Nodes(vec![left,center]));
    assert!(SelectionLayoutPlan::prepare(&ctx, Op::DistributeY).is_err());
    let stale = SelectionLayoutPlan::prepare(&ctx, Op::AlignX).unwrap();
    ctx.selection.set(Selection::Nodes(vec![right,center]));
    assert!(stale.apply(&mut ctx).is_err());
    ctx.selection.set(Selection::Nodes(vec![left,NodeId(2)]));
    assert!(SelectionLayoutPlan::prepare(&ctx, Op::AlignX).is_err());
    ctx.selection.set(Selection::Nodes(vec![left,center,right]));
    ctx.playing=true;
    assert!(SelectionLayoutPlan::prepare(&ctx, Op::AlignX).is_err());
    ctx.playing=false;
    SelectionLayoutPlan::prepare(&ctx, Op::AlignX).unwrap().apply(&mut ctx).unwrap();
    ctx.undo();
    let version = ctx.history.version();
    assert!(ctx.history.can_redo());
    let noop = SelectionLayoutPlan::prepare(&ctx, Op::DistributeX).unwrap();
    assert_eq!(noop.apply(&mut ctx).unwrap(), 0);
    assert_eq!(ctx.history.version(), version);
    assert!(ctx.history.can_redo());
    assert_eq!(ctx.scene, original);
}

#[test]
fn native_selection_layout_distribution_ties_are_stable_by_id() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutOperation as Op, SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    let mut ctx = layout_editor();
    let (left,center,right) = (NodeId(4),NodeId(6),NodeId(8));
    ctx.scene.node_mut(left).unwrap().position.y = 0.;
    ctx.scene.node_mut(center).unwrap().position.y = 0.;
    ctx.scene.node_mut(right).unwrap().position.y = 8.;
    ctx.selection.set(Selection::Nodes(vec![right,center,left]));
    let changes = SelectionLayoutPlan::prepare(&ctx, Op::DistributeY).unwrap();
    assert_eq!(changes.changes().len(), 1);
    assert_eq!(changes.changes()[0].node, center);
    assert_eq!(changes.changes()[0].after.y, 4.);
}

#[test]
fn explicit_pivot_gap_anchors_and_undo_preserve_fields() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutAnchor as Anchor, SelectionLayoutOperation as Op, SelectionLayoutPlan}};
    use cocos_editor_rs::domain::{NodeId, Vec3};
    for (anchor, expected_x) in [(Anchor::Start,[-7.,-4.,-1.]), (Anchor::Center,[-3.,0.,3.]), (Anchor::End,[1.,4.,7.])] {
        let mut ctx = layout_editor();
        let ids = [NodeId(4),NodeId(6),NodeId(8)];
        ctx.scene.node_mut(ids[0]).unwrap().position = Vec3::new(-7., 1., 2.);
        ctx.scene.node_mut(ids[1]).unwrap().position = Vec3::new(-2., 5., 3.);
        ctx.scene.node_mut(ids[2]).unwrap().position = Vec3::new(7., 4., 9.);
        let original = ctx.scene.clone();
        let selected = Selection::Nodes(vec![ids[2],ids[0],ids[1]]);
        ctx.selection.set(selected.clone());
        let plan = SelectionLayoutPlan::prepare(&ctx, Op::GapX { gap:3., anchor }).unwrap();
        assert_eq!(ctx.scene, original);
        assert!(ctx.history.is_empty());
        assert!(plan.apply(&mut ctx).unwrap() > 0);
        let mut expected = original.clone();
        for (id, x) in ids.into_iter().zip(expected_x) { expected.node_mut(id).unwrap().position.x=x; }
        assert_eq!(ctx.scene,expected);
        assert_eq!(ctx.selection.current(), &selected);
        assert_eq!(ctx.history.len(),1);
        ctx.undo(); assert_eq!(ctx.scene,original);
        ctx.redo(); assert_eq!(ctx.scene,expected);
    }
}

#[test]
fn explicit_pivot_gap_two_ties_zero_and_invalid_values() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutAnchor as Anchor, SelectionLayoutOperation as Op, SelectionLayoutPlan}};
    use cocos_editor_rs::domain::{NodeId,Vec3};
    let mut ctx = layout_editor();
    let (left,center,right)=(NodeId(4),NodeId(6),NodeId(8));
    ctx.scene.node_mut(left).unwrap().position = Vec3::new(-7.,2.,1.);
    ctx.scene.node_mut(center).unwrap().position = Vec3::new(0.,2.,2.);
    let before=ctx.scene.clone();
    ctx.selection.set(Selection::Nodes(vec![center,left]));
    for gap in [-1.,f64::NAN,f64::INFINITY,f64::MAX] {
        assert!(SelectionLayoutPlan::prepare(&ctx,Op::GapY { gap,anchor:Anchor::End }).is_err());
    }
    let tie=SelectionLayoutPlan::prepare(&ctx,Op::GapY { gap:1.5,anchor:Anchor::End }).unwrap();
    assert_eq!(tie.changes().len(),1);
    assert_eq!(tie.changes()[0].node,left);
    assert_eq!(tie.changes()[0].after,Vec3::new(-7.,0.5,1.));
    assert_eq!(tie.apply(&mut ctx).unwrap(),1);
    assert_eq!(ctx.scene.node(right),before.node(right));
    ctx.undo();
    let version=ctx.history.version();
    assert!(ctx.history.can_redo());
    let noop=SelectionLayoutPlan::prepare(&ctx,Op::GapY { gap:0.,anchor:Anchor::Center }).unwrap();
    assert_eq!(noop.apply(&mut ctx).unwrap(),0);
    assert_eq!(ctx.history.version(),version);
    assert!(ctx.history.can_redo());
    ctx.scene.node_mut(right).unwrap().position.x=f32::MAX as f64;
    ctx.selection.set(Selection::Nodes(vec![left,center,right]));
    assert!(SelectionLayoutPlan::prepare(&ctx, Op::GapX {gap:f32::MAX as f64, anchor:Anchor::Start}).is_err());
}

fn real_mesh_layout_editor(root: std::path::PathBuf) -> EditorContext {
    use cocos_editor_rs::{domain::asset::{AssetTypeTable,AssetTypeDecl}, infrastructure::fs_repos::{FsAssetRepository,FsSceneRepository,ProjectPaths}};
    let paths=ProjectPaths {root};
    let types=AssetTypeTable {types:[("scene","scene"),("model","mesh")].into_iter().map(|(id,ext)| AssetTypeDecl {
        id:id.into(), label:id.into(), extensions:vec![ext.into()], icon:String::new(), color:None
    }).collect()};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository {paths:paths.clone()}),
        Box::new(FsAssetRepository {paths,types,max_entries:100}));
    ctx.refresh_assets();ctx.open_scene(LAYOUT_SCENE_URL);ctx
}

#[test]
fn mesh_bounds_alignment_uses_indexed_geometry_scale_and_z_rotation() {
    use cocos_editor_rs::application::{Selection,layout_import::{SelectionLayoutAnchor as Anchor,SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
    let (left,center,right)=(NodeId(4),NodeId(6),NodeId(8));
    ctx.scene.node_mut(left).unwrap().rotation.z=90.;
    ctx.selection.set(Selection::Nodes(vec![left,center]));
    let original=ctx.scene.clone();
    // Left rotated x extent = +/- 6*0.72. Center extent = +/- 3.6.
    let p=SelectionLayoutPlan::prepare(&ctx,Op::BoundsX {anchor:Anchor::Start}).unwrap();
    assert_eq!(p.bounds().len(),2);
    assert_eq!(p.changes().len(),1);
    let wanted=-7.-6.*0.72+3.6;
    assert!((p.changes()[0].after.x-wanted).abs()<1e-6);
    assert_eq!(ctx.scene,original);
    assert_eq!(p.apply(&mut ctx).unwrap(),1);
    assert!((ctx.scene.node(center).unwrap().position.x-wanted).abs()<1e-6);
    assert_eq!(ctx.scene.node(left),original.node(left));
    assert_eq!(ctx.scene.node(right),original.node(right));
    ctx.undo();assert_eq!(ctx.scene,original);
    ctx.scene.node_mut(left).unwrap().rotation.x=10.;
    assert!(SelectionLayoutPlan::prepare(&ctx,Op::BoundsX {anchor:Anchor::End}).is_err());
}

#[test]
fn mesh_bounds_plan_rejects_changed_asset_even_when_preview_was_valid() {
    use cocos_editor_rs::application::{Selection,layout_import::{SelectionLayoutAnchor as Anchor,SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    use std::fs;
    let root=std::env::temp_dir().join(format!("cocos-bounds-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fs::create_dir(&root).unwrap();let _guard=Cleanup(root.clone());
    fs::create_dir_all(root.join("assets/scenes")).unwrap();
    let sample=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
    for rel in ["assets/scenes/runtime-shared-mesh.scene","assets/crystal.mesh"] {
        fs::copy(sample.join(rel),root.join(rel)).unwrap();
    }
    let mut ctx=real_mesh_layout_editor(root.clone());
    ctx.selection.set(Selection::Nodes(vec![NodeId(4),NodeId(6)]));
    let original=ctx.scene.clone();
    let plan=SelectionLayoutPlan::prepare(&ctx,Op::BoundsY {anchor:Anchor::End}).unwrap();
    let group=SelectionLayoutPlan::prepare(&ctx,Op::GroupCenterY {target:1.}).unwrap();
    let file=root.join("assets/crystal.mesh");
    let bytes=fs::read_to_string(&file).unwrap();
    // Valid JSON, different bytes; exact recheck must reject independent of mtime.
    fs::write(&file,format!("{bytes} ")).unwrap();
    assert!(plan.apply(&mut ctx).is_err());
    assert!(group.apply(&mut ctx).is_err());
    assert_eq!(ctx.scene,original);
    assert!(ctx.history.is_empty());
    fs::write(file,"bad mesh").unwrap();
    assert!(SelectionLayoutPlan::prepare(&ctx,Op::BoundsY {anchor:Anchor::End}).is_err());
}

#[test]
fn mesh_edge_gap_uses_geometry_and_group_anchors() {
    use cocos_editor_rs::application::{Selection,layout_import::{SelectionLayoutAnchor as Anchor,SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::{NodeId,Vec3};
    for anchor in Anchor::ALL {
        let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
        let ids=[NodeId(4),NodeId(6),NodeId(8)];
        // Overlapping original bounds; the widest middle owner defines the
        // group's end, not the last owner in minimum-edge order.
        ctx.scene.node_mut(ids[0]).unwrap().position=Vec3::new(-6.,2.,1.);
        ctx.scene.node_mut(ids[0]).unwrap().rotation.z=90.;
        ctx.scene.node_mut(ids[1]).unwrap().scale.x=3.;
        ctx.scene.node_mut(ids[1]).unwrap().position=Vec3::new(0.,-3.,2.);
        ctx.scene.node_mut(ids[2]).unwrap().position=Vec3::new(4.,1.,3.);
        let original=ctx.scene.clone();
        let selected=Selection::Nodes(vec![ids[2],ids[0],ids[1]]);
        ctx.selection.set(selected.clone());
        let p=SelectionLayoutPlan::prepare(&ctx,Op::EdgeGapX {gap:1.5,anchor}).unwrap();
        let bounds=p.bounds();
        assert_eq!(bounds.len(),3);
        let mut order=bounds.iter().collect::<Vec<_>>();
        order.sort_by(|a,b|a.before.min.x.partial_cmp(&b.before.min.x).unwrap().then(a.node.cmp(&b.node)));
        for pair in order.windows(2) {
            assert!((pair[1].after.min.x-pair[0].after.max.x-1.5).abs()<1e-8);
        }
        let old_min=bounds.iter().map(|b|b.before.min.x).fold(f64::INFINITY,f64::min);
        let old_max=bounds.iter().map(|b|b.before.max.x).fold(f64::NEG_INFINITY,f64::max);
        let new_min=order[0].after.min.x;
        let new_max=order.last().unwrap().after.max.x;
        let error=match anchor {Anchor::Start=>new_min-old_min,Anchor::Center=>(new_min+new_max-old_min-old_max)*0.5,Anchor::End=>new_max-old_max};
        assert!(error.abs()<1e-8);
        let mut expected=original.clone();
        for change in p.changes() {expected.node_mut(change.node).unwrap().position=change.after;}
        assert_eq!(ctx.scene,original);
        assert!(p.apply(&mut ctx).unwrap()>0);
        assert_eq!(ctx.scene,expected);
        assert_eq!(ctx.selection.current(),&selected);
        assert_eq!(ctx.history.len(),1);
        ctx.undo();assert_eq!(ctx.scene,original);
        ctx.redo();assert_eq!(ctx.scene,expected);
    }
}

#[test]
fn mesh_edge_gap_zero_ties_and_validation() {
    use cocos_editor_rs::application::{Selection,layout_import::{SelectionLayoutAnchor as Anchor,SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
    let (left,right)=(NodeId(4),NodeId(8));
    ctx.selection.set(Selection::Nodes(vec![right,left]));
    for gap in [-1.,f64::NAN,f64::INFINITY,f64::MAX] {
        assert!(SelectionLayoutPlan::prepare(&ctx,Op::EdgeGapY{gap,anchor:Anchor::Start}).is_err());
    }
    let p=SelectionLayoutPlan::prepare(&ctx,Op::EdgeGapY{gap:0.,anchor:Anchor::Start}).unwrap();
    let bounds=p.bounds();
    assert_eq!(bounds[0].node,left);
    assert_eq!(bounds[1].node,right);
    assert!((bounds[0].after.max.y-bounds[1].after.min.y).abs()<1e-9);
    assert_eq!(bounds[0].before,bounds[0].after);
    assert_eq!(p.apply(&mut ctx).unwrap(),1);
    let version=ctx.history.version();
    let no_op=SelectionLayoutPlan::prepare(&ctx,Op::EdgeGapY{gap:0.,anchor:Anchor::Start}).unwrap();
    assert_eq!(no_op.apply(&mut ctx).unwrap(),0);
    assert_eq!(ctx.history.version(),version);
    ctx.scene.node_mut(left).unwrap().rotation.y=30.;
    assert!(SelectionLayoutPlan::prepare(&ctx,Op::EdgeGapY{gap:2.,anchor:Anchor::Center}).is_err());
}

#[test]
fn mesh_edge_distribution_keeps_group_extremes_and_equal_gaps() {
    use cocos_editor_rs::application::{Selection,layout_import::{SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::{NodeId,Vec3};
    for op in [Op::DistributeEdgesX,Op::DistributeEdgesY] {
        let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
        let ids=[NodeId(4),NodeId(6),NodeId(8)];
        ctx.scene.node_mut(ids[0]).unwrap().position=Vec3::new(-20.,-24.,1.);
        ctx.scene.node_mut(ids[0]).unwrap().rotation.z=90.;
        ctx.scene.node_mut(ids[1]).unwrap().position=Vec3::new(-5.,-2.,2.);
        ctx.scene.node_mut(ids[2]).unwrap().position=Vec3::new(20.,24.,3.);
        let original=ctx.scene.clone();
        let selected=Selection::Nodes(vec![ids[2],ids[1],ids[0]]);
        ctx.selection.set(selected.clone());
        let plan=SelectionLayoutPlan::prepare(&ctx,op).unwrap();
        assert_eq!(plan.bounds().len(),3);
        let b=plan.bounds();
        let interval=|v:cocos_editor_rs::domain::static_mesh::MeshBounds| if op==Op::DistributeEdgesX {(v.min.x,v.max.x)} else {(v.min.y,v.max.y)};
        let (min,max)=(interval(b[0].before).0,interval(b[2].before).1);
        assert_eq!(interval(b[0].after).0,min);
        assert_eq!(interval(b[2].after).1,max);
        let a=interval(b[1].after).0-interval(b[0].after).1;
        let c=interval(b[2].after).0-interval(b[1].after).1;
        assert!(a>0. && (a-c).abs()<1e-8);
        assert_eq!(ctx.scene,original);
        assert_eq!(plan.apply(&mut ctx).unwrap(),1);
        assert_eq!(ctx.scene.node(ids[0]),original.node(ids[0]));
        assert_eq!(ctx.scene.node(ids[2]),original.node(ids[2]));
        assert_eq!(ctx.selection.current(),&selected);
        assert_eq!(ctx.history.len(),1);
        ctx.undo();assert_eq!(ctx.scene,original);
        ctx.redo();assert_eq!(ctx.history.len(),1);
    }
}

#[test]
fn mesh_edge_distribution_rejects_insufficient_span_without_destroying_redo() {
    use cocos_editor_rs::application::{Selection,layout_import::{SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
    let ids=[NodeId(4),NodeId(6),NodeId(8)];
    // All three overlap: the original Y span cannot contain their widths.
    ctx.selection.set(Selection::Nodes(ids.to_vec()));
    let original=ctx.scene.clone();
    SelectionLayoutPlan::prepare(&ctx,Op::AlignX).unwrap().apply(&mut ctx).unwrap();
    ctx.undo();
    let version=ctx.history.version();
    assert!(ctx.history.can_redo());
    assert!(SelectionLayoutPlan::prepare(&ctx,Op::DistributeEdgesY).is_err());
    assert_eq!(ctx.scene,original);
    assert_eq!(ctx.history.version(),version);
    assert!(ctx.history.can_redo());
    ctx.selection.set(Selection::Nodes(ids[..2].to_vec()));
    assert!(SelectionLayoutPlan::prepare(&ctx,Op::DistributeEdgesX).is_err());
}

#[test]
fn mesh_group_center_translates_all_owners_to_absolute_bounds_center() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::{NodeId,Vec3};
    for (op,x_axis,target) in [
        (Op::GroupCenterX { target: -4.25 },true,-4.25),
        (Op::GroupCenterY { target: 2.5 },false,2.5),
    ] {
        let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
        let (left,center,right)=(NodeId(4),NodeId(6),NodeId(8));
        ctx.scene.node_mut(left).unwrap().position=Vec3::new(-10.,-6.,1.);
        ctx.scene.node_mut(left).unwrap().rotation.z=90.;
        ctx.scene.node_mut(center).unwrap().position=Vec3::new(3.,4.,2.);
        let selected=Selection::Nodes(vec![center,left]);
        ctx.selection.set(selected.clone());
        let before=ctx.scene.clone();
        let plan=SelectionLayoutPlan::prepare(&ctx,op).unwrap();
        assert_eq!(plan.changes().len(),2);
        let bounds=plan.bounds();
        let interval=|v:cocos_editor_rs::domain::static_mesh::MeshBounds| if x_axis {(v.min.x,v.max.x)} else {(v.min.y,v.max.y)};
        let (min,max)=bounds.iter().map(|b|interval(b.after)).fold((f64::INFINITY,f64::NEG_INFINITY),|(lo,hi),(l,h)|(lo.min(l),hi.max(h)));
        assert!((min+(max-min)*0.5-target).abs()<1e-8);
        let coord=|v:Vec3|if x_axis {v.x}else{v.y};
        let delta=coord(plan.changes()[0].after)-coord(plan.changes()[0].before);
        assert!((coord(plan.changes()[1].after)-coord(plan.changes()[1].before)-delta).abs()<1e-8);
        let mut expected=before.clone();
        for c in plan.changes() {
            let p=if x_axis {Vec3::new(c.before.x+delta,c.before.y,c.before.z)} else {Vec3::new(c.before.x,c.before.y+delta,c.before.z)};
            assert!((coord(c.after)-coord(p)).abs()<1e-8);
            assert_eq!(if x_axis {c.after.y} else {c.after.x},if x_axis {p.y} else {p.x});
            assert_eq!(c.after.z,p.z);
            expected.node_mut(c.node).unwrap().position=c.after;
        }
        assert_eq!(ctx.scene,before);
        assert!(ctx.history.is_empty());
        assert_eq!(plan.apply(&mut ctx).unwrap(),2);
        assert_eq!(ctx.scene,expected);
        assert_eq!(ctx.scene.node(right),before.node(right));
        assert_eq!(ctx.selection.current(),&selected);
        assert_eq!(ctx.history.len(),1);
        ctx.undo();assert_eq!(ctx.scene,before);
        ctx.redo();assert_eq!(ctx.scene,expected);
    }
}

#[test]
fn mesh_group_center_validation_and_noop_keep_history() {
    use cocos_editor_rs::application::{Selection, layout_import::{SelectionLayoutOperation as Op,SelectionLayoutPlan}};
    use cocos_editor_rs::domain::NodeId;
    let mut ctx=real_mesh_layout_editor(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project"));
    ctx.selection.set(Selection::Nodes(vec![NodeId(4),NodeId(8)]));
    let original=ctx.scene.clone();
    for target in [f64::NAN,f64::INFINITY,f64::MAX,f32::MAX as f64] {
        assert!(SelectionLayoutPlan::prepare(&ctx,Op::GroupCenterX{target}).is_err());
    }
    // Symmetric left/right owners: aggregate center X is exactly zero.
    let plan=SelectionLayoutPlan::prepare(&ctx,Op::GroupCenterX{target:0.}).unwrap();
    assert!(plan.changes().is_empty());
    let version=ctx.history.version();
    assert_eq!(plan.apply(&mut ctx).unwrap(),0);
    assert_eq!(ctx.history.version(),version);
    let stale=SelectionLayoutPlan::prepare(&ctx,Op::GroupCenterX{target:1.}).unwrap();
    ctx.selection.set(Selection::Nodes(vec![NodeId(4),NodeId(6)]));
    assert!(stale.apply(&mut ctx).is_err());
    assert_eq!(ctx.scene,original);
    assert!(ctx.history.is_empty());
}

#[test]
fn quick_open_assets_uses_exact_identity_and_parks_dirty_scene() {
    use cocos_editor_rs::application::{messages::{MessageRouter,register_builtin},commands::{SetNodeField,NodeField},Selection};
    use cocos_editor_rs::domain::NodeId;
    use serde_json::json;
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
    let mut ctx=real_mesh_layout_editor(root);
    let mut router=MessageRouter::default();register_builtin(&mut router);
    let scene=ctx.assets.iter().find(|a|a.url==LAYOUT_SCENE_URL).unwrap().clone();
    let other=ctx.assets.iter().find(|a|a.asset_type=="scene" && a.url!=scene.url).unwrap().clone();
    let asset=ctx.assets.iter().find(|a|a.url.ends_with("/crystal.mesh")).unwrap().clone();
    let original=ctx.scene.clone();
    ctx.post("quick-open-asset",json!({"url":other.url,"uuid":scene.uuid}));
    router.pump(&mut ctx);
    assert_eq!(ctx.scene,original);
    ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Dirty Left".into()))));
    let dirty=ctx.scene.clone();
    let original_id=ctx.active_scene_document_id();
    ctx.post("quick-open-asset",json!({"url":other.url,"uuid":other.uuid}));
    router.pump(&mut ctx);
    assert_eq!(ctx.scene_url.as_deref(),Some(other.url.as_str()));
    assert!(!ctx.history.is_dirty());
    assert!(ctx.activate_scene_document(original_id));
    assert_eq!(ctx.scene,dirty);
    assert!(ctx.history.is_dirty());
    ctx.post("quick-open-asset",json!({"url":asset.url,"uuid":asset.uuid}));
    router.pump(&mut ctx);
    assert_eq!(ctx.selection.current(),&Selection::Asset(asset.url.clone()));
    assert_eq!(ctx.scene,dirty);
    assert!(ctx.history.is_dirty());
    ctx.undo();
    ctx.post("quick-open-asset",json!({"url":other.url,"uuid":other.uuid}));
    router.pump(&mut ctx);
    assert_eq!(ctx.scene_url.as_deref(),Some(other.url.as_str()));
    assert!(ctx.history.is_empty());
}

#[test]
fn quick_open_recent_history_persists_per_project_without_project_writes() {
    use cocos_editor_rs::application::{palette,ports::SettingsStore,settings::SettingsScope};
    use cocos_editor_rs::infrastructure::fs_repos::{FsSettingsStore,ProjectPaths};
    use serde_json::json;
    use std::fs;
    let sample=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
    let temp=std::env::temp_dir().join(format!("cocos-recent-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fs::create_dir_all(&temp).unwrap();let _cleanup=Cleanup(temp.clone());
    let make=|root|FsSettingsStore{user_dir:temp.clone(),project:ProjectPaths{root}};
    let mut ctx=real_mesh_layout_editor(sample.clone());
    ctx.set_settings_store(Box::new(make(sample.clone())));
    let a=ctx.assets.iter().find(|a|a.url.ends_with("/crystal.mesh")).unwrap().clone();
    assert!(palette::open_asset(&mut ctx,&json!({"uuid":"wrong","url":a.url})).is_err());
    assert!(ctx.recent_assets().is_empty());
    palette::open_asset(&mut ctx,&json!({"uuid":a.uuid,"url":a.url})).unwrap();
    assert_eq!(ctx.recent_assets()[0].url,a.url);
    assert!(ctx.history.is_empty());
    let mut reopened=real_mesh_layout_editor(sample.clone());
    reopened.set_settings_store(Box::new(make(sample.clone())));reopened.load_settings();
    assert_eq!(reopened.recent_assets(),ctx.recent_assets());
    let entries=palette::assets(&reopened);
    assert_eq!(palette::rank(&entries,"",80)[0].detail,a.url);
    assert!(make(temp.join("other-project")).load(SettingsScope::RecentAssets).is_none());
    reopened.assets.retain(|asset|asset.url!=a.url);
    assert!(palette::assets(&reopened).iter().all(|entry|entry.recent_rank.is_none()));
    reopened.clear_recent_assets();
    let mut fresh=real_mesh_layout_editor(sample.clone());
    fresh.set_settings_store(Box::new(make(sample)));fresh.load_settings();
    assert!(fresh.recent_assets().is_empty());
}

#[test]
fn animation_draft_undo_roundtrip_and_detached_preview() {
    use cocos_editor_rs::{domain::{animation::{Animation,Clip,Track,Key,Interpolation,Property},Vec3},application::animation};
    let (mut ctx,_,_)=editor(MemScenes::default());
    let id=ctx.scene.create_node(ctx.scene.root,"Animated",None).unwrap();
    let before=ctx.scene.clone();
    let mut set=Animation::default();set.start="Move".into();
    set.clips.push(Clip{name:"Move".into(),duration:2.,looping:true,markers:vec![],
      tracks:vec![Track{target:id,property:Property::Position,keys:vec![
        Key{time:0.,value:Vec3::ZERO,interpolation:Interpolation::Linear},
        Key{time:2.,value:Vec3::new(8.,4.,2.),interpolation:Interpolation::Smooth}]}]});
    let pose=set.preview(&ctx.scene,"Move",1.).unwrap();
    assert_eq!(pose.node(id).unwrap().position,Vec3::new(4.,2.,1.));assert_eq!(ctx.scene,before);
    let epoch=ctx.scene_document_epoch();
    assert!(animation::apply(&mut ctx,epoch+1,&before.animation,set.clone()).is_err());
    animation::apply(&mut ctx,epoch,&before.animation,set.clone()).unwrap();
    assert_eq!(ctx.history.len(),1);assert_eq!(ctx.scene.animation,set);
    let text=serde_json::to_string(&ctx.scene).unwrap();
    let saved:Scene=serde_json::from_str(&text).unwrap();assert_eq!(saved,ctx.scene);saved.validate_loaded_graph().unwrap();
    ctx.undo();assert_eq!(ctx.scene,before);ctx.redo();assert_eq!(ctx.scene,saved);
    let mut invalid=set.clone();invalid.clips[0].tracks[0].keys[1].time=0.;
    assert!(animation::apply(&mut ctx,epoch,&set,invalid).is_err());assert_eq!(ctx.scene,saved);
    let mut missing=set.clone();missing.clips[0].tracks[0].target=cocos_editor_rs::domain::NodeId(999);
    assert!(missing.preview(&ctx.scene,"Move",1.).is_err());
}

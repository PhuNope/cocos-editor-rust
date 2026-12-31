//! Explicit combined native-event Web production mode; does not overwrite
//! Build/web or the old module-only output. One staged publication.
use super::*;
use crate::infrastructure::native_event_package::{assemble,write_package,PackageInput};
use crate::application::build::WebModuleOutputReport;
const OWNER:&[u8]=b"cocos-native-event-production-v1\n";
const MARKER:&str=".cocos-native-event-output";
fn identity_snapshot(paths:&ProjectPaths,files:&[PathBuf])->Result<BTreeMap<String,String>,String>{
    let ids=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
    files.iter().filter(|p|!p.extension().is_some_and(|e|e.eq_ignore_ascii_case("ts")||e.eq_ignore_ascii_case("meta")))
        .map(|p|{let url=paths.to_url(p);Ok((url.clone(),ids.resolve(&url)?))}).collect()
}
pub(super) fn publish(builder:&FsBuilder,input:&BuildInput,opts:&BuildOptions,compiler:&NodeWebCompiler,control:&BuildControl)->Result<BuildReport,String>{
    let start=Instant::now();
    let cfg=opts.web_modules.as_ref().ok_or("Missing EV5 production profile")?;
    if !opts.native_event_production()||opts.preview||opts.platform!="web"{return Err("Invalid EV5 native production mode".into())}
    control.advance(BuildStage::Enumerating)?;
    let destination=builder.paths.root.join("build/web-native-events");
    let tx=StagedOutput::begin(&destination)?;
    if destination.exists()&&crate::infrastructure::web_compilation::read_plain(&destination.join(MARKER),128).ok().as_deref()!=Some(OWNER){
        return Err("Refusing to replace unowned EV5 output directory".into())
    }
    let mut files=Vec::new();let mut ignored=Vec::new();walk(&builder.paths.assets_dir(),&mut files,&mut ignored,control)?;files.sort();
    crate::domain::signals::retired_admission::reject_scene(input.scene)?;
    for path in files.iter().filter(|p|authored_data(p)){let raw=crate::infrastructure::web_compilation::read_plain(path,16*1024*1024)?;crate::domain::signals::retired_admission::reject_payload(&raw).map_err(|e|format!("{}: {e}",path.display()))?;}
    let identities=identity_snapshot(&builder.paths,&files)?;
    let discovery=files.iter().filter_map(|p|p.strip_prefix(&builder.paths.root).ok().map(|s|s.to_string_lossy().replace('\\',"/")))
        .filter(|p|p.ends_with(".ts")&&!p.ends_with(".d.ts")).collect::<Vec<_>>();
    control.advance(BuildStage::NativePreflight)?;
    control.advance(BuildStage::SemanticPreflight)?;
    let defines=opts.effective_defines().into_iter().collect::<Vec<_>>();
    let mut pending=compiler.compile(&builder.paths.root,cfg.entries.clone(),WebCompileOptions{
        declarations:cfg.declarations.clone(),defines:defines.clone(),native_events:true,discovery},control)?;
    let compiled=pending.compilation();
    let native=prepare_native(&builder.paths,input,&files,opts,Some(&compiled.index))?;
    let startup=native.startup_uuid.as_deref().ok_or("EV5 missing startup native scene")?;
    let package=assemble(PackageInput{index:&compiled.index,fingerprint:&compiled.fingerprint,optimized:compiled.report.optimized,
        code:&compiled.code,source_map:&compiled.source_map,startup,host_classes:&native.host_classes,imports:&native.managed_imports})?;
    control.advance(BuildStage::WritingArtifacts)?;
    write_package(tx.stage(),&package)?;
    fs::write(tx.stage().join(MARKER),OWNER).map_err(|e|e.to_string())?;
    let startup_path=destination.join(format!("import/{}/{}.json",&startup[..2],startup));
    let report=BuildReport{out_dir:destination.clone(),defines,editor_folders_skipped:ignored.len(),
        scenes:native.managed_imports.iter().filter(|(_,t)|t.first().is_some_and(|r|r["__type__"]=="cc.SceneAsset")).count(),
        native_scene:Some(startup_path),native_prefabs:native.managed_imports.iter().filter(|(_,t)|t.first().is_some_and(|r|r["__type__"]=="cc.Prefab"))
            .map(|(id,_)|destination.join(format!("import/{}/{}.json",&id[..2],id))).collect(),
        native_scriptables:native.managed_imports.iter().filter(|(_,t)|t.first().is_some_and(|r|r["__type__"]=="cc.ManagedScriptableAsset"))
            .map(|(id,_)|destination.join(format!("import/{}/{}.json",&id[..2],id))).collect(),
        web_modules:Some(WebModuleOutputReport{out_dir:destination.clone(),bundle:destination.join("bundle.mjs"),source_map:destination.join("bundle.mjs.map"),
            fingerprint:compiled.fingerprint.clone(),classes:compiled.index.classes().count(),entries:compiled.report.entries.clone()}),
        semantic_preflight:Some(SemanticPreflightReport{fingerprint:compiled.fingerprint.clone(),classes:compiled.index.classes().count(),managed_candidates:compiled.index.classes().filter(|c|c.managed_eligible).count()}),
        warnings:vec!["EV5 compiled native event package: use loader.mjs with a matching initialized compiled Cocos Web engine host/import map. No TypeScript compiler in the player; external/native asset package delivery is EV6.".into()],
        millis:start.elapsed().as_millis(),..Default::default()};
    // Revalidate the exact same target compiler request, persistent IDs, asset
    // membership, identity map and native source observations before publication.
    pending.revalidate(compiler,control)?;
    let mut fresh=Vec::new();let mut skip=Vec::new();walk(&builder.paths.assets_dir(),&mut fresh,&mut skip,control)?;fresh.sort();
    if files!=fresh||identities!=identity_snapshot(&builder.paths,&fresh)?{return Err("EV5 asset membership or identity changed; previous output retained".into())}
    for (path,expected) in native.observed{
        let current=match fs::symlink_metadata(&path){Ok(_)=>Some(bytes_hash(&crate::infrastructure::web_compilation::read_plain(&path,16*1024*1024)?)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.to_string())};
        if current!=expected{return Err("EV5 native sources changed; previous output retained".into())}
    }
    control.advance(BuildStage::Publishing)?;
    pending.accept_ids(control)?;
    tx.publish()?;drop(pending);Ok(report)
}

#[cfg(test)]
#[test]
#[ignore="requires exact EV5 compiler fixture and pinned Node host"]
fn ev5_actual_production_build_publish_and_rollback(){
    use crate::{application::build::{BuildMode,WebModuleBuildOptions},domain::{Scene,NodeId,ComponentId,Component,Value,
        semantic::{SemanticDocument,SemanticIndex,managed_authoring::GraphDraft,managed_document::{OwnerScope,WireValue},managed_prefab},
        signals::{event_authoring as author,serializable_event as ev},prefab::PrefabAsset,scriptable::ScriptableAsset},
        infrastructure::host_process::RunDirectory};
    let fixture=PathBuf::from(std::env::var_os("COCOS_EV5_FIXTURE").expect("EV5 fixture directory"));
    let index=SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(&fs::read(fixture.join("ev5-compiler/index.json")).unwrap()).unwrap()).unwrap();
    let run=RunDirectory::create().unwrap();let root=run.0.join("project");fs::create_dir_all(root.join("assets")).unwrap();
    for entry in fs::read_dir(fixture.join("ev5-project/assets")).unwrap(){let from=entry.unwrap().path();fs::copy(&from,root.join("assets").join(from.file_name().unwrap())).unwrap();}
    for name in ["cc-features.d.ts","cc-native.d.ts"]{fs::copy(fixture.join("ev5-project").join(name),root.join(name)).unwrap();}
    let cat=index.event_catalog().unwrap();
    let make=|name:&str|{
        let mut scene=Scene::new(name);let n=scene.create_node(scene.root,"Button",None).unwrap();
        let id=ComponentId(scene.alloc_id());
        let mut props=BTreeMap::from([("interactable".into(),Value::Bool(true)),("transition".into(),Value::Enum(0))]);
        let mut draft=GraphDraft::initialize(&index,"cc.Button",author::BUILTIN_SOURCE,OwnerScope::Scene,&props).unwrap();
        let WireValue::Event(doc)=draft.document.props.get_mut("clickEvent").unwrap()else{panic!()};
        let m=cat.candidates("EV5.ListenerOnly",ev::TargetKind::Static).into_iter().find(|m|m.name=="Run").unwrap();
        let mut row=author::replacement(cat,doc,None,ev::Target{kind:ev::TargetKind::Static,id:"EV5.ListenerOnly".into()},m).unwrap();
        row.arguments[0]=ev::Argument::Constant{parameter_id:m.method.parameters[0].id.clone(),value:ev::Scalar::Number(7.)};doc.bindings.push(row);
        managed_prefab::write(&mut props,&draft).unwrap();
        scene.node_mut(n).unwrap().components.push(Component{id,type_id:"cc.Button".into(),enabled:true,props});
        (scene,n,id)
    };
    let (mut scene,n,id)=make("Startup");let (secondary,_,_)=make("Secondary");
    let startup=root.join("assets/start.scene");fs::write(&startup,serde_json::to_vec(&scene).unwrap()).unwrap();
    fs::write(root.join("assets/other.scene"),serde_json::to_vec(&secondary).unwrap()).unwrap();
    let prefab=PrefabAsset::from_subtree_checked(&scene.snapshot(n).unwrap(),None).unwrap();
    fs::write(root.join("assets/button.prefab"),prefab.to_json()).unwrap();
    let mut so=GraphDraft::initialize(&index,"EV3.Config","assets/events.ts",OwnerScope::Asset,&BTreeMap::new()).unwrap();
    let WireValue::Event(doc)=so.document.props.get_mut("changed").unwrap()else{panic!()};
    let method=cat.candidates("EV3.Config",ev::TargetKind::Scriptable).into_iter().find(|m|m.name=="Add").unwrap();
    doc.bindings.push(author::replacement(cat,doc,None,ev::Target{kind:ev::TargetKind::Scriptable,id:"self".into()},method).unwrap());
    let mut props=BTreeMap::new();managed_prefab::write(&mut props,&so).unwrap();
    fs::write(root.join("assets/config.asset"),ScriptableAsset{type_id:"EV3.Config".into(),props}.to_json()).unwrap();
    let opts=BuildOptions{mode:BuildMode::Release,native_scene:true,native_prefabs:true,semantic_preflight:true,
        web_modules:Some(WebModuleBuildOptions{entries:vec!["assets/events.ts".into()],declarations:vec!["cc-features.d.ts".into(),"cc-native.d.ts".into()]}),..Default::default()};
    let builder=FsBuilder{paths:ProjectPaths{root:root.clone()}};
    let compiler=NodeWebCompiler::new(PathBuf::from(std::env::var_os("COCOS_NODE_EXECUTABLE").unwrap()),PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/semantic-index/build-stage.cjs"),std::time::Duration::from_secs(120));
    let invoke=|scene:&Scene|publish(&builder,&BuildInput{project_name:"EV5".into(),scene,scene_url:Some("db://assets/start.scene".into()),design:(640.,480.),interfaces:Default::default(),implementations:Default::default()},&opts,&compiler,&BuildControl::default());
    let first=invoke(&scene).unwrap();assert_eq!(first.scenes,2);assert_eq!(first.native_prefabs.len(),1);assert_eq!(first.native_scriptables.len(),1);
    let path=first.out_dir.join("manifest.json");let before=fs::read(&path).unwrap();let bundle=fs::read(first.out_dir.join("bundle.mjs")).unwrap();
    let manifest:serde_json::Value=serde_json::from_slice(&before).unwrap();assert_eq!(manifest["optimized"],true);assert_eq!(manifest["assets"].as_array().unwrap().len(),4);
    assert!(!first.out_dir.join("assets/events.ts").exists());assert!(!root.join("build/web").exists());
    let props=&mut scene.node_mut(n).unwrap().component_by_id_mut(id).unwrap().props;
    let mut draft=managed_prefab::read(props).unwrap().unwrap();let WireValue::Event(doc)=draft.document.props.get_mut("clickEvent").unwrap()else{panic!()};
    doc.bindings[0].method.signature_id="stale".into();managed_prefab::write(props,&draft).unwrap();fs::write(startup,serde_json::to_vec(&scene).unwrap()).unwrap();
    assert!(invoke(&scene).unwrap_err().contains("signature"));
    assert_eq!(fs::read(path).unwrap(),before);assert_eq!(fs::read(first.out_dir.join("bundle.mjs")).unwrap(),bundle);
}

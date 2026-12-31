use cocos_editor_rs::application::semantic_generation::{
    GeneratedSemanticSnapshot, SemanticGenerationService, SemanticGenerator,
};
use cocos_editor_rs::domain::semantic::{SemanticDocument, SemanticIndex, ReferenceConstraint};
use cocos_editor_rs::infrastructure::semantic_generator::NodeSemanticGenerator;
use serde_json::json;
use std::{fs, path::{Path, PathBuf}, time::Duration};

fn snapshot(ready: bool) -> GeneratedSemanticSnapshot {
    let document: SemanticDocument = serde_json::from_value(json!({
        "version":3, "typescript":"5.8.3", "bindingReady":ready,
        "classes":[], "interfaces":[], "ids":{}, "warnings":[]
    })).unwrap();
    GeneratedSemanticSnapshot {
        index: SemanticIndex::try_from(document).unwrap(),
        bindings_source: "// test binding".into(),
        fingerprint: "a".repeat(64),
    }
}

struct Fake(Result<GeneratedSemanticSnapshot, String>);
impl SemanticGenerator for Fake {
    fn generate(&self, _: &Path) -> Result<GeneratedSemanticSnapshot, String> { self.0.clone() }
    fn is_current(&self, _: &Path, fingerprint: &str) -> Result<bool, String> {
        self.0.as_ref().map(|s| s.fingerprint == fingerprint).map_err(Clone::clone)
    }
}

#[test]
fn refresh_discards_old_snapshot_and_never_serves_another_project() {
    let mut service = SemanticGenerationService::default();
    let project = Path::new("project");
    assert!(service.refresh(project, &Fake(Ok(snapshot(true)))).is_ok());
    assert!(service.has_snapshot(project));
    assert!(!service.has_snapshot(Path::new("another")));
    assert!(service.refresh(project, &Fake(Err("compiler failed".into()))).is_err());
    assert!(!service.has_snapshot(project));
    assert!(service.refresh(project, &Fake(Ok(snapshot(true)))).is_ok());
    service.invalidate();
    assert!(!service.has_snapshot(project));
}

#[test]
fn discovery_only_metadata_is_not_a_binding_snapshot() {
    let mut service = SemanticGenerationService::default();
    assert!(service.refresh(Path::new("project"), &Fake(Ok(snapshot(false)))).is_err());
    assert!(!service.has_snapshot(Path::new("project")));
}

#[test]
fn relative_tool_paths_are_rejected_before_process_execution() {
    let generator = NodeSemanticGenerator::new("node".into(), "snapshot.cjs".into(), "typescript".into(), Duration::from_secs(1));
    assert!(generator.generate(Path::new("project")).unwrap_err().contains("absolute trusted"));
}

/// Explicit CI fixture is disposable, produced by the real TypeScript roundtrip.
#[test]
#[ignore = "requires fresh COCOS_SEMANTIC_PROJECT and absolute COCOS_NODE_EXECUTABLE"]
fn real_generator_roundtrip() {
    let project = PathBuf::from(std::env::var_os("COCOS_SEMANTIC_PROJECT").expect("fresh fixture project"));
    let node = PathBuf::from(std::env::var_os("COCOS_NODE_EXECUTABLE").expect("trusted Node executable"));
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/semantic-index");
    let compiler = tools.join("node_modules/typescript");
    let generator = NodeSemanticGenerator::new(node.clone(), tools.join("snapshot.cjs"), compiler.clone(), Duration::from_secs(60));
    let mut service = SemanticGenerationService::default();
    let published = project.join("temp/generated/serialization-bindings.ts");
    let original = fs::read(&published).expect("fixture generated module");
    let first = service.refresh(&project, &generator).unwrap();
    let primary = first.index.class("Enemy").unwrap().fields.iter().find(|f| f.name == "primary").unwrap();
    assert!(matches!(primary.schema.constraint(), Some(ReferenceConstraint::Interface(_))));
    assert_eq!(first.index.managed_candidates(primary.schema.constraint().unwrap())[0].class_id, "Attack");
    // S4 uses the real compiler-produced schema, not a manually selected
    // pseudo class. Reference reuse across Record and Map shares one ID.
    {
        use cocos_editor_rs::domain::semantic::{managed_authoring::{GraphDraft,draft_value},managed_document::{OwnerScope,WireValue,RecordEntry,MapEntry},SemanticSchema};
        let owner=first.index.class("Enemy").unwrap();
        let mut d=GraphDraft::initialize(&first.index,&owner.class_id,&owner.file,OwnerScope::Scene,&Default::default()).unwrap();
        let id=d.create_object(&first.index,&primary.schema,"Attack").unwrap();
        d.document.props.insert("primary".into(),WireValue::ManagedRef(id.clone()));
        let stats=owner.fields.iter().find(|f|f.name=="stats").unwrap();
        let SemanticSchema::Record{value,..}=&stats.schema else{panic!("Expected real Record schema")};
        let mut v=draft_value(value,&first.index,0);
        let WireValue::Object(obj)=&mut v else{panic!("Expected inline Stats")};
        obj.fields.insert("strategy".into(),WireValue::ManagedRef(id.clone()));
        d.document.props.insert("stats".into(),WireValue::Record(vec![RecordEntry{key:"fire".into(),value:v}]));
        d.document.props.insert("weights".into(),WireValue::Map(vec![MapEntry{key:WireValue::ManagedRef(id.clone()),value:WireValue::Int(8.)}]));
        let (raw,checked)=d.checked(&first.index,OwnerScope::Scene).unwrap();
        assert_eq!(checked.report.managed_objects,1);
        assert_eq!(GraphDraft::parse(&raw,&owner.class_id,&owner.file).unwrap().ref_counts()[&id],3);
    }

    let source = first.bindings_source.clone();
    let fingerprint = first.fingerprint.clone();
    let ids = project.join("settings/interface-ids.json");
    let mapping = fs::read(&ids).unwrap();
    assert_eq!(service.refresh(&project, &generator).unwrap().bindings_source, source);
    assert_eq!(fs::read(&ids).unwrap(), mapping);
    assert_eq!(fs::read(&published).unwrap(), original);
    assert_eq!(service.checked_snapshot(&project, &generator).unwrap().unwrap().fingerprint, fingerprint);
    let game = project.join("assets/game.ts");
    let original_game = fs::read_to_string(&game).unwrap();
    fs::write(&game, format!("{original_game}\n// changed source\n")).unwrap();
    assert!(service.checked_snapshot(&project, &generator).unwrap().is_none());
    assert!(!service.has_snapshot(&project));
    assert_ne!(service.refresh(&project, &generator).unwrap().fingerprint, fingerprint);
    fs::write(&game, &original_game).unwrap();
    assert!(service.checked_snapshot(&project, &generator).unwrap().is_none());
    assert_eq!(service.refresh(&project, &generator).unwrap().fingerprint, fingerprint);

    let lock = project.join("settings/.semantic-generation.lock");
    fs::OpenOptions::new().write(true).create_new(true).open(&lock).unwrap();
    assert!(service.refresh(&project, &generator).unwrap_err().contains("generation lock"));
    assert!(!service.has_snapshot(&project));
    assert!(lock.exists());
    fs::remove_file(&lock).unwrap();

    let bad = project.join("assets/broken.ts");
    fs::OpenOptions::new().write(true).create_new(true).open(&bad).unwrap();
    fs::write(&bad, "const broken: number = 'invalid';").unwrap();
    assert!(service.refresh(&project, &generator).unwrap_err().contains("Semantic generator failed"));
    assert!(!service.has_snapshot(&project));
    assert_eq!(fs::read(&ids).unwrap(), mapping);
    assert_eq!(fs::read(&published).unwrap(), original);
    assert!(!lock.exists());
    fs::remove_file(bad).unwrap();
    assert!(service.refresh(&project, &generator).is_ok());

    let slow = project.join("slow-generator.cjs");
    fs::write(&slow, "setInterval(() => {}, 1000);").unwrap();
    let timed = NodeSemanticGenerator::new(node, slow.clone(), compiler, Duration::from_millis(100));
    assert!(service.refresh(&project, &timed).unwrap_err().contains("timed out"));
    assert!(!lock.exists());
    assert!(!service.has_snapshot(&project));
    fs::remove_file(slow).unwrap();
}

#[test]
fn checked_snapshot_invalidates_mismatched_or_failed_verification() {
    let project = Path::new("project");
    let mut service = SemanticGenerationService::default();
    let good = Fake(Ok(snapshot(true)));
    service.refresh(project, &good).unwrap();
    assert!(service.checked_snapshot(project, &good).unwrap().is_some());
    let mut changed = snapshot(true);
    changed.fingerprint = "b".repeat(64);
    assert!(service.checked_snapshot(project, &Fake(Ok(changed))).unwrap().is_none());
    assert!(!service.has_snapshot(project));
    service.refresh(project, &good).unwrap();
    assert!(service.checked_snapshot(project, &Fake(Err("failed check".into()))).is_err());
    assert!(!service.has_snapshot(project));
    let mut invalid = snapshot(true);
    invalid.fingerprint = "bad".into();
    assert!(service.refresh(project, &Fake(Ok(invalid))).is_err());
}

#[test]
fn pre_cancelled_generator_does_not_start_or_create_settings() {
    use cocos_editor_rs::application::build::BuildControl;
    let control = BuildControl::default();
    assert!(control.cancel());
    let generator = NodeSemanticGenerator::new("node".into(), "tool".into(), "ts".into(), Duration::from_secs(1))
        .with_control(control);
    assert_eq!(generator.generate(Path::new("unused")).unwrap_err(), "Build cancelled");
}

#[test]
#[ignore = "requires trusted absolute COCOS_NODE_EXECUTABLE and installed compiler"]
fn real_generator_cancellation() {
    use cocos_editor_rs::application::build::BuildControl;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};
    let node = PathBuf::from(std::env::var_os("COCOS_NODE_EXECUTABLE").expect("trusted Node"));
    let compiler = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/semantic-index/node_modules/typescript");
    let project = std::env::temp_dir().join(format!("cocos-cancel-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&project).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    let _cleanup = Cleanup(project.clone());
    fs::write(project.join("tsconfig.json"), "{}").unwrap();
    let tool = project.join("slow.cjs");
    // Signal only after the process actually starts and reveal its staging
    // directory so the test verifies cleanup, not merely a cancelled request.
    fs::write(&tool, "const fs=require('node:fs'); fs.writeFileSync('started.txt',process.argv[4]); setInterval(()=>{},1000);").unwrap();
    for check_only in [false, true] {
        let marker = project.join("started.txt");
        let control = BuildControl::default();
        let generator = NodeSemanticGenerator::new(node.clone(), tool.clone(), compiler.clone(), Duration::from_secs(30))
            .with_control(control.clone());
        let root = project.clone();
        let worker = std::thread::spawn(move || {
            if check_only { generator.is_current(&root, &"a".repeat(64)).map(|_| ()) }
            else { generator.generate(&root).map(|_| ()) }
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        let stage = loop {
            if let Ok(value) = fs::read_to_string(&marker) {
                if !value.is_empty() { break PathBuf::from(value); }
            }
            if Instant::now() >= deadline {
                control.cancel();
                let _ = worker.join();
                panic!("Node process did not start");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let lock = project.join("settings/.semantic-generation.lock");
        assert!(lock.exists());
        let cancelled_at = Instant::now();
        assert!(control.cancel());
        let error = worker.join().unwrap().unwrap_err();
        assert!(error.contains("Build cancelled"), "{error}");
        assert!(cancelled_at.elapsed() < Duration::from_secs(10));
        assert!(!lock.exists());
        assert!(!stage.exists());
        fs::remove_file(marker).unwrap();
    }
}

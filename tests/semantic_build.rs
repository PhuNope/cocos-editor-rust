use cocos_editor_rs::application::build::{BuildInput, BuildOptions, Builder};
use cocos_editor_rs::application::semantic_generation::{GeneratedSemanticSnapshot, SemanticGenerator};
use cocos_editor_rs::domain::{Scene, semantic::{SemanticDocument, SemanticIndex}};
use cocos_editor_rs::infrastructure::{build::FsBuilder, fs_repos::ProjectPaths};
use std::{cell::Cell, fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};
use serde_json::json;

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "cocos-semantic-build-{}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("assets")).unwrap();
        Self(root)
    }
    fn builder(&self) -> FsBuilder { FsBuilder { paths: ProjectPaths { root: self.0.clone() } } }
}
impl Drop for Project { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn input(scene: &Scene) -> BuildInput<'_> {
    BuildInput { project_name: "Test".into(), scene, scene_url: None, design: (640.0,480.0),
        interfaces: Default::default(), implementations: Default::default() }
}

struct Fake {
    generate: Result<GeneratedSemanticSnapshot, String>,
    current: Result<bool, String>,
    calls: Cell<usize>,
}
impl SemanticGenerator for Fake {
    fn generate(&self, _: &Path) -> Result<GeneratedSemanticSnapshot, String> {
        self.calls.set(self.calls.get()+1);
        self.generate.clone()
    }
    fn is_current(&self, _: &Path, fingerprint: &str) -> Result<bool, String> {
        self.calls.set(self.calls.get()+1);
        assert_eq!(fingerprint, "a".repeat(64));
        self.current.clone()
    }
}
fn good() -> Fake {
    let dto: SemanticDocument = serde_json::from_value(json!({
        "version":3,"typescript":"5.8.3","bindingReady":true,
        "classes":[],"interfaces":[],"ids":{},"warnings":[]
    })).unwrap();
    Fake { generate: Ok(GeneratedSemanticSnapshot {
        index: SemanticIndex::try_from(dto).unwrap(), bindings_source: "// staged".into(),
        fingerprint: "a".repeat(64)
    }), current: Ok(true), calls: Cell::new(0) }
}

#[test]
fn legacy_build_does_not_run_generator_and_old_report_deserializes() {
    let project=Project::new();
    let scene=Scene::new("Test");
    let fake=Fake { generate: Err("not configured".into()), ..good() };
    let old_options: BuildOptions=serde_json::from_value(json!({
        "platform":"web","mode":"Debug","preview":false,"defines":[]
    })).unwrap();
    assert!(!old_options.semantic_preflight);
    assert!(old_options.web_modules.is_none());
    let report=project.builder().build_with_generator(&input(&scene),&old_options,Some(&fake)).unwrap();
    assert_eq!(fake.calls.get(),0);
    assert!(report.semantic_preflight.is_none());
    let serialized=serde_json::to_value(&report).unwrap();
    assert!(serialized.get("semantic_preflight").is_none());
    assert!(serialized.get("web_modules").is_none());
    let old: cocos_editor_rs::application::build::BuildReport=serde_json::from_value(serialized).unwrap();
    assert!(old.semantic_preflight.is_none());
}

#[test]
fn opt_in_build_and_browser_preview_report_validated_semantic_summary() {
    let project=Project::new();
    let scene=Scene::new("Test");
    let fake=good();
    for preview in [false,true] {
        let opts=BuildOptions { semantic_preflight:true,preview,..Default::default() };
        let report=project.builder().build_with_generator(&input(&scene),&opts,Some(&fake)).unwrap();
        let semantic=report.semantic_preflight.unwrap();
        assert_eq!(semantic.fingerprint,"a".repeat(64));
        assert_eq!(semantic.classes,0);
        let json: serde_json::Value=serde_json::from_slice(&fs::read(report.out_dir.join("build-report.json")).unwrap()).unwrap();
        assert_eq!(json["semantic_preflight"]["fingerprint"],semantic.fingerprint);
        assert!(report.warnings.iter().any(|w|w.contains("not activated")));
        assert!(!report.out_dir.join("scripts/__generated__/serialization-bindings.ts").exists());
        assert!(report.entry.unwrap().is_file());
    }
    assert_eq!(fake.calls.get(),4);
}

#[test]
fn missing_failed_or_stale_semantics_preserve_previous_build_and_preview() {
    let project=Project::new();
    let scene=Scene::new("Test");
    for preview in [false,true] {
        let builder=project.builder();
        let legacy=BuildOptions { preview,..Default::default() };
        let report=builder.build_with_generator(&input(&scene),&legacy,None).unwrap();
        let previous=report.out_dir.join("build-report.json");
        let original=fs::read(&previous).unwrap();
        let marker=report.out_dir.join("sentinel.txt");
        fs::write(&marker,"keep").unwrap();
        let opts=BuildOptions { semantic_preflight:true,..legacy };
        let failed=Fake { generate: Err("compiler error".into()),..good() };
        let stale=Fake { current: Ok(false),..good() };
        let check_failed=Fake { current: Err("check error".into()),..good() };
        for generator in [None,Some(&failed as &dyn SemanticGenerator),Some(&stale),Some(&check_failed)] {
            let err=builder.build_with_generator(&input(&scene),&opts,generator).unwrap_err();
            assert!(err.contains("Semantic preflight"));
            assert_eq!(fs::read(&previous).unwrap(),original);
            assert_eq!(fs::read_to_string(&marker).unwrap(),"keep");
        }
    }
}

/// Uses the disposable fixture from the TS generator acceptance step.
#[test]
#[ignore = "requires CI-generated project and configured host Node/compiler paths"]
fn real_build_preflight() {
    let root=PathBuf::from(std::env::var_os("COCOS_SEMANTIC_PROJECT").expect("fixture"));
    let builder=FsBuilder { paths: ProjectPaths { root:root.clone() } };
    let scene=Scene::new("Real preflight");
    let opts=BuildOptions { semantic_preflight:true,..Default::default() };
    let report=builder.build(&input(&scene),&opts).unwrap();
    let semantic=report.semantic_preflight.as_ref().unwrap();
    assert_eq!(semantic.classes,5);
    assert_eq!(semantic.managed_candidates,2);
    let preview=builder.build(&input(&scene),&BuildOptions { preview:true,..opts.clone() }).unwrap();
    assert_eq!(preview.semantic_preflight.as_ref().unwrap().managed_candidates,2);
    let marker=report.out_dir.join("previous.txt");
    let preview_marker=preview.out_dir.join("previous.txt");
    fs::write(&marker,"keep").unwrap();
    fs::write(&preview_marker,"keep").unwrap();
    let bad=root.join("assets/preflight-broken.ts");
    fs::OpenOptions::new().write(true).create_new(true).open(&bad).unwrap();
    fs::write(&bad,"const invalid: number = 'bad';").unwrap();
    for preview in [false,true] {
        let err=builder.build(&input(&scene),&BuildOptions{preview,..opts.clone()}).unwrap_err();
        assert!(err.contains("Semantic preflight"));
        assert!(err.contains("Semantic generator failed"));
    }
    fs::remove_file(bad).unwrap();
    assert_eq!(fs::read_to_string(marker).unwrap(),"keep");
    assert_eq!(fs::read_to_string(preview_marker).unwrap(),"keep");
}

#[test]
fn failed_artifact_write_keeps_previous_build_and_success_replaces_it() {
    let project = Project::new();
    let scene = Scene::new("Test");
    let builder = project.builder();
    for preview in [false, true] {
        let opts = BuildOptions { preview, ..Default::default() };
        let old = builder.build_with_generator(&input(&scene), &opts, None).unwrap();
        let marker = old.out_dir.join("old-only.txt");
        fs::write(&marker, "previous output").unwrap();
        let report_path = old.out_dir.join("build-report.json");
        let previous_report = fs::read(&report_path).unwrap();
        let bad = project.0.join("assets/broken.ts");
        fs::write(&bad, [0xff, 0xfe]).unwrap();
        assert!(builder.build_with_generator(&input(&scene), &opts, None).is_err());
        assert_eq!(fs::read(&report_path).unwrap(), previous_report);
        assert_eq!(fs::read_to_string(&marker).unwrap(), "previous output");
        assert!(!project.0.join("build").join(if preview { ".web-preview.publish" } else { ".web.publish" }).exists());
        fs::remove_file(bad).unwrap();
        let fresh = builder.build_with_generator(&input(&scene), &opts, None).unwrap();
        assert!(!marker.exists());
        assert_eq!(fresh.out_dir, old.out_dir);
        let persisted: cocos_editor_rs::application::build::BuildReport =
            serde_json::from_slice(&fs::read(report_path).unwrap()).unwrap();
        assert_eq!(persisted.out_dir, fresh.out_dir);
        assert_eq!(persisted.entry, fresh.entry);
        assert!(fresh.entry.unwrap().is_file());
    }
}

#[test]
fn invalid_platform_cannot_escape_build_directory() {
    let project = Project::new();
    let scene = Scene::new("Test");
    let opts = BuildOptions { platform: "../assets".into(), ..Default::default() };
    let marker = project.0.join("assets/keep.txt");
    fs::write(&marker, "source").unwrap();
    assert!(project.builder().build_with_generator(&input(&scene), &opts, None).is_err());
    assert_eq!(fs::read_to_string(marker).unwrap(), "source");
}

#[test]
fn cancelled_build_preserves_published_output() {
    use cocos_editor_rs::application::build::{BuildControl, BuildStage};
    let project = Project::new();
    let scene = Scene::new("Test");
    let builder = project.builder();
    let opts = BuildOptions::default();
    let old = builder.build(&input(&scene), &opts).unwrap();
    let marker = old.out_dir.join("keep.txt");
    fs::write(&marker, "old").unwrap();
    let control = BuildControl::default();
    assert!(control.cancel());
    assert_eq!(control.stage(), BuildStage::Cancelling);
    assert!(builder.build_with_control(&input(&scene), &opts, None, &control).is_err());
    assert_eq!(fs::read_to_string(marker).unwrap(), "old");
    assert!(!project.0.join("build/.web.publish").exists());
}

#[test]
fn cancellation_and_publication_are_mutually_exclusive() {
    use cocos_editor_rs::application::build::{BuildControl, BuildStage};
    let first = BuildControl::default();
    first.advance(BuildStage::WritingArtifacts).unwrap();
    assert!(first.cancel());
    assert!(first.advance(BuildStage::Publishing).is_err());
    let second = BuildControl::default();
    second.advance(BuildStage::Publishing).unwrap();
    assert!(!second.cancel());
    assert_eq!(second.stage(), BuildStage::Publishing);
}

#[test]
fn missing_assets_directory_fails_without_replacing_output() {
    let project = Project::new();
    let scene = Scene::new("Test");
    let builder = project.builder();
    let opts = BuildOptions::default();
    let old = builder.build(&input(&scene), &opts).unwrap();
    let marker = old.out_dir.join("keep.txt");
    fs::write(&marker, "old").unwrap();
    fs::remove_dir(project.0.join("assets")).unwrap();
    assert!(builder.build(&input(&scene), &opts).unwrap_err().contains("Cannot enumerate"));
    assert_eq!(fs::read_to_string(marker).unwrap(), "old");
}

#[test]
fn build_job_captures_scene_and_delivers_report() {
    use cocos_editor_rs::application::build::{BuildJob, BuildSnapshot};
    use std::sync::Arc;
    let project = Project::new();
    let mut scene = Scene::new("Original");
    let snapshot = BuildSnapshot::capture(&input(&scene));
    scene.name = "Edited after capture".into();
    let job = BuildJob::start(Arc::new(project.builder()), snapshot, BuildOptions::default(), false).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let report = loop {
        if let Some(result) = job.poll() { break result.unwrap(); }
        assert!(std::time::Instant::now() < deadline, "Build worker did not finish");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let built: Scene = serde_json::from_slice(&fs::read(report.out_dir.join("scenes/current.scene.json")).unwrap()).unwrap();
    assert_eq!(built.name, "Original");
}


#[test]
fn module_mode_rejects_legacy_combinations_and_reserved_destination() {
    use cocos_editor_rs::application::build::WebModuleBuildOptions;
    let project = Project::new();
    let scene = Scene::new("Test");
    let builder = project.builder();
    let module = WebModuleBuildOptions { entries: vec!["assets/main.ts".into()], declarations: vec![] };
    for options in [
        BuildOptions { web_modules: Some(module.clone()), preview:true, ..Default::default() },
        BuildOptions { web_modules: Some(module.clone()), native_scene:true, ..Default::default() },
        BuildOptions { web_modules: Some(module.clone()), native_prefabs:true, ..Default::default() },
        BuildOptions { web_modules: Some(module.clone()), semantic_preflight:true, ..Default::default() },
        BuildOptions { web_modules: Some(module), platform:"android".into(), ..Default::default() },
        BuildOptions { web_modules: Some(WebModuleBuildOptions::default()), ..Default::default() },
        BuildOptions { platform:"WEB-MODULES".into(), ..Default::default() },
    ] {
        assert!(builder.build(&input(&scene), &options).is_err());
        assert!(!project.0.join("build").exists());
        assert!(!project.0.join("settings").exists());
    }
}

#[test]
#[ignore = "requires pinned Web compiler host configuration"]
fn actual_module_build_worker() {
    use cocos_editor_rs::application::build::{BuildJob, BuildSnapshot, WebModuleBuildOptions};
    use std::{sync::Arc, time::{Duration, Instant}};
    let project = Project::new();
    let scene = Scene::new("Test");
    fs::create_dir(project.0.join("types")).unwrap();
    fs::write(project.0.join("assets/main.ts"), "import {mark} from 'cc'; mark(); export interface I {}").unwrap();
    fs::write(project.0.join("types/cc.d.ts"), "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }").unwrap();
    let options=BuildOptions { web_modules: Some(WebModuleBuildOptions {
        entries:vec!["assets/main.ts".into()],declarations:vec!["types/cc.d.ts".into()],
    }), ..Default::default() };
    let job=BuildJob::start(Arc::new(project.builder()), BuildSnapshot::capture(&input(&scene)), options.clone(),true).unwrap();
    assert!(!job.open_browser);
    let started=Instant::now();
    let report=loop {
        if let Some(result)=job.poll() { break result.unwrap(); }
        assert!(started.elapsed()<Duration::from_secs(150),"Build worker did not finish");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(report.entry.is_none());
    assert!(report.semantic_preflight.is_none());
    assert_eq!(report.scenes,0);
    assert_eq!(report.out_dir,project.0.join("build/web-modules"));
    let module=report.web_modules.as_ref().unwrap();
    assert!(module.bundle.is_file());assert!(module.source_map.is_file());
    assert_eq!(module.entries,vec!["assets/main.ts".to_owned()]);
    assert!(report.defines.contains(&"DEBUG".to_owned()));
    assert!(!project.0.join("build/web").exists());
    assert!(!project.0.join("build/web-preview").exists());
    assert!(BuildJob::start(Arc::new(project.builder()),BuildSnapshot::capture(&input(&scene)),
        BuildOptions{preview:true,..options},true).is_err());
}

#[test]
fn shader_profile_rejects_conflicts_and_unsafe_paths_before_output() {
    use cocos_editor_rs::application::build::{ShaderArtifactBuildOptions, WebModuleBuildOptions};
    let project = Project::new();
    let scene = Scene::new("Test");
    let opts = BuildOptions { platform: "linux-vulkan".into(), shader_artifacts: Some(ShaderArtifactBuildOptions::default()), ..Default::default() };
    assert!(opts.validate_module_mode().is_ok());
    let serialized = serde_json::to_vec(&opts).unwrap();
    let restored: BuildOptions = serde_json::from_slice(&serialized).unwrap();
    assert_eq!(restored.shader_artifacts.unwrap().request, "settings/shaders/request.json");
    for bad in [
        BuildOptions { preview:true, ..opts.clone() },
        BuildOptions { native_scene:true, ..opts.clone() },
        BuildOptions { semantic_preflight:true, ..opts.clone() },
        BuildOptions { web_modules:Some(WebModuleBuildOptions::default()), ..opts.clone() },
        BuildOptions { defines:vec!["EXTRA".into()], ..opts.clone() },
        BuildOptions { platform:"web".into(), ..opts.clone() },
        BuildOptions { shader_artifacts:Some(ShaderArtifactBuildOptions { request:"settings/../escape.json".into(), ..Default::default() }), ..opts.clone() },
        BuildOptions { shader_artifacts:Some(ShaderArtifactBuildOptions { source_store:"/tmp/sources".into(), ..Default::default() }), ..opts.clone() },
        BuildOptions { shader_artifacts:None, ..opts.clone() },
        BuildOptions { platform:"SHADER-ARTIFACTS".into(), ..Default::default() }
    ] {
        assert!(project.builder().build(&input(&scene), &bad).is_err());
        assert!(!project.0.join("build").exists());
    }
    assert!(project.builder().build(&input(&scene), &opts).is_err()); // missing request
    assert!(!project.0.join("build").exists());
}

#[test]
#[ignore = "requires pinned Engine CLI and Vulkan compiler fixture"]
fn actual_shader_build_worker() {
    use cocos_editor_rs::application::build::{BuildJob, BuildSnapshot, ShaderArtifactBuildOptions};
    use std::{sync::Arc, time::{Duration, Instant}};
    let project = Project::new();
    let scene = Scene::new("Test");
    let fixture = std::path::PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap());
    let settings = project.0.join("settings/shaders");
    fs::create_dir_all(settings.join("sources")).unwrap();
    fs::copy(fixture.join("request.json"), settings.join("request.json")).unwrap();
    for entry in fs::read_dir(fixture.join("sources")).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), settings.join("sources").join(entry.file_name())).unwrap();
    }
    let options = BuildOptions { platform:"linux-vulkan".into(), shader_artifacts:Some(ShaderArtifactBuildOptions::default()), ..Default::default() };
    let execute = || {
        let job = BuildJob::start(Arc::new(project.builder()), BuildSnapshot::capture(&input(&scene)), options.clone(), true).unwrap();
        assert!(!job.open_browser);
        let started = Instant::now();
        loop {
            if let Some(result) = job.poll() { break result; }
            assert!(started.elapsed() < Duration::from_secs(150), "Shader worker timed out");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let report = execute().unwrap();
    assert!(report.entry.is_none());
    assert!(report.web_modules.is_none());
    assert_eq!(report.scenes,0);
    let shader = report.shader_artifacts.unwrap();
    assert_eq!(shader.out_dir,project.0.join("build/shader-artifacts"));
    assert!(!shader.summary.runtime_qualified);
    let previous = fs::read(&shader.manifest).unwrap();
    let second = execute().unwrap().shader_artifacts.unwrap();
    assert_eq!(second.summary.metrics.cache_hits,1);
    assert_eq!(second.summary.manifest_sha256,shader.summary.manifest_sha256);
    fs::write(settings.join("request.json"),b"{}").unwrap();
    assert!(execute().is_err());
    assert_eq!(fs::read(&shader.manifest).unwrap(),previous);
    assert!(!project.0.join("build/web").exists());
    assert!(!project.0.join("build/.shader-artifacts.publish").exists());
}


#[test]
#[ignore = "requires pinned Engine CLI and Vulkan compiler fixture"]
fn actual_shader_batch_build_worker(){
    use cocos_editor_rs::application::{build::{BuildJob,BuildSnapshot},shader_batch::ShaderBatchBuildOptions};
    use std::{sync::Arc,time::{Duration,Instant}};
    let project=Project::new();
    let fixture=std::path::PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap());
    let catalog:serde_json::Value=serde_json::from_slice(&fs::read(fixture.join("catalog.json")).unwrap()).unwrap();
    let e=&catalog["catalog"]["effects"][0];
    let uuid=e["uuid"].as_str().unwrap();
    let assets=project.0.join("assets");
    fs::copy(fixture.join("sources").join(e["descriptor"]["sha256"].as_str().unwrap()),assets.join("kernel.effect")).unwrap();
    fs::write(assets.join("kernel.effect.meta"),serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":uuid})).unwrap()).unwrap();
    fs::write(assets.join("kernel.mtl"),serde_json::to_vec(&serde_json::json!({"__type__":"cc.Material","_effectAsset":{"__uuid__":uuid},
        "_techIdx":0,"_defines":[{}]})).unwrap()).unwrap();
    let mut effects=serde_json::Map::new();
    effects.insert(uuid.into(),serde_json::json!({"requires":["ui"],"defaults":{}}));
    let mut recipe=serde_json::json!({"version":1,"features":catalog["request"]["features"],"boot":["base"],"onDemand":[],
        "packages":[{"id":"base","assetRoot":"","dependencies":[],"chunkRoot":null}],"effects":effects,
        "policies":[{"effectUuid":uuid,"technique":0,"pass":0,"preparation":{"mode":"reflected","policy":{"id":"worker-compute"}}}]});
    let settings=project.0.join("settings/shaders");fs::create_dir_all(&settings).unwrap();
    let path=settings.join("build.json");fs::write(&path,serde_json::to_vec(&recipe).unwrap()).unwrap();
    let options=BuildOptions{platform:"linux-vulkan".into(),shader_batches:Some(ShaderBatchBuildOptions::default()),..Default::default()};
    let scene=Scene::new("Test");
    let execute=|options:BuildOptions|{
        let inspect=options.shader_discovery_only;
        let job=BuildJob::start(Arc::new(project.builder()),BuildSnapshot::capture(&input(&scene)),options,true).unwrap();
        assert!(!job.open_browser);
        let started=Instant::now();
        loop{
            if let Some(result)=job.poll(){
                if result.is_ok()&&!inspect{assert_eq!(job.control.shader_group_progress(),Some((1,1)));}
                break result;
            }
            assert!(started.elapsed()<Duration::from_secs(150));
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let inspection_options=BuildOptions{shader_discovery_only:true,..options.clone()};
    let report=execute(inspection_options.clone()).unwrap();
    assert!(report.entry.is_none()&&report.shader_batches.is_none()&&report.out_dir.as_os_str().is_empty());
    let inspection=report.shader_inspection.unwrap();
    assert!(inspection.has_policy_coverage());
    assert_eq!(inspection.groups.len(),1);
    assert_eq!(inspection.groups[0].group.effect_uuid,uuid);
    assert_eq!(inspection.groups[0].effect_url.as_deref(),Some("db://assets/kernel.effect"));
    assert_eq!(inspection.groups[0].policy_mode.as_deref(),Some("reflected"));
    assert_eq!(inspection.groups[0].group.stages["compute"].entry_point.as_deref().unwrap_or("main"),"main");
    assert!(!project.0.join("build").exists());
    let report=execute(options.clone()).unwrap();
    assert!(report.entry.is_none()&&report.shader_artifacts.is_none()&&report.web_modules.is_none());
    let batch=report.shader_batches.unwrap();
    assert_eq!(batch.index.batches.len(),1);
    assert!(!batch.index.runtime_qualified);
    let index=batch.out_dir.join("shader-batches.json");
    let previous=fs::read(&index).unwrap();
    recipe["policies"][0]["pass"]=serde_json::json!(1);
    fs::write(&path,serde_json::to_vec(&recipe).unwrap()).unwrap();
    let inspection=execute(inspection_options.clone()).unwrap().shader_inspection.unwrap();
    assert_eq!(inspection.missing_policy_count,1);
    assert!(!inspection.has_policy_coverage());
    assert!(inspection.groups[0].policy_error.as_deref().unwrap().contains("Missing shader pass policy"));
    assert!(execute(options.clone()).unwrap_err().contains("Missing shader pass policy"));
    assert_eq!(fs::read(&index).unwrap(),previous);
    recipe["policies"]=serde_json::json!([]);
    fs::write(&path,serde_json::to_vec(&recipe).unwrap()).unwrap();
    assert_eq!(execute(inspection_options).unwrap().shader_inspection.unwrap().missing_policy_count,1);
    assert!(execute(options).unwrap_err().contains("at least one pass policy"));
    assert_eq!(fs::read(index).unwrap(),previous);
    assert!(!project.0.join("build/web").exists());
}

#[test]
fn shader_batch_options_reject_conflicts_and_unsafe_recipe_paths(){
    use cocos_editor_rs::application::{build::ShaderArtifactBuildOptions,shader_batch::ShaderBatchBuildOptions};
    let valid=BuildOptions{platform:"linux-vulkan".into(),shader_batches:Some(ShaderBatchBuildOptions::default()),..Default::default()};
    assert!(valid.validate_module_mode().is_ok());
    for bad in [
        BuildOptions{preview:true,..valid.clone()},
        BuildOptions{shader_artifacts:Some(ShaderArtifactBuildOptions::default()),..valid.clone()},
        BuildOptions{shader_batches:Some(ShaderBatchBuildOptions{recipe:"settings/../bad.json".into()}),..valid.clone()},
        BuildOptions{platform:"web".into(),..valid.clone()},
        BuildOptions{platform:"shader-batches".into(),..Default::default()},
        BuildOptions{platform:"prepared-shaders".into(),..Default::default()},
        BuildOptions{shader_discovery_only:true,..Default::default()}
    ]{assert!(bad.validate_module_mode().is_err());}
    let restored:BuildOptions=serde_json::from_slice(&serde_json::to_vec(&valid).unwrap()).unwrap();
    assert_eq!(restored.shader_batches.unwrap().recipe,"settings/shaders/build.json");
}

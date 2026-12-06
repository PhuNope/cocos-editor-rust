//! Trusted machine-local Engine CLI adapter. No shell or project-selected executable.
use std::{fs::{self, File}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use serde::Deserialize;
use serde_json::Value;
use crate::application::{build::BuildControl, semantic_generation::valid_fingerprint,
    shader_compilation::{ShaderCompilation, ShaderCompileInput, ShaderCompileSummary, ShaderCompiler, ShaderToolchainIdentity}};
use crate::application::shader_discovery::{ShaderDiscoveryInput, ShaderDiscovery, ShaderDiscoveryService,
    ShaderPreparationSelection, ShaderPreparationService, PreparedShaderBatch};
use super::shader_discovery::{digest, validate_catalog, verify_discovery, verify_preparation};
use crate::application::shader_compilation::{PreparedShaderCompilation,PreparedShaderCompiler};
use super::prepared_shader_bundle::{decode_summary,validate_input,verify_response,verify_bundle};
use super::{host_process::{RunDirectory, diagnostics, wait_controlled_checked},
    shader_artifacts::{MAX_JSON, expected_request, verify_shader_compilation}, web_compilation::read_plain};

const MAX_RESPONSE: u64 = 256 * 1024;
const MAX_STDERR: u64 = 256 * 1024;

pub struct NodeShaderCompiler {
    node: PathBuf,
    cli: PathBuf,
    host_options: PathBuf,
    timeout: Duration,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope { version: u32, ok: bool, command: Option<String>, result: Option<Value>, diagnostics: Option<Vec<Diagnostic>> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Diagnostic { severity: String, code: String, message: String }

impl NodeShaderCompiler {
    pub fn new(node: PathBuf, cli: PathBuf, host_options: PathBuf, timeout: Duration) -> Self {
        Self { node, cli, host_options, timeout }
    }
    pub fn from_host_environment() -> Result<Self, String> {
        let required = |name: &str| -> Result<PathBuf, String> {
            let path = PathBuf::from(std::env::var_os(name).ok_or_else(|| format!("Set {name} to a trusted absolute path"))?);
            if !path.is_absolute() { return Err(format!("{name} must be absolute")); }
            Ok(path)
        };
        Ok(Self::new(required("COCOS_SHADER_NODE")?, required("COCOS_SHADER_CLI")?,
            required("COCOS_SHADER_HOST_OPTIONS")?, Duration::from_secs(120)))
    }
    fn host_snapshot(&self, run: &Path) -> Result<PathBuf, String> {
        if [&self.node, &self.cli, &self.host_options].iter().any(|p| !p.is_absolute() || !p.is_file()) {
            return Err("Configure trusted absolute shader compiler host paths".into());
        }
        let bytes = read_plain(&self.host_options, MAX_JSON)?;
        let file = run.join("host.json");
        fs::write(&file, bytes).map_err(|e| e.to_string())?;
        Ok(file)
    }
    fn invoke<T: serde::de::DeserializeOwned>(&self, run: &Path, command: &str, args: &[&Path],
        control: &BuildControl) -> Result<T, String> {
        control.checkpoint()?;
        let stdout = run.join("response.json");
        let stderr = run.join("diagnostics.log");
        let out = File::create(&stdout).map_err(|e| e.to_string())?;
        let err = File::create(&stderr).map_err(|e| e.to_string())?;
        let mut child = Command::new(&self.node).arg(&self.cli).arg(command).args(args)
            .current_dir(run).env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
            .stdin(Stdio::null()).stdout(Stdio::from(out)).stderr(Stdio::from(err))
            .spawn().map_err(|e| format!("Start shader compiler: {e}"))?;
        let status = wait_controlled_checked(&mut child, Some(control), self.timeout, "Shader compiler", || {
            for (file, max, label) in [(&stdout, MAX_RESPONSE, "stdout"), (&stderr, MAX_STDERR, "stderr")] {
                let meta = fs::symlink_metadata(file).map_err(|e| format!("Shader compiler {label}: {e}"))?;
                if !meta.file_type().is_file() || meta.len() > max {
                    return Err(format!("Shader compiler {label} limit exceeded"));
                }
            }
            Ok(())
        })?;
        control.checkpoint()?;
        let raw = read_plain(&stdout, MAX_RESPONSE)?;
        let envelope: Envelope = serde_json::from_slice(&raw)
            .map_err(|e| format!("Invalid shader compiler response ({status}): {e}; {}", diagnostics(&stderr)))?;
        if envelope.version != 1 || envelope.command.as_deref() != Some(command) || envelope.ok != status.success() {
            return Err("Shader compiler exit status or protocol mismatch".into());
        }
        if !envelope.ok {
            if envelope.result.is_some() { return Err("Invalid shader compiler error envelope".into()); }
            let errors = envelope.diagnostics.ok_or("Missing shader compiler diagnostics")?;
            if errors.is_empty() || errors.len() > 16 || errors.iter().any(|d| d.severity != "error" || d.code.len() > 128 || d.message.len() > 131072) {
                return Err("Invalid shader compiler diagnostics".into());
            }
            return Err(errors.into_iter().map(|d| format!("{}: {}", d.code, d.message)).collect::<Vec<_>>().join("\n"));
        }
        if envelope.diagnostics.is_some() { return Err("Unexpected shader compiler diagnostics".into()); }
        serde_json::from_value(envelope.result.ok_or("Missing shader compiler result")?).map_err(|e| format!("Invalid shader result: {e}"))
    }
    pub fn identify(&self, control: &BuildControl) -> Result<ShaderToolchainIdentity, String> {
        let run = RunDirectory::create()?;
        let host = self.host_snapshot(&run.0)?;
        let result: ShaderToolchainIdentity = self.invoke(&run.0, "identify", &[&host], control)?;
        if !valid_fingerprint(&result.toolchain_sha256) || result.target != "linux-vulkan" || result.binary_format != "spirv-vulkan1.1" {
            return Err("Unsupported shader toolchain identity".into());
        }
        Ok(result)
    }
}
impl ShaderDiscoveryService for NodeShaderCompiler {
    fn discover(&self, input: &ShaderDiscoveryInput, control: &BuildControl) -> Result<ShaderDiscovery, String> {
        control.checkpoint()?;
        let catalog = validate_catalog(&input.catalog_json,&input.source_store)?;
        let run = RunDirectory::create()?;
        if [&self.node,&self.cli].iter().any(|p| !p.is_absolute() || !p.is_file()) {
            return Err("Configure trusted absolute shader discovery host paths".into());
        }
        let file = run.0.join("catalog.json");
        fs::write(&file,&input.catalog_json).map_err(|e| e.to_string())?;
        let output = run.0.join("discovery");
        let summary = self.invoke(&run.0,"discover",&[&file,&input.source_store,&output],control)?;
        verify_discovery(&output,&input.catalog_json,&catalog,summary,control)
    }
}
impl ShaderPreparationService for NodeShaderCompiler {
    fn prepare(&self, input: &ShaderDiscoveryInput, selection: &ShaderPreparationSelection,
        control: &BuildControl) -> Result<PreparedShaderBatch,String> {
        control.checkpoint()?;
        let catalog = validate_catalog(&input.catalog_json,&input.source_store)?;
        if selection.version != 1 || digest(&input.catalog_json) != selection.catalog_sha256
            || !valid_fingerprint(&selection.discovery_fingerprint) || !valid_fingerprint(&selection.group_key) {
            return Err("Stale or invalid shader preparation selection".into());
        }
        let selection_bytes = serde_json::to_vec(selection).map_err(|e| e.to_string())?;
        if selection_bytes.len() as u64 > MAX_JSON { return Err("Shader selection size limit exceeded".into()); }
        let run = RunDirectory::create()?;
        let host = self.host_snapshot(&run.0)?;
        let file = run.0.join("catalog.json");
        let select = run.0.join("selection.json");
        fs::write(&file,&input.catalog_json).map_err(|e| e.to_string())?;
        fs::write(&select,selection_bytes).map_err(|e| e.to_string())?;
        let output = run.0.join("prepared");
        let summary = self.invoke(&run.0,"prepare",&[&file,&input.source_store,&output,&host,&select],control)?;
        verify_preparation(&output,selection,&catalog,summary,control)
    }
}
impl PreparedShaderCompiler for NodeShaderCompiler {
    fn supports_provenance_rebind(&self)->bool{true}
    fn verify_rebound_bundle(&self,dir:&Path,entry:&crate::application::shader_batch::ShaderBatchEntry,
        control:&BuildControl)->Result<(),String>{
        let run=RunDirectory::create()?;
        let verified:Value=self.invoke(&run.0,"verify-prepared",&[dir,Path::new(&entry.bundle_sha256)],control)?;
        if verified["bundleSha256"]!=entry.bundle_sha256||verified["requestSha256"]!=entry.request_sha256
            ||verified["preparationSha256"]!=entry.preparation_sha256||verified["manifestSha256"]!=entry.manifest_sha256
            ||verified["target"]!="linux-vulkan"||verified["binaryFormat"]!="spirv-vulkan1.1"
            ||verified["buildQualified"].as_bool()!=Some(false)||verified["runtimeQualified"].as_bool()!=Some(false)
            ||verified["stageCount"].as_u64()!=Some(entry.stage_count as u64)
            ||verified["pipelineCount"].as_u64()!=Some(entry.pipeline_count as u64)
            ||verified["artifactCount"].as_u64()!=Some(entry.artifact_count as u64)
            ||verified["binaryBytes"].as_u64()!=Some(entry.binary_bytes){
            return Err("Engine rebound bundle verification mismatch".into());
        }
        Ok(())
    }
    fn compile_prepared(&self,input:&PreparedShaderBatch,control:&BuildControl)->Result<PreparedShaderCompilation,String>{
        validate_input(input,control)?;
        let run=RunDirectory::create()?;
        let host=self.host_snapshot(&run.0)?;
        let prepared=run.0.join("prepared");
        let sources=prepared.join("sources");
        fs::create_dir_all(&sources).map_err(|e|e.to_string())?;
        fs::write(prepared.join("request.json"),&input.request_json).map_err(|e|e.to_string())?;
        fs::write(prepared.join("preparation.json"),&input.preparation_json).map_err(|e|e.to_string())?;
        for (id,bytes) in &input.sources {
            control.checkpoint()?;
            fs::write(sources.join(id),bytes).map_err(|e|e.to_string())?;
        }
        let output=run.0.join("published");
        // Digests are ASCII tokens; Path::new transports them as single
        // process arguments without shell interpolation.
        let wire:Value=self.invoke(&run.0,"compile-prepared",&[&prepared,&output,&host,
            Path::new(&input.summary.request_sha256),Path::new(&input.summary.preparation_sha256)],control)?;
        let summary=decode_summary(wire)?;
        let verified:Value=self.invoke(&run.0,"verify-prepared",&[&output,Path::new(&summary.bundle_sha256)],control)?;
        verify_response(&summary,verified)?;
        verify_bundle(&output,input,summary,control)
    }
}
impl ShaderCompiler for NodeShaderCompiler {
    fn compile(&self, input: &ShaderCompileInput, control: &BuildControl) -> Result<ShaderCompilation, String> {
        control.checkpoint()?;
        let expected = expected_request(&input.request_json)?;
        if !input.source_store.is_absolute() || !fs::symlink_metadata(&input.source_store).map_err(|e| e.to_string())?.file_type().is_dir() {
            return Err("Expected absolute plain shader source directory".into());
        }
        let run = RunDirectory::create()?;
        let host = self.host_snapshot(&run.0)?;
        let request = run.0.join("request.json");
        fs::write(&request, &input.request_json).map_err(|e| e.to_string())?;
        let stage = run.0.join("compiled");
        let summary: ShaderCompileSummary = self.invoke(&run.0, "compile",
            &[&request, &input.source_store, &stage, &host], control)?;
        verify_shader_compilation(&stage, &expected, summary, control)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock(run: &Path, script: &str, timeout: Duration) -> NodeShaderCompiler {
        let node = PathBuf::from(std::env::var_os("COCOS_SHADER_NODE").expect("trusted Node path"));
        let cli = run.join("mock.cjs");
        let host = run.join("options.json");
        fs::write(&cli, script).unwrap();
        fs::write(&host, b"{}").unwrap();
        NodeShaderCompiler::new(node, cli, host, timeout)
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host tools"]
    fn actual_discovery_and_preparation() {
        use crate::application::shader_discovery::ShaderPreparationMode;
        let root = PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap());
        let compiler = NodeShaderCompiler::from_host_environment().unwrap();
        let input = ShaderDiscoveryInput { catalog_json: fs::read(root.join("catalog.json")).unwrap(),
            source_store: root.join("sources") };
        let control = BuildControl::default();
        let discovery = compiler.discover(&input,&control).unwrap();
        assert_eq!(discovery.summary.counts.unique_pass_variants,1);
        let report: Value = serde_json::from_slice(&discovery.report_json).unwrap();
        let selection = ShaderPreparationSelection { version:1, catalog_sha256:discovery.summary.catalog_sha256.clone(),
            discovery_fingerprint:discovery.summary.discovery_fingerprint.clone(),
            group_key:report["discovery"]["groups"][0]["key"].as_str().unwrap().to_owned(),
            mode:ShaderPreparationMode::Reflected { policy:serde_json::json!({"id":"auto-compute"}) } };
        let prepared = compiler.prepare(&input,&selection,&control).unwrap();
        assert_eq!(prepared.summary.pipeline_count,1);
        assert_eq!(prepared.sources.len(),2);
        let request: Value = serde_json::from_slice(&prepared.request_json).unwrap();
        assert_eq!(request["pipelineManifest"]["pipelines"][0]["pipeline"]["bindings"][0]["minBytes"],128);
        let mut stale = selection.clone(); stale.catalog_sha256 = "b".repeat(64);
        assert!(compiler.prepare(&input,&stale,&control).unwrap_err().contains("Stale"));
        let cancelled = BuildControl::default(); assert!(cancelled.cancel());
        assert!(compiler.discover(&input,&cancelled).is_err());
        // Reconstitute a private snapshot only for verifier regression tests.
        let run = RunDirectory::create().unwrap();
        let sources = run.0.join("sources");
        fs::create_dir(&sources).unwrap();
        fs::write(run.0.join("request.json"),&prepared.request_json).unwrap();
        fs::write(run.0.join("preparation.json"),&prepared.preparation_json).unwrap();
        for (id, bytes) in &prepared.sources { fs::write(sources.join(id),bytes).unwrap(); }
        let catalog = validate_catalog(&input.catalog_json,&input.source_store).unwrap();
        let check = || verify_preparation(&run.0,&selection,&catalog,prepared.summary.clone(),&control);
        assert!(check().is_ok());
        let (id, bytes) = prepared.sources.iter().next().unwrap();
        let mut corrupt = bytes.clone(); corrupt[0] ^= 1;
        fs::write(sources.join(id),corrupt).unwrap();
        assert!(check().unwrap_err().contains("SHA-256"));
        fs::write(sources.join(id),bytes).unwrap();
        fs::write(sources.join("extra"),b"unexpected").unwrap();
        assert!(check().unwrap_err().contains("Unexpected"));
        fs::remove_file(sources.join("extra")).unwrap();
        fs::write(run.0.join("preparation.json"),b"{}").unwrap();
        assert!(check().is_err());
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host tools"]
    fn actual_prepared_bundle_publication() {
        use crate::application::shader_discovery::ShaderPreparationMode;
        use crate::infrastructure::build::prepared_shaders::publish_prepared_shaders;
        let fixture=PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap());
        let compiler=NodeShaderCompiler::from_host_environment().unwrap();
        let root=RunDirectory::create().unwrap();
        let control=BuildControl::default();
        let input=ShaderDiscoveryInput{catalog_json:fs::read(fixture.join("mask-catalog.json")).unwrap(),source_store:fixture.join("sources")};
        let discovery=compiler.discover(&input,&control).unwrap();
        let report:Value=serde_json::from_slice(&discovery.report_json).unwrap();
        let selection=ShaderPreparationSelection{version:1,catalog_sha256:discovery.summary.catalog_sha256,
            discovery_fingerprint:discovery.summary.discovery_fingerprint,
            group_key:report["discovery"]["groups"][0]["key"].as_str().unwrap().to_owned(),
            mode:ShaderPreparationMode::DynamicUiMask{
                context:serde_json::json!({"vertexBuffers":[],"colorFormats":["rgba8unorm"],"depthFormat":"depth24plus-stencil8","sampleCount":1}),
                stages:serde_json::json!([{"stage":"enabled","depth":1},{"stage":"enabled","depth":8},{"stage":"disabled","depth":0}]),flags:48}};
        let mut batch=compiler.prepare(&input,&selection,&control).unwrap();
        assert_eq!(batch.summary.pipeline_count,2);
        let provenance:Value=serde_json::from_slice(&batch.preparation_json).unwrap();
        assert!(provenance["variants"].as_array().unwrap().iter().any(|v|v["consumers"].as_array().unwrap().iter()
            .any(|c|c["drawState"]["stencil"]["front"]["reference"]==255)));
        let published=publish_prepared_shaders(&root.0,&compiler,&batch,&control).unwrap();
        assert_eq!(control.stage(),crate::application::build::BuildStage::Publishing);
        assert_eq!(published.summary.compilation.pipeline_count,2);
        assert_eq!(published.summary.compilation.stage_count,2);
        assert_eq!(fs::read(published.bundle_dir.join("preparation.json")).unwrap(),batch.preparation_json);
        let run=RunDirectory::create().unwrap();
        let wire:Value=compiler.invoke(&run.0,"verify-prepared",&[&published.bundle_dir,Path::new(&published.summary.bundle_sha256)],&BuildControl::default()).unwrap();
        verify_response(&published.summary,wire).unwrap();
        let second=publish_prepared_shaders(&root.0,&compiler,&batch,&BuildControl::default()).unwrap();
        assert_eq!(second.summary.bundle_sha256,published.summary.bundle_sha256);
        assert_eq!(second.summary.compilation.metrics.cache_hits,2);
        let saved=fs::read(&second.index).unwrap();
        batch.preparation_json.push(b' ');
        assert!(publish_prepared_shaders(&root.0,&compiler,&batch,&BuildControl::default()).unwrap_err().contains("metadata identity"));
        assert_eq!(fs::read(&second.index).unwrap(),saved);
        assert!(!root.0.join("build/.prepared-shaders.publish").exists());
        batch.preparation_json.pop();
        // Tampering in the already published output is rejected independently
        // of invoking the Engine verifier.
        fs::write(second.bundle_dir.join("preparation.json"),b"{}").unwrap();
        assert!(verify_bundle(&second.bundle_dir,&batch,second.summary,&BuildControl::default()).unwrap_err().contains("metadata snapshot"));
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host tools"]
    fn actual_asset_catalog_roundtrip() {
        use crate::application::{shader_catalog::{ShaderAssetPackage,ShaderEffectPolicy,ShaderCatalogOptions,ShaderCatalogCollector},
            shader_discovery::ShaderPreparationMode};
        use crate::infrastructure::{fs_repos::ProjectPaths,shader_catalog::{FsShaderCatalogCollector,with_shader_catalog_input}};
        use std::collections::BTreeMap;
        let fixture=PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap());
        let compiler=NodeShaderCompiler::from_host_environment().unwrap();
        let control=BuildControl::default();
        let root=RunDirectory::create().unwrap();
        let asset_dir=root.0.join("assets");fs::create_dir(&asset_dir).unwrap();
        let catalog:Value=serde_json::from_slice(&fs::read(fixture.join("catalog.json")).unwrap()).unwrap();
        let e=&catalog["catalog"]["effects"][0];
        let uuid=e["uuid"].as_str().unwrap();
        fs::copy(fixture.join("sources").join(e["descriptor"]["sha256"].as_str().unwrap()),asset_dir.join("kernel.effect")).unwrap();
        fs::write(asset_dir.join("kernel.effect.meta"),serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":uuid})).unwrap()).unwrap();
        fs::write(asset_dir.join("kernel.mtl"),serde_json::to_vec(&serde_json::json!({"__type__":"cc.Material",
            "_effectAsset":{"__uuid__":uuid},"_techIdx":0,"_defines":[{}]})).unwrap()).unwrap();
        let options=ShaderCatalogOptions{features:catalog["request"]["features"].clone(),
            toolchain_sha256:compiler.identify(&control).unwrap().toolchain_sha256,boot:vec!["base".into()],on_demand:vec![],
            packages:vec![ShaderAssetPackage{id:"base".into(),asset_root:"".into(),dependencies:vec![],chunk_root:None}],
            effects:BTreeMap::from([(uuid.into(),ShaderEffectPolicy{requires:vec!["ui".into()],defaults:BTreeMap::new(),externals:vec![]})]),retained:vec![]};
        let snapshot=FsShaderCatalogCollector{paths:ProjectPaths{root:root.0.clone()}}.collect(&options,&control).unwrap();
        let prepared=with_shader_catalog_input(&snapshot,&control,|input|{
            let discovery=compiler.discover(input,&control)?;
            let report:Value=serde_json::from_slice(&discovery.report_json).map_err(|e|e.to_string())?;
            let selection=ShaderPreparationSelection{version:1,catalog_sha256:discovery.summary.catalog_sha256,
                discovery_fingerprint:discovery.summary.discovery_fingerprint,
                group_key:report["discovery"]["groups"][0]["key"].as_str().ok_or("Missing group")?.into(),
                mode:ShaderPreparationMode::Reflected{policy:serde_json::json!({"id":"auto-catalog"})}};
            compiler.prepare(input,&selection,&control)
        }).unwrap();
        let compiled=compiler.compile_prepared(&prepared,&control).unwrap();
        assert_eq!(compiled.summary.compilation.stage_count,1);
        assert_eq!(compiled.summary.compilation.pipeline_count,1);
        assert!(compiled.files.contains_key("preparation.json"));
        assert_eq!(snapshot.assets.len(),2);
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host tools"]
    fn actual_builtin_shader_catalog(){
        use crate::application::{shader_catalog::{ShaderAssetPackage,ShaderCatalogOptions,ShaderEffectPolicy},shader_discovery::ShaderPreparationMode};
        use crate::infrastructure::{fs_repos::ProjectPaths,shader_catalog::{FsShaderCatalogCollector,EngineShaderAssets,with_shader_catalog_input}};
        use std::collections::BTreeMap;
        let engine=PathBuf::from(std::env::var_os("COCOS_SHADER_ENGINE_ROOT").unwrap());
        let mut compiler=NodeShaderCompiler::from_host_environment().unwrap();
        compiler.host_options=PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap()).join("sprite-host.json");
        let run=RunDirectory::create().unwrap();
        let assets=run.0.join("assets");fs::create_dir(&assets).unwrap();
        let material=engine.join("editor/assets/default_materials/ui-sprite-material.mtl");
        fs::copy(&material,assets.join("sprite.mtl")).unwrap();
        let uuid="60f7195c-ec2a-45eb-ba94-8955f60e81d0";
        let control=BuildControl::default();
        let options=ShaderCatalogOptions{features:serde_json::json!({"version":1,"target":"linux-vulkan","enable":["ui"]}),
            toolchain_sha256:compiler.identify(&control).unwrap().toolchain_sha256,boot:vec!["game".into()],on_demand:vec![],
            packages:vec![ShaderAssetPackage{id:"game".into(),asset_root:"".into(),dependencies:vec!["builtin".into()],chunk_root:None},
                ShaderAssetPackage{id:"builtin".into(),asset_root:"".into(),dependencies:vec![],chunk_root:Some("chunks".into())}],
            effects:BTreeMap::from([(uuid.into(),ShaderEffectPolicy{requires:vec!["ui".into()],defaults:BTreeMap::from_iter(["USE_LOCAL","SAMPLE_FROM_RT","USE_PIXEL_ALIGNMENT","USE_ALPHA_TEST"].map(|key|(key.to_owned(),Value::Bool(false)))),externals:vec![]})]),retained:vec![]};
        let mount=EngineShaderAssets{engine_root:engine,packages:BTreeMap::from([("builtin".into(),vec![
            "effects/for2d/builtin-sprite.effect".into(),"default_materials/ui-sprite-material.mtl".into()])])};
        let collector=FsShaderCatalogCollector{paths:ProjectPaths{root:run.0.clone()}};
        let snapshot=collector.collect_with_engine_chunks(&options,&mount,&control).unwrap();
        let chunk_count=snapshot.assets.iter().filter(|a|a.kind=="chunk").count();
        assert!(chunk_count>5);
        let prepared=with_shader_catalog_input(&snapshot,&control,|input|{
            let discovery=compiler.discover(input,&control)?;
            assert_eq!(discovery.summary.counts.unique_pass_variants,1);
            assert_eq!(discovery.summary.counts.consumers,2);
            assert_eq!(discovery.summary.counts.unique_shader_variants,2);
            let report:Value=serde_json::from_slice(&discovery.report_json).map_err(|e|e.to_string())?;
            let selection=ShaderPreparationSelection{version:1,catalog_sha256:discovery.summary.catalog_sha256,
                discovery_fingerprint:discovery.summary.discovery_fingerprint,
                group_key:report["discovery"]["groups"][0]["key"].as_str().ok_or("Missing Sprite group")?.into(),
                mode:ShaderPreparationMode::Material{context:serde_json::json!({
                    "vertexBuffers":[{"slot":0,"stride":36,"stepMode":"vertex","attributes":[
                        {"location":0,"offset":0,"format":"float32x3"},
                        {"location":1,"offset":12,"format":"float32x2"},
                        {"location":2,"offset":20,"format":"float32x4"}]}],
                    "colorFormats":["rgba8unorm"],"depthFormat":null,"sampleCount":1})}};
            compiler.prepare(input,&selection,&control)
        }).unwrap();
        let request:Value=serde_json::from_slice(&prepared.request_json).unwrap();
        let sources=request["sourceManifest"]["sources"].as_array().unwrap();
        let used_chunks=sources.iter().filter(|s|s["kind"]=="chunk").count();
        assert!(used_chunks>0&&used_chunks<chunk_count);
        assert!(sources.iter().any(|s|s["id"]=="builtin/uniforms/cc-global"&&s["package"]=="builtin"));
        let compiled=compiler.compile_prepared(&prepared,&control).unwrap();
        assert_eq!(compiled.summary.compilation.stage_count,2);
        assert_eq!(compiled.summary.compilation.pipeline_count,1);
        let pipeline=&request["pipelineManifest"]["pipelines"][0]["pipeline"];
        assert!(pipeline["bindings"].as_array().unwrap().iter().any(|b|b["group"]==2&&b["binding"]==12&&b["kind"]=="combined-texture-2d-float"));
        assert!(!compiled.summary.compilation.runtime_qualified);
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host tools"]
    fn actual_external_shader_catalog(){
        use crate::application::{shader_catalog::{ShaderAssetPackage,ShaderCatalogOptions,ShaderEffectPolicy,ShaderExternalProgram,ShaderCatalogCollector},
            shader_discovery::ShaderPreparationMode};
        use crate::infrastructure::{fs_repos::ProjectPaths,shader_catalog::{FsShaderCatalogCollector,with_shader_catalog_input}};
        use std::collections::BTreeMap;
        let compiler=NodeShaderCompiler::from_host_environment().unwrap();
        let run=RunDirectory::create().unwrap();
        let assets=run.0.join("assets");
        fs::create_dir_all(assets.join("game")).unwrap();
        fs::create_dir_all(assets.join("shared/chunks/shared")).unwrap();
        let uuid="60f7195c-ec2a-45eb-ba94-8955f60e81d0";
        fs::write(assets.join("game/external.effect"),b"CCEffect %{\n  techniques:\n  - passes:\n    - compute: shared/kernel\n}%\n").unwrap();
        fs::write(assets.join("game/external.effect.meta"),serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":uuid})).unwrap()).unwrap();
        fs::write(assets.join("game/external.mtl"),serde_json::to_vec(&serde_json::json!({"__type__":"cc.Material",
            "_effectAsset":{"__uuid__":uuid},"_techIdx":0,"_defines":[{}]})).unwrap()).unwrap();
        fs::write(assets.join("shared/kernel.comp"),b"#version 450\n#include <shared/value>\nlayout(local_size_x=8,local_size_y=4,local_size_z=1) in;\nlayout(set=0,binding=1,std430) buffer Result { uint value[32]; } data;\nvoid main() { data.value[gl_LocalInvocationIndex]=VALUE; }\n").unwrap();
        fs::write(assets.join("shared/chunks/shared/value.chunk"),b"#define VALUE 7u\n").unwrap();
        fs::write(assets.join("shared/chunks/unused.chunk"),b"#define UNUSED 1u\n").unwrap();
        let control=BuildControl::default();
        let options=ShaderCatalogOptions{features:serde_json::json!({"version":1,"target":"linux-vulkan","enable":["ui"]}),
            toolchain_sha256:compiler.identify(&control).unwrap().toolchain_sha256,boot:vec!["game".into()],on_demand:vec![],
            packages:vec![ShaderAssetPackage{id:"game".into(),asset_root:"game".into(),dependencies:vec!["shared".into()],chunk_root:None},
                ShaderAssetPackage{id:"shared".into(),asset_root:"shared".into(),dependencies:vec![],chunk_root:Some("chunks".into())}],
            effects:BTreeMap::from([(uuid.into(),ShaderEffectPolicy{requires:vec!["ui".into()],defaults:BTreeMap::new(),
                externals:vec![ShaderExternalProgram{name:"shared/kernel".into(),package:"shared".into(),path:"kernel.comp".into()}]})]),retained:vec![]};
        let snapshot=FsShaderCatalogCollector{paths:ProjectPaths{root:run.0.clone()}}.collect(&options,&control).unwrap();
        assert_eq!(snapshot.assets.len(),5);
        let prepared=with_shader_catalog_input(&snapshot,&control,|input|{
            let discovery=compiler.discover(input,&control)?;
            let report:Value=serde_json::from_slice(&discovery.report_json).map_err(|e|e.to_string())?;
            let selection=ShaderPreparationSelection{version:1,catalog_sha256:discovery.summary.catalog_sha256,
                discovery_fingerprint:discovery.summary.discovery_fingerprint,
                group_key:report["discovery"]["groups"][0]["key"].as_str().ok_or("Missing external group")?.into(),
                mode:ShaderPreparationMode::Reflected{policy:serde_json::json!({"id":"external-compute"})}};
            compiler.prepare(input,&selection,&control)
        }).unwrap();
        let request:Value=serde_json::from_slice(&prepared.request_json).unwrap();
        let sources=request["sourceManifest"]["sources"].as_array().unwrap();
        assert_eq!(sources.len(),2);
        assert!(sources.iter().any(|s|s["id"]=="shared/kernel"&&s["package"]=="shared"));
        assert!(sources.iter().any(|s|s["id"]=="shared/value"&&s["package"]=="shared"));
        assert!(!sources.iter().any(|s|s["id"]=="unused"));
        let compiled=compiler.compile_prepared(&prepared,&control).unwrap();
        assert_eq!(compiled.summary.compilation.stage_count,1);
        assert_eq!(compiled.summary.compilation.pipeline_count,1);
        assert_eq!(request["pipelineManifest"]["pipelines"][0]["pipeline"]["bindings"][0]["minBytes"],128);
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host tools"]
    fn actual_multi_shader_batches(){
        use crate::application::{shader_catalog::ShaderCatalogSnapshot,shader_discovery::ShaderPreparationMode};
        use crate::infrastructure::build::shader_batches::publish_shader_batches;
        use std::collections::BTreeMap;
        let fixture=PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").unwrap());
        let compiler=NodeShaderCompiler::from_host_environment().unwrap();
        let run=RunDirectory::create().unwrap();
        let mut catalog:Value=serde_json::from_slice(&fs::read(fixture.join("catalog.json")).unwrap()).unwrap();
        let mut second=catalog["catalog"]["retained"][0].clone();
        second["id"]=serde_json::json!("other");
        // Unused macro makes a distinct discovered group, but not a
        // different compute program binary.
        second["defines"]=serde_json::json!([{"UNUSED_VARIANT":1}]);
        catalog["catalog"]["retained"].as_array_mut().unwrap().push(second);
        let id=catalog["catalog"]["effects"][0]["descriptor"]["sha256"].as_str().unwrap().to_owned();
        let bytes=serde_json::to_vec(&catalog).unwrap();
        let snapshot=ShaderCatalogSnapshot{catalog_sha256:digest(&bytes),catalog_json:bytes,assets:vec![],
            sources:BTreeMap::from([(id.clone(),fs::read(fixture.join("sources").join(id)).unwrap())])};
        let policy=|_:&Value|Ok(ShaderPreparationMode::Reflected{policy:serde_json::json!({"id":"batch-compute"})});
        let build=|control:&BuildControl|publish_shader_batches(&run.0,&snapshot,&compiler,&compiler,&compiler,&policy,control);
        let first=build(&BuildControl::default()).unwrap();
        assert_eq!(first.index.batches.len(),2);
        assert_eq!(first.index.unique_binary_count,1);
        assert_eq!(first.index.logical_binary_bytes,2*first.index.unique_binary_bytes);
        assert_eq!(first.hard_linked_files+first.copied_duplicate_files,1);
        use crate::infrastructure::build::shader_delivery::{publish_shader_delivery,verify_shader_delivery};
        use crate::application::{build::BuildJob, shader_delivery::ShaderDeliveryAction};
        let builder=std::sync::Arc::new(crate::infrastructure::build::FsBuilder {
            paths:crate::infrastructure::fs_repos::ProjectPaths{root:run.0.clone()},
        });
        let job=BuildJob::start_shader_delivery(builder.clone(),ShaderDeliveryAction::Package {
            receipt:first.index_sha256.clone(),
        }).unwrap();
        assert!(!job.preview&&!job.open_browser);
        let wait=|job:&BuildJob| {
            let start=std::time::Instant::now();
            loop {
                if let Some(result)=job.poll(){break result.unwrap();}
                assert!(start.elapsed()<std::time::Duration::from_secs(60),"delivery worker timeout");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        let delivery=wait(&job).shader_delivery.unwrap();
        assert_eq!(delivery.packages.len(),delivery.package_count);
        let delivered=verify_shader_delivery(&delivery.out_dir,&delivery.manifest_sha256,&BuildControl::default()).unwrap();
        assert_eq!(delivered.groups.len(),2);
        assert_eq!(delivered.version,2);
        assert_eq!(delivered.package_manifests.len(),delivered.plan.packages.len());
        for package in &delivered.plan.packages {
            let sha=&delivered.package_manifests[&package.id];
            let bytes=fs::read(delivery.out_dir.join("objects").join(sha)).unwrap();
            assert_eq!(digest(&bytes),*sha);
            let inventory:crate::application::shader_delivery::ShaderPackageManifest=serde_json::from_slice(&bytes).unwrap();
            assert_eq!(inventory,crate::application::shader_delivery::package_manifest(&delivered,package).unwrap());
        }
        let spv=|g:&crate::application::shader_delivery::DeliveryGroup|
            g.files.iter().find(|(name,_)|name.ends_with(".spv")).unwrap().1.clone();
        assert_eq!(spv(&delivered.groups[0]),spv(&delivered.groups[1]));
        let object=delivery.out_dir.join("objects").join(spv(&delivered.groups[0]));
        let original=fs::read(&object).unwrap();
        let mut damaged=original.clone();damaged[19]^=1;
        fs::write(&object,damaged).unwrap();
        assert!(verify_shader_delivery(&delivery.out_dir,&delivery.manifest_sha256,&BuildControl::default()).is_err());
        // Full packaging repairs its own damaged output, not the source.
        let repaired=publish_shader_delivery(&run.0,&first.index_sha256,&BuildControl::default()).unwrap();
        assert_eq!(repaired.manifest_sha256,delivery.manifest_sha256);
        assert!(publish_shader_delivery(&run.0,&"0".repeat(64),&BuildControl::default()).is_err());
        assert!(verify_shader_delivery(&delivery.out_dir,&delivery.manifest_sha256,&BuildControl::default()).is_ok());
        use crate::infrastructure::build::shader_delivery::compare_shader_delivery;
        let archived=run.0.join("archived-delivery");
        fs::rename(&delivery.out_dir,&archived).unwrap();
        for entry in &first.index.batches{
            let dir=first.out_dir.join("batches").join(&entry.group_key);
            let work=RunDirectory::create().unwrap();
            let verified:Value=compiler.invoke(&work.0,"verify-prepared",&[&dir,Path::new(&entry.bundle_sha256)],&BuildControl::default()).unwrap();
            assert_eq!(verified["bundleSha256"],entry.bundle_sha256);
        }
        let warm=build(&BuildControl::default()).unwrap();
        assert_eq!(warm.index_sha256,first.index_sha256);
        assert_eq!(warm.cache_hits,2);
        use crate::infrastructure::build::shader_batches::publish_shader_batches_incremental;
        struct NoCompile;
        impl PreparedShaderCompiler for NoCompile {
            fn compile_prepared(&self,_:&PreparedShaderBatch,_:&BuildControl)->Result<PreparedShaderCompilation,String>{
                Err("Unexpected compile on exact reuse".into())
            }
        }
        let reused=publish_shader_batches_incremental(&run.0,&snapshot,&compiler,&compiler,&NoCompile,&policy,
            Some(&warm.index_sha256),&BuildControl::default()).unwrap();
        assert_eq!(reused.reused_groups,2);
        assert_eq!(reused.cache_hits+reused.cache_misses,0);
        assert_eq!(reused.index_sha256,warm.index_sha256);
        // Reopen the receipt store as a fresh process would, using a separate
        // temporary user directory. No trust is derived from the output.
        let user=RunDirectory::create().unwrap();
        let receipt_store=super::super::shader_receipt_store::ReceiptStore::new(&run.0,&user.0,&[]).unwrap();
        receipt_store.save(&reused.index_sha256).unwrap();
        drop(receipt_store);
        let reopened=super::super::shader_receipt_store::ReceiptStore::new(&run.0,&user.0,&[]).unwrap();
        let receipt=reopened.load().unwrap().unwrap();
        let restarted=publish_shader_batches_incremental(&run.0,&snapshot,&compiler,&compiler,&NoCompile,&policy,
            Some(&receipt),&BuildControl::default()).unwrap();
        assert_eq!(restarted.reused_groups,2);
        assert_eq!(restarted.index_sha256,warm.index_sha256);
        let index=warm.out_dir.join("shader-batches.json");
        let old=fs::read(&index).unwrap();
        use crate::infrastructure::build::shader_batch_verifier::verify_shader_batches;
        let check=||verify_shader_batches(&warm.out_dir,&warm.index_sha256,&BuildControl::default());
        assert_eq!(check().unwrap().unique_binary_count,1);
        assert!(verify_shader_batches(&warm.out_dir,&"0".repeat(64),&BuildControl::default()).is_err());
        fs::write(warm.out_dir.join("extra"),b"unexpected").unwrap();
        assert!(check().unwrap_err().contains("Unexpected"));
        fs::remove_file(warm.out_dir.join("extra")).unwrap();
        let group=warm.out_dir.join("batches").join(&warm.index.batches[0].group_key);
        let provenance=group.join("preparation.json");
        let original=fs::read(&provenance).unwrap();
        fs::write(&provenance,b"{}").unwrap();
        assert!(check().unwrap_err().contains("metadata SHA-256"));
        fs::write(&provenance,original).unwrap();
        let binary=fs::read_dir(group.join("compiled")).unwrap().map(|e|e.unwrap().path())
            .find(|p|p.extension().is_some_and(|ext|ext=="spv")).unwrap();
        let original=fs::read(&binary).unwrap();
        let mut corrupt=original.clone();corrupt[19]^=1;
        fs::write(&binary,corrupt).unwrap();
        assert!(check().unwrap_err().contains("SHA-256"));
        assert!(publish_shader_batches_incremental(&run.0,&snapshot,&compiler,&compiler,&NoCompile,&policy,
            Some(&warm.index_sha256),&BuildControl::default()).unwrap_err().contains("receipt rejected"));
        assert_eq!(fs::read(&index).unwrap(),old);
        fs::write(&binary,original).unwrap();
        // A correctly rehashed but incorrect aggregate accounting record
        // must still fail the independent closure check.
        let mut bad=warm.index.clone();bad.unique_binary_bytes+=1;
        let bytes=serde_json::to_vec(&bad).unwrap();
        fs::write(&index,&bytes).unwrap();
        assert!(verify_shader_batches(&warm.out_dir,&digest(&bytes),&BuildControl::default())
            .unwrap_err().contains("accounting"));
        fs::write(&index,&old).unwrap();
        let cancelled=BuildControl::default();assert!(cancelled.cancel());
        assert!(verify_shader_batches(&warm.out_dir,&warm.index_sha256,&cancelled).is_err());
        assert!(check().is_ok());
        assert!(publish_shader_batches_incremental(&run.0,&snapshot,&compiler,&compiler,&NoCompile,&policy,
            Some(&"0".repeat(64)),&BuildControl::default()).unwrap_err().contains("receipt rejected"));
        assert_eq!(fs::read(&index).unwrap(),old);
        // A changed policy must be compiled, not accepted by the old group key.
        let changed_policy=|group:&Value| {
            let id=if group["key"].as_str()==Some(warm.index.batches[0].group_key.as_str()) {"changed-policy"}else{"batch-compute"};
            Ok(ShaderPreparationMode::Reflected{policy:serde_json::json!({"id":id})})
        };
        let mixed=publish_shader_batches_incremental(&run.0,&snapshot,&compiler,&compiler,&compiler,&changed_policy,
            Some(&warm.index_sha256),&BuildControl::default()).unwrap();
        assert_eq!(mixed.reused_groups,1);
        assert_ne!(mixed.index_sha256,warm.index_sha256);
        let restored=build(&BuildControl::default()).unwrap();
        assert_eq!(restored.index_sha256,warm.index_sha256);

        // Changing a retained consumer's identity changes discovery/provenance
        // but not the compiled request, which only contains pipeline consumers.
        let mut renamed=catalog.clone();
        renamed["catalog"]["retained"][0]["id"]=serde_json::json!("renamed-consumer");
        let bytes=serde_json::to_vec(&renamed).unwrap();
        let changed=ShaderCatalogSnapshot{catalog_sha256:digest(&bytes),catalog_json:bytes,
            assets:vec![],sources:snapshot.sources.clone()};
        struct VerifyOnly<'a>(&'a NodeShaderCompiler);
        impl PreparedShaderCompiler for VerifyOnly<'_>{
            fn supports_provenance_rebind(&self)->bool{true}
            fn verify_rebound_bundle(&self,dir:&Path,entry:&crate::application::shader_batch::ShaderBatchEntry,
                control:&BuildControl)->Result<(),String>{
                self.0.verify_rebound_bundle(dir,entry,control)
            }
            fn compile_prepared(&self,_:&PreparedShaderBatch,_:&BuildControl)->Result<PreparedShaderCompilation,String>{
                Err("Unexpected compile during provenance rebind".into())
            }
        }
        let rebound=publish_shader_batches_incremental(&run.0,&changed,&compiler,&compiler,&VerifyOnly(&compiler),&policy,
            Some(&warm.index_sha256),&BuildControl::default()).unwrap();
        assert_eq!(rebound.reused_groups,2);
        assert_eq!(rebound.rebound_groups,2);
        assert_eq!(rebound.cache_hits+rebound.cache_misses,0);
        assert_ne!(rebound.index.discovery_fingerprint,warm.index.discovery_fingerprint);
        assert_ne!(rebound.index_sha256,warm.index_sha256);
        for (new,prior) in rebound.index.batches.iter().zip(&warm.index.batches){
            assert_eq!(new.group_key,prior.group_key);
            assert_eq!(new.manifest_sha256,prior.manifest_sha256);
            assert_eq!(new.request_sha256,prior.request_sha256);
            assert_ne!(new.preparation_sha256,prior.preparation_sha256);
        }
        let next_delivery=publish_shader_delivery(&run.0,&rebound.index_sha256,&BuildControl::default()).unwrap();
        // CI pins the Engine checkout and explicitly opts into the trusted
        // runtime test bridge. Exercise real signed delivery, not a synthetic
        // TypeScript manifest. No production signing key or network involved.
        if let Some(bridge)=std::env::var_os("COCOS_SHADER_DELIVERY_BRIDGE"){
            let bridge=PathBuf::from(bridge);
            assert!(bridge.is_absolute()&&bridge.is_file());
            let signer=Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/shader-compilation/delivery-signing.cjs");
            let native_probe=std::env::var_os("COCOS_VULKAN_COMPUTE_PROBE").map(PathBuf::from);
            let mut command=Command::new(&compiler.node);
            command.arg(&bridge).arg(&next_delivery.out_dir).arg(&next_delivery.manifest_sha256).arg(&signer);
            if let Some(probe)=&native_probe{
                assert!(probe.is_absolute()&&probe.is_file());
                command.arg(probe);
            }
            let result=command.output().expect("run Engine signed delivery bridge");
            assert!(result.status.success(),"Engine signed delivery bridge failed: {}",String::from_utf8_lossy(&result.stderr));
            let report:Value=serde_json::from_slice(&result.stdout).expect("Engine bridge JSON");
            assert_eq!(report["status"],"editor-delivery-runtime-verified");
            assert_eq!(report["manifestSha256"],next_delivery.manifest_sha256);
            assert_eq!(report["packages"].as_u64(),Some(next_delivery.package_count as u64));
            assert_eq!(report["runtimeQualified"],false);
            if native_probe.is_some(){
                let native=&report["nativeCompute"];
                assert_eq!(native["backend"],"vulkan-lavapipe-ci-probe");
                assert_eq!(native["groups"].as_u64(),Some(2));
                assert_eq!(native["dispatches"].as_u64(),Some(2));
                assert_eq!(native["uniqueBinaries"].as_u64(),Some(1));
                assert_eq!(native["verifiedValues"].as_u64(),Some(64));
                assert_eq!(native["created"].as_u64(),Some(2));
                assert_eq!(native["retired"].as_u64(),Some(2));
            }
        }
        let delta=compare_shader_delivery(&archived,&delivery.manifest_sha256,&next_delivery.out_dir,
            &next_delivery.manifest_sha256,&BuildControl::default()).unwrap();
        assert!(delta.download_bytes>0);
        assert!(delta.reused_objects.contains_key(&spv(&delivered.groups[0])));
        assert!(!delta.download_objects.contains_key(&spv(&delivered.groups[0])));
        assert!(!delta.changed_packages.is_empty());
        assert!(compare_shader_delivery(&archived,&"0".repeat(64),&next_delivery.out_dir,
            &next_delivery.manifest_sha256,&BuildControl::default()).is_err());
        let same=compare_shader_delivery(&next_delivery.out_dir,&next_delivery.manifest_sha256,&next_delivery.out_dir,
            &next_delivery.manifest_sha256,&BuildControl::default()).unwrap();
        assert_eq!(same.download_bytes+same.target_manifest_bytes,0);
        let job=BuildJob::start_shader_delivery(builder,ShaderDeliveryAction::Compare {
            base_dir:archived.clone(),base_sha256:delivery.manifest_sha256.clone(),
            target_sha256:next_delivery.manifest_sha256.clone(),
        }).unwrap();
        assert!(!job.open_browser);
        assert_eq!(wait(&job).shader_delivery_delta.unwrap(),delta);
        use crate::application::shader_transfer::TransferScope;
        use crate::infrastructure::build::shader_transfer::plan_shader_transfer;
        // The pinned fixture is on-demand-only (boot: [], onDemand: ["dlc"]).
        // Empty boot is a valid result, not a reason to promote DLC shaders.
        let boot=plan_shader_transfer(&next_delivery.out_dir,&next_delivery.manifest_sha256,
            &TransferScope::Boot,None,&BuildControl::default()).unwrap();
        assert!(boot.packages.is_empty()&&boot.groups.is_empty()&&boot.download_objects.is_empty());
        assert_eq!(boot.download_bytes,0);
        let scope=TransferScope::Package{id:"dlc".into()};
        let cold=plan_shader_transfer(&next_delivery.out_dir,&next_delivery.manifest_sha256,&scope,None,&BuildControl::default()).unwrap();
        assert!(!cold.download_objects.is_empty());
        let cache=RunDirectory::create().unwrap();
        let binary_id=spv(&delivered.groups[0]);
        assert!(cold.download_objects.contains_key(&binary_id));
        fs::copy(next_delivery.out_dir.join("objects").join(&binary_id),cache.0.join(&binary_id)).unwrap();
        let partial=plan_shader_transfer(&next_delivery.out_dir,&next_delivery.manifest_sha256,&scope,Some(&cache.0),&BuildControl::default()).unwrap();
        assert_eq!(partial.reused_objects.len(),1);
        assert_eq!(partial.download_bytes+partial.reused_bytes,cold.download_bytes);
        fs::write(cache.0.join(&binary_id),vec![0;partial.reused_bytes as usize]).unwrap();
        let invalid=plan_shader_transfer(&next_delivery.out_dir,&next_delivery.manifest_sha256,&scope,Some(&cache.0),&BuildControl::default()).unwrap();
        assert_eq!(invalid.download_bytes,cold.download_bytes);
        assert_eq!(invalid.invalid_cache_objects,vec![binary_id]);
        assert!(plan_shader_transfer(&next_delivery.out_dir,&"0".repeat(64),&scope,None,&BuildControl::default()).is_err());
        // Deterministic publication must equal a fresh compile of the new catalog.
        let fresh=publish_shader_batches(&run.0,&changed,&compiler,&compiler,&compiler,&policy,&BuildControl::default()).unwrap();
        assert_eq!(fresh.index_sha256,rebound.index_sha256);
        // An Engine verifier failure must not replace a known-good output.
        struct RejectRebind;
        impl PreparedShaderCompiler for RejectRebind{
            fn supports_provenance_rebind(&self)->bool{true}
            fn verify_rebound_bundle(&self,_:&Path,_:&crate::application::shader_batch::ShaderBatchEntry,
                _:&BuildControl)->Result<(),String>{Err("injected rebind verification failure".into())}
            fn compile_prepared(&self,_:&PreparedShaderBatch,_:&BuildControl)->Result<PreparedShaderCompilation,String>{
                Err("Unexpected compile".into())
            }
        }
        assert!(publish_shader_batches_incremental(&run.0,&snapshot,&compiler,&compiler,&RejectRebind,&policy,
            Some(&fresh.index_sha256),&BuildControl::default()).unwrap_err().contains("injected rebind verification failure"));
        assert!(verify_shader_batches(&fresh.out_dir,&fresh.index_sha256,&BuildControl::default()).is_ok());
        assert_eq!(build(&BuildControl::default()).unwrap().index_sha256,warm.index_sha256);
        // Fail the second actual compile, not just policy resolution,
        // after the first batch is already written into staging.
        struct FailSecond<'a>{inner:&'a NodeShaderCompiler,calls:std::sync::atomic::AtomicUsize}
        impl PreparedShaderCompiler for FailSecond<'_>{
            fn compile_prepared(&self,input:&PreparedShaderBatch,control:&BuildControl)->Result<PreparedShaderCompilation,String>{
                if self.calls.fetch_add(1,std::sync::atomic::Ordering::SeqCst)==1{return Err("injected second batch failure".into());}
                self.inner.compile_prepared(input,control)
            }
        }
        let fail=FailSecond{inner:&compiler,calls:std::sync::atomic::AtomicUsize::new(0)};
        assert!(publish_shader_batches(&run.0,&snapshot,&compiler,&compiler,&fail,&policy,&BuildControl::default())
            .unwrap_err().contains("injected second batch failure"));
        assert_eq!(fail.calls.load(std::sync::atomic::Ordering::SeqCst),2);
        assert_eq!(fs::read(&index).unwrap(),old);
        assert!(!run.0.join("build/.shader-batches.publish").exists());
        let cancelled=BuildControl::default();assert!(cancelled.cancel());
        assert!(build(&cancelled).is_err());
        assert_eq!(fs::read(&index).unwrap(),old);
    }

    #[test]
    #[ignore = "requires trusted Node executable"]
    fn shader_process_protocol_limits_and_cancellation() {
        let run = RunDirectory::create().unwrap();
        for (script, expected) in [
            ("console.log('not json')", "Invalid shader compiler response"),
            ("console.log(JSON.stringify({version:1,ok:true,command:'compile',result:{}}))", "protocol mismatch"),
            ("console.log(JSON.stringify({version:1,ok:true,command:'identify',result:{}}));process.exitCode=1", "protocol mismatch"),
            ("console.log(JSON.stringify({version:1,ok:false,command:'identify',diagnostics:[{severity:'error',code:'TEST_ERROR',message:'failed'}]}));process.exitCode=1", "TEST_ERROR: failed"),
            ("process.stdout.write('x'.repeat(300000));setInterval(()=>{},1000)", "stdout limit exceeded"),
            ("process.stderr.write('x'.repeat(300000));setInterval(()=>{},1000)", "stderr limit exceeded"),
        ] {
            let compiler = mock(&run.0, script, Duration::from_secs(5));
            let error = compiler.identify(&BuildControl::default()).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
        let compiler = mock(&run.0, "setInterval(()=>{},1000)", Duration::from_millis(150));
        assert!(compiler.identify(&BuildControl::default()).unwrap_err().contains("timed out"));
        // Observe an actual running child before requesting cancellation.
        let started = run.0.join("started");
        let script = format!("require('node:fs').writeFileSync({},'ready');setInterval(()=>{{}},1000)",
            serde_json::to_string(&started.to_string_lossy()).unwrap());
        let compiler = mock(&run.0, &script, Duration::from_secs(8));
        let control = BuildControl::default();
        let worker_control = control.clone();
        let worker = std::thread::spawn(move || compiler.identify(&worker_control));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !started.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let observed = started.exists();
        let cancelled = control.cancel();
        let result = worker.join().unwrap();
        assert!(observed && cancelled);
        assert!(result.unwrap_err().contains("cancelled"));
    }
}

//! Independent Rust consumer of Engine shader artifact protocol v1.
use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use crate::application::{build::BuildControl, semantic_generation::valid_fingerprint,
    shader_compilation::{ShaderCompilation, ShaderCompileSummary}};
use super::web_compilation::read_plain;

pub(super) const MAX_JSON: u64 = 8 * 1024 * 1024;
const MAX_BINARY: u64 = 8 * 1024 * 1024;
const MAX_TOTAL: u64 = 64 * 1024 * 1024;

fn hash(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8], label: &str) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{label}: {e}"))
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Effect { package: String, id: String, sha256: String }

type ConsumerKey = (String, String, usize, usize, String);

pub(super) struct ExpectedRequest {
    effect: Effect,
    pub(super) toolchain: String,
    consumers: BTreeSet<ConsumerKey>,
}

pub(super) fn expected_request(bytes: &[u8]) -> Result<ExpectedRequest, String> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_JSON { return Err("Shader request exceeds size limit".into()); }
    let v: Value = parse(bytes, "Shader request")?;
    let obj = v.as_object().ok_or("Expected shader request object")?;
    let keys = ["version", "request", "effectDescriptor", "artifactManifest", "sourceManifest", "pipelineManifest"];
    if obj.len() != keys.len() || keys.iter().any(|k| !obj.contains_key(*k))
        || v["version"].as_u64() != Some(1) || v["request"]["features"]["target"].as_str() != Some("linux-vulkan") {
        return Err("Unsupported shader compile request v1".into());
    }
    let token = |v: &Value| -> Result<String, String> {
        v.as_str().filter(|s| !s.is_empty() && s.len() <= 256).map(str::to_owned)
            .ok_or_else(|| "Invalid shader identity".into())
    };
    let effect = Effect { package: token(&v["effectDescriptor"]["package"])?, id: token(&v["effectDescriptor"]["id"])?,
        sha256: token(&v["effectDescriptor"]["sha256"])? };
    let toolchain = token(&v["request"]["toolchainSha256"])?;
    if !valid_fingerprint(&effect.sha256) || !valid_fingerprint(&toolchain) {
        return Err("Invalid shader request hash".into());
    }
    let pipelines = v["pipelineManifest"]["pipelines"].as_array().ok_or("Missing shader pipelines")?;
    if pipelines.is_empty() || pipelines.len() > 1024 { return Err("Invalid shader pipeline count".into()); }
    let mut consumers = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for item in pipelines {
        let p = &item["pipeline"];
        let pkg = token(&p["package"])?;
        let id = token(&p["id"])?;
        let kind = token(&p["kind"])?;
        let technique = item["technique"].as_u64().filter(|n| *n <= 255).ok_or("Invalid technique index")? as usize;
        let pass = item["pass"].as_u64().filter(|n| *n <= 1023).ok_or("Invalid pass index")? as usize;
        if pkg != effect.package || !matches!(kind.as_str(), "graphics" | "compute") || !ids.insert(id.clone()) {
            return Err("Invalid shader pipeline consumer".into());
        }
        consumers.insert((pkg, id, technique, pass, kind));
    }
    Ok(ExpectedRequest { effect, toolchain, consumers })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    version: u32, status: String, target: String, binary_format: String,
    build_qualified: bool, runtime_qualified: bool, effect: Effect,
    toolchain_sha256: String, pipeline_fingerprint: String,
    stages: Vec<Stage>, artifacts: Vec<Artifact>, pipelines: Vec<Pipeline>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact { sha256: String, bytes: u64 }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stage {
    input_key: String, compile_identity: String, role: String, source_entry_point: String,
    binary_entry_point: String, source_key: String, artifact_sha256: String, bytes: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StageRef { role: String, input_key: String, source_entry_point: String, source_key: String }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Consumer { package: String, id: String, technique: usize, pass: usize }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pipeline {
    key: String, pipeline_key: String, reflection_key: String, phase: String,
    descriptor: Value, gfx: Value, stage_refs: Vec<StageRef>, consumers: Vec<Consumer>,
}

fn entry_point(s: &str) -> bool {
    let mut b = s.bytes();
    s.len() <= 128 && b.next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub(super) fn verify_shader_compilation(stage: &Path, expected: &ExpectedRequest, summary: ShaderCompileSummary,
    control: &BuildControl) -> Result<ShaderCompilation, String> {
    let (m,total,files)=verify_artifact_files(stage,expected,&summary.manifest_sha256,control)?;
    if m.pipeline_fingerprint != summary.pipeline_fingerprint || summary.target != m.target
        || summary.binary_format != m.binary_format || summary.toolchain_sha256 != m.toolchain_sha256
        || summary.build_qualified || summary.runtime_qualified || m.stages.len() != summary.stage_count
        || m.artifacts.len() != summary.artifact_count || m.pipelines.len() != summary.pipeline_count {
        return Err("Shader compilation summary mismatch".into());
    }
    let metrics = &summary.metrics;
    if summary.binary_bytes != total || metrics.binary_bytes != total || metrics.unique_stages != m.stages.len()
        || metrics.unique_binaries != m.artifacts.len()
        || metrics.cache_hits.checked_add(metrics.cache_misses) != Some(m.stages.len())
        || !metrics.stage_processing_ms.is_finite() || metrics.stage_processing_ms < 0.0 {
        return Err("Shader compilation metrics mismatch".into());
    }
    Ok(ShaderCompilation { summary, files })
}

/// No execution metrics are fabricated when reopening published artifacts.
pub(super) fn verify_published_artifacts(stage:&Path,expected:&ExpectedRequest,
    entry:&crate::application::shader_batch::ShaderBatchEntry,control:&BuildControl)
    ->Result<BTreeMap<String,Vec<u8>>,String>{
    let (m,total,files)=verify_artifact_files(stage,expected,&entry.manifest_sha256,control)?;
    if total!=entry.binary_bytes||m.stages.len()!=entry.stage_count||m.artifacts.len()!=entry.artifact_count
        ||m.pipelines.len()!=entry.pipeline_count{return Err("Published shader batch count mismatch".into());}
    Ok(files)
}

fn verify_artifact_files(stage:&Path,expected:&ExpectedRequest,manifest_sha256:&str,control:&BuildControl)
    ->Result<(Manifest,u64,BTreeMap<String,Vec<u8>>),String>{
    control.checkpoint()?;
    if !fs::symlink_metadata(stage).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Expected plain shader output directory".into());
    }
    let bytes = read_plain(&stage.join("shader-artifacts.json"), MAX_JSON)?;
    if hash(&bytes) != manifest_sha256 { return Err("Shader manifest SHA-256 mismatch".into()); }
    let m: Manifest = parse(&bytes, "Shader manifest")?;
    if m.version != 1 || m.status != "compiled-stages-exported" || m.target != "linux-vulkan"
        || m.binary_format != "spirv-vulkan1.1" || m.build_qualified || m.runtime_qualified
        || m.effect != expected.effect || m.toolchain_sha256 != expected.toolchain
        || !valid_fingerprint(&m.pipeline_fingerprint)
        || m.stages.is_empty() || m.stages.len() > 2048
        || m.artifacts.is_empty() || m.artifacts.len() > 2048
        || m.pipelines.is_empty() || m.pipelines.len() > 1024 {
        return Err("Shader manifest identity, qualification or count mismatch".into());
    }
    let mut sizes = BTreeMap::new();
    let mut total = 0u64;
    for a in &m.artifacts {
        if !valid_fingerprint(&a.sha256) || a.bytes < 20 || a.bytes > MAX_BINARY || a.bytes % 4 != 0
            || sizes.insert(a.sha256.as_str(), a.bytes).is_some() {
            return Err("Invalid or duplicate shader artifact".into());
        }
        total = total.checked_add(a.bytes).ok_or("Shader artifact size overflow")?;
        if total > MAX_TOTAL { return Err("Shader binary budget exceeded".into()); }
    }
    let mut stages = BTreeMap::new();
    let mut used_artifacts = BTreeSet::new();
    for s in &m.stages {
        if !valid_fingerprint(&s.input_key) || !valid_fingerprint(&s.compile_identity) || !valid_fingerprint(&s.source_key)
            || !matches!(s.role.as_str(), "vertex" | "fragment" | "compute")
            || !entry_point(&s.source_entry_point) || s.binary_entry_point != "main"
            || sizes.get(s.artifact_sha256.as_str()) != Some(&s.bytes)
            || stages.insert(s.input_key.as_str(), s).is_some() {
            return Err("Invalid shader stage identity or reference".into());
        }
        used_artifacts.insert(s.artifact_sha256.as_str());
    }
    if used_artifacts.len() != sizes.len() { return Err("Unreferenced shader binary".into()); }
    let mut jobs = BTreeSet::new();
    let mut used_stages = BTreeSet::new();
    let mut consumers = BTreeSet::new();
    for p in &m.pipelines {
        if !valid_fingerprint(&p.key) || !valid_fingerprint(&p.pipeline_key) || !valid_fingerprint(&p.reflection_key)
            || !jobs.insert(p.key.as_str()) || !matches!(p.phase.as_str(), "boot" | "on-demand")
            || !p.gfx["bindings"].is_array() || p.consumers.is_empty() || p.consumers.len() > 1024 {
            return Err("Invalid compiled shader pipeline".into());
        }
        let kind = p.descriptor["kind"].as_str().ok_or("Missing pipeline kind")?;
        let roles: &[&str] = match kind { "graphics" => &["vertex", "fragment"], "compute" => &["compute"], _ => return Err("Invalid pipeline kind".into()) };
        let desc = p.descriptor["stages"].as_object().ok_or("Missing pipeline stage descriptors")?;
        if desc.len() != roles.len() || p.stage_refs.len() != roles.len() { return Err("Incomplete pipeline stages".into()); }
        let mut seen = BTreeSet::new();
        for sr in &p.stage_refs {
            let s = stages.get(sr.input_key.as_str()).ok_or("Missing pipeline stage artifact")?;
            let d = desc.get(&sr.role).ok_or("Missing stage descriptor")?;
            if !roles.contains(&sr.role.as_str()) || !seen.insert(sr.role.as_str()) || s.role != sr.role
                || s.source_key != sr.source_key || s.source_entry_point != sr.source_entry_point
                || d["sourceKey"].as_str() != Some(sr.source_key.as_str())
                || d["entryPoint"].as_str() != Some(sr.source_entry_point.as_str()) {
                return Err("Pipeline stage reference mismatch".into());
            }
            used_stages.insert(sr.input_key.as_str());
        }
        for c in &p.consumers {
            if !consumers.insert((c.package.clone(), c.id.clone(), c.technique, c.pass, kind.to_owned())) {
                return Err("Duplicate shader pipeline consumer".into());
            }
        }
        if consumers.len() > 1024 { return Err("Shader consumer limit exceeded".into()); }
    }
    if used_stages.len() != stages.len() || consumers != expected.consumers {
        return Err("Shader consumer or stage closure mismatch".into());
    }
    let mut files = BTreeMap::from([("shader-artifacts.json".to_owned(), bytes)]);
    for (id, size) in sizes {
        control.checkpoint()?;
        let name = format!("{id}.spv");
        let binary = read_plain(&stage.join(&name), size)?;
        if binary.len() as u64 != size || binary.get(..4) != Some(&[3, 2, 35, 7]) || hash(&binary) != id {
            return Err(format!("Shader binary size, magic or SHA-256 mismatch: {name}"));
        }
        files.insert(name, binary);
    }
    let mut actual = BTreeSet::new();
    for entry in fs::read_dir(stage).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if actual.len() >= files.len() { return Err("Unexpected shader output file".into()); }
        let name = entry.file_name().into_string().map_err(|_| "Non-UTF-8 shader output file")?;
        if !files.contains_key(&name) || !entry.file_type().map_err(|e| e.to_string())?.is_file() {
            return Err("Unexpected shader output file".into());
        }
        actual.insert(name);
    }
    if actual.len() != files.len() { return Err("Missing shader output file".into()); }
    control.checkpoint()?;
    Ok((m,total,files))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    use serde_json::json;

    fn fixture() -> (RunDirectory, ExpectedRequest, Value, ShaderCompileSummary, String) {
        let run = RunDirectory::create().unwrap();
        let toolchain = "a".repeat(64);
        let effect = json!({"package":"dlc","id":"test","sha256":"b".repeat(64)});
        let request = json!({"version":1,"request":{"toolchainSha256":toolchain,"features":{"target":"linux-vulkan"}},
            "effectDescriptor":effect,"artifactManifest":{},"sourceManifest":{},
            "pipelineManifest":{"pipelines":[{"technique":0,"pass":0,"pipeline":{"package":"dlc","id":"compute","kind":"compute"}}]}});
        let expected = expected_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        // Synthetic SPIR-V header for integrity tests only; not executable.
        let mut binary = vec![0u8; 20]; binary[..4].copy_from_slice(&[3,2,35,7]);
        let id = hash(&binary);
        fs::write(run.0.join(format!("{id}.spv")), &binary).unwrap();
        let input = "c".repeat(64); let source = "d".repeat(64); let fingerprint = "e".repeat(64);
        let manifest = json!({"version":1,"status":"compiled-stages-exported","target":"linux-vulkan",
            "binaryFormat":"spirv-vulkan1.1","buildQualified":false,"runtimeQualified":false,
            "effect":effect,"toolchainSha256":toolchain,"pipelineFingerprint":fingerprint,
            "artifacts":[{"sha256":id,"bytes":20}],
            "stages":[{"inputKey":input,"compileIdentity":"f".repeat(64),"role":"compute",
                "sourceEntryPoint":"main","binaryEntryPoint":"main","sourceKey":source,"artifactSha256":id,"bytes":20}],
            "pipelines":[{"key":"1".repeat(64),"pipelineKey":"2".repeat(64),"reflectionKey":"3".repeat(64),
                "phase":"boot","descriptor":{"kind":"compute","stages":{"compute":{"sourceKey":source,"entryPoint":"main"}}},
                "gfx":{"bindings":[]},"stageRefs":[{"role":"compute","inputKey":input,"sourceEntryPoint":"main","sourceKey":source}],
                "consumers":[{"package":"dlc","id":"compute","technique":0,"pass":0}]}]});
        let mut summary: ShaderCompileSummary = serde_json::from_value(json!({"manifestSha256":"",
            "target":"linux-vulkan","binaryFormat":"spirv-vulkan1.1","buildQualified":false,"runtimeQualified":false,
            "toolchainSha256":toolchain,"pipelineFingerprint":fingerprint,"stageCount":1,"artifactCount":1,"pipelineCount":1,"binaryBytes":20,
            "metrics":{"cacheHits":0,"cacheMisses":1,"uniqueStages":1,"uniqueBinaries":1,"binaryBytes":20,"stageProcessingMs":1.0}})).unwrap();
        save(&run.0, &manifest, &mut summary);
        (run, expected, manifest, summary, id)
    }

    fn save(root: &Path, manifest: &Value, summary: &mut ShaderCompileSummary) {
        let bytes = serde_json::to_vec(manifest).unwrap();
        summary.manifest_sha256 = hash(&bytes);
        fs::write(root.join("shader-artifacts.json"),bytes).unwrap();
    }

    #[test]
    fn rejects_binary_tampering_extra_files_and_cancelled_verification() {
        let (run, expected, _, summary, id) = fixture();
        let check = || verify_shader_compilation(&run.0, &expected, summary.clone(), &BuildControl::default());
        let verified = check().unwrap();
        let file = run.0.join(format!("{id}.spv"));
        let good = fs::read(&file).unwrap();
        let mut bad = good.clone(); bad[19] ^= 1; fs::write(&file,bad).unwrap();
        assert!(check().unwrap_err().contains("SHA-256"));
        assert_eq!(verified.files[&format!("{id}.spv")],good);
        fs::write(&file,&good).unwrap();
        fs::write(run.0.join("extra"),b"unexpected").unwrap();
        assert!(check().unwrap_err().contains("Unexpected shader output file"));
        fs::remove_file(run.0.join("extra")).unwrap();
        let control = BuildControl::default(); control.cancel();
        assert!(verify_shader_compilation(&run.0,&expected,summary,&control).unwrap_err().contains("cancelled"));
    }

    #[test]
    fn rejects_manifest_and_reference_tampering_even_with_recomputed_manifest_digest() {
        let (run,expected,original,mut summary,_) = fixture();
        for (pointer,value,diagnostic) in [
            ("/pipelines/0/consumers/0/pass",json!(1),"consumer or stage closure"),
            ("/pipelines/0/stageRefs/0/sourceEntryPoint",json!("different"),"stage reference mismatch"),
            ("/runtimeQualified",json!(true),"qualification"),
            ("/stages/0/artifactSha256",json!("0".repeat(64)),"stage identity or reference"),
        ] {
            let mut altered = original.clone(); *altered.pointer_mut(pointer).unwrap() = value;
            save(&run.0,&altered,&mut summary);
            let error = verify_shader_compilation(&run.0,&expected,summary.clone(),&BuildControl::default()).unwrap_err();
            assert!(error.contains(diagnostic),"{error}");
        }
        save(&run.0,&original,&mut summary);
        summary.manifest_sha256 = "0".repeat(64);
        assert!(verify_shader_compilation(&run.0,&expected,summary,&BuildControl::default()).unwrap_err().contains("manifest SHA-256"));
    }
}

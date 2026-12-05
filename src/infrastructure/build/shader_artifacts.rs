//! Opt-in artifact-only shader publication. Never changes existing game/preview output.
use std::{fs::{self, OpenOptions}, io::{ErrorKind, Write}, path::Path};
use crate::application::{build::{BuildControl, BuildStage, ShaderArtifactBuildOptions}, semantic_generation::valid_fingerprint,
    shader_compilation::{ShaderArtifactReport, ShaderCompileInput, ShaderCompiler}};
use crate::infrastructure::web_compilation::read_plain;
use super::output::StagedOutput;

const OWNER_FILE: &str = ".cocos-shader-output";
const OWNER: &[u8] = b"cocos-shader-artifact-output-v1\n";

fn require_owned(destination: &Path) -> Result<(), String> {
    match fs::symlink_metadata(destination) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Ok(m) if m.file_type().is_dir() => {},
        _ => return Err("Invalid shader artifact output directory".into()),
    }
    if read_plain(&destination.join(OWNER_FILE), OWNER.len() as u64).ok().as_deref() != Some(OWNER) {
        return Err("Refusing to replace unowned shader artifact output".into());
    }
    Ok(())
}
fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    OpenOptions::new().write(true).create_new(true).open(dir.join(name))
        .and_then(|mut f| f.write_all(bytes)).map_err(|e| format!("Write shader artifact {name}: {e}"))
}

/// Resolve only explicit project-relative settings paths, checking each
/// component for symlinks. The project and local host are trusted; this is
/// not a sandbox against concurrent malicious filesystem mutation.
pub(super) fn load_profile_input(project_root: &Path, config: &ShaderArtifactBuildOptions,
    control: &BuildControl) -> Result<ShaderCompileInput, String> {
    control.checkpoint()?;
    config.validate()?;
    let root = fs::canonicalize(project_root).map_err(|e| format!("Project root: {e}"))?;
    fn resolve(root: &Path, relative: &str, directory: bool) -> Result<std::path::PathBuf, String> {
        let mut path = root.to_path_buf();
        let mut parts = relative.split('/').peekable();
        while let Some(part) = parts.next() {
            path.push(part);
            let kind = fs::symlink_metadata(&path).map_err(|e| format!("Shader input {}: {e}", path.display()))?.file_type();
            let must_be_directory = parts.peek().is_some() || directory;
            if (must_be_directory && !kind.is_dir()) || (!must_be_directory && !kind.is_file()) {
                return Err(format!("Expected plain shader input: {}", path.display()));
            }
        }
        Ok(path)
    }
    let request = resolve(&root, &config.request, false)?;
    let source_store = resolve(&root, &config.source_store, true)?;
    let request_json = read_plain(&request, crate::infrastructure::shader_artifacts::MAX_JSON)?;
    if request_json.is_empty() { return Err("Empty shader compile request".into()); }
    control.checkpoint()?;
    Ok(ShaderCompileInput { request_json, source_store })
}

/// Compiler is a trusted application port. Production uses NodeShaderCompiler,
/// which verifies and snapshots every artifact before returning it.
pub fn publish_shader_artifacts(project_root: &Path, compiler: &dyn ShaderCompiler,
    input: &ShaderCompileInput, control: &BuildControl) -> Result<ShaderArtifactReport, String> {
    control.checkpoint()?;
    if control.stage() != BuildStage::Queued { return Err("Shader publication requires fresh build control".into()); }
    let root = std::path::absolute(project_root).map_err(|e| e.to_string())?;
    if !root.is_dir() { return Err("Project root must be a directory".into()); }
    control.advance(BuildStage::Enumerating)?;
    let destination = root.join("build/shader-artifacts");
    let transaction = StagedOutput::begin(&destination)?;
    require_owned(&destination)?;
    control.advance(BuildStage::ShaderCompilation)?;
    let compilation = compiler.compile(input, control)?;
    control.advance(BuildStage::WritingArtifacts)?;
    if compilation.summary.build_qualified || compilation.summary.runtime_qualified
        || !compilation.files.contains_key("shader-artifacts.json") {
        return Err("Invalid shader artifact-only result".into());
    }
    for (name, bytes) in &compilation.files {
        control.checkpoint()?;
        if name != "shader-artifacts.json" && !name.strip_suffix(".spv").is_some_and(valid_fingerprint) {
            return Err("Invalid shader artifact filename".into());
        }
        write_new(transaction.stage(), name, bytes)?;
    }
    write_new(transaction.stage(), OWNER_FILE, OWNER)?;
    let report = ShaderArtifactReport { out_dir: destination.clone(), manifest: destination.join("shader-artifacts.json"),
        summary: compilation.summary };
    control.advance(BuildStage::Publishing)?;
    transaction.publish()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{host_process::RunDirectory, shader_compiler::NodeShaderCompiler};
    use std::{path::PathBuf, time::Duration};

    #[test]
    fn rejects_unowned_output_and_cancelled_job() {
        let run = RunDirectory::create().unwrap();
        let dest = run.0.join("build/shader-artifacts");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("keep"), b"user data").unwrap();
        let compiler = NodeShaderCompiler::new(PathBuf::new(), PathBuf::new(), PathBuf::new(), Duration::from_secs(1));
        let input = ShaderCompileInput { request_json: vec![], source_store: PathBuf::new() };
        assert!(publish_shader_artifacts(&run.0, &compiler, &input, &BuildControl::default()).unwrap_err().contains("unowned"));
        let control = BuildControl::default(); control.cancel();
        assert!(publish_shader_artifacts(&run.0, &compiler, &input, &control).unwrap_err().contains("cancelled"));
        assert_eq!(fs::read(dest.join("keep")).unwrap(), b"user data");
        assert!(!run.0.join("build/.shader-artifacts.publish").exists());
    }

    #[test]
    #[ignore = "requires pinned Engine CLI and Vulkan host compiler fixture"]
    fn actual_engine_shader_publication() {
        let run = RunDirectory::create().unwrap();
        let fixture = PathBuf::from(std::env::var_os("COCOS_SHADER_FIXTURE").expect("shader fixture"));
        let compiler = NodeShaderCompiler::from_host_environment().unwrap();
        let input = ShaderCompileInput { request_json: fs::read(fixture.join("request.json")).unwrap(), source_store: fixture.join("sources") };
        let identity = compiler.identify(&BuildControl::default()).unwrap();
        let legacy = run.0.join("build/web");
        fs::create_dir_all(&legacy).unwrap(); fs::write(legacy.join("keep"), b"old web").unwrap();
        let control = BuildControl::default();
        let first = publish_shader_artifacts(&run.0, &compiler, &input, &control).unwrap();
        assert_eq!(first.summary.toolchain_sha256, identity.toolchain_sha256);
        assert_eq!(first.summary.metrics.cache_misses, 1);
        assert_eq!(control.stage(), BuildStage::Publishing);
        assert!(!control.cancel());
        let prior = fs::read(&first.manifest).unwrap();
        let second = publish_shader_artifacts(&run.0, &compiler, &input, &BuildControl::default()).unwrap();
        assert_eq!(second.summary.manifest_sha256, first.summary.manifest_sha256);
        assert_eq!(second.summary.metrics.cache_hits, 1);
        let mut bad = input.clone();
        let mut request: serde_json::Value = serde_json::from_slice(&bad.request_json).unwrap();
        request["pipelineManifest"]["pipelines"][0]["pipeline"]["bindings"][0]["bufferLayout"][0]["type"] = serde_json::json!("i32");
        bad.request_json = serde_json::to_vec(&request).unwrap();
        assert!(publish_shader_artifacts(&run.0, &compiler, &bad, &BuildControl::default()).unwrap_err().contains("COMPILE_FAILED"));
        assert_eq!(fs::read(&first.manifest).unwrap(), prior);
        assert_eq!(fs::read(legacy.join("keep")).unwrap(), b"old web");
        assert!(!run.0.join("build/.shader-artifacts.publish").exists());
    }
}

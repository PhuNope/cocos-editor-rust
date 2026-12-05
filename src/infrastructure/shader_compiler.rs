//! Trusted machine-local Engine CLI adapter. No shell or project-selected executable.
use std::{fs::{self, File}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use serde::Deserialize;
use serde_json::Value;
use crate::application::{build::BuildControl, semantic_generation::valid_fingerprint,
    shader_compilation::{ShaderCompilation, ShaderCompileInput, ShaderCompileSummary, ShaderCompiler, ShaderToolchainIdentity}};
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

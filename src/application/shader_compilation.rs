//! Shader artifact-only compilation port. Engine owns shader planning and code generation.
use std::{collections::BTreeMap, path::PathBuf};
use serde::{Deserialize, Serialize};
use super::build::BuildControl;

#[derive(Clone, Debug)]
pub struct ShaderCompileInput {
    /// Exact versioned Engine CLI request bytes; no executable configuration.
    pub request_json: Vec<u8>,
    /// Explicit hash-addressed source store, not an arbitrary project path from JSON.
    pub source_store: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderToolchainIdentity {
    pub toolchain_sha256: String,
    pub target: String,
    pub binary_format: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderCompileMetrics {
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub unique_stages: usize,
    pub unique_binaries: usize,
    pub binary_bytes: u64,
    pub stage_processing_ms: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderCompileSummary {
    pub manifest_sha256: String,
    pub target: String,
    pub binary_format: String,
    pub build_qualified: bool,
    pub runtime_qualified: bool,
    pub toolchain_sha256: String,
    pub pipeline_fingerprint: String,
    pub stage_count: usize,
    pub artifact_count: usize,
    pub pipeline_count: usize,
    pub binary_bytes: u64,
    pub metrics: ShaderCompileMetrics,
}

/// Trusted compiler port returns immutable-in-practice snapshots, never child output paths.
#[derive(Debug)]
pub struct ShaderCompilation {
    pub summary: ShaderCompileSummary,
    pub files: BTreeMap<String, Vec<u8>>,
}

pub trait ShaderCompiler: Send + Sync {
    fn compile(&self, input: &ShaderCompileInput, control: &BuildControl) -> Result<ShaderCompilation, String>;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderArtifactReport {
    pub out_dir: PathBuf,
    pub manifest: PathBuf,
    pub summary: ShaderCompileSummary,
}


/// Outer bundle identity and inner compiled artifact summary. The CLI
/// wire response is flat; this application model deliberately is not.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct PreparedShaderCompileSummary {
    pub bundle_sha256: String,
    pub request_sha256: String,
    pub preparation_sha256: String,
    pub compilation: ShaderCompileSummary,
}

#[derive(Debug)]
pub struct PreparedShaderCompilation {
    pub summary: PreparedShaderCompileSummary,
    /// Exact relative names in the Engine prepared bundle, including compiled/.
    pub files: BTreeMap<String, Vec<u8>>,
}

pub trait PreparedShaderCompiler: Send + Sync {
    /// Cross-provenance reuse requires an Engine verifier. Other adapters
    /// retain the existing exact-reuse/full-compile behavior.
    fn supports_provenance_rebind(&self) -> bool { false }
    fn verify_rebound_bundle(&self, _directory: &std::path::Path,
        _entry: &super::shader_batch::ShaderBatchEntry, _control: &BuildControl) -> Result<(), String> {
        Err("Prepared provenance rebinding is unsupported".into())
    }
    fn compile_prepared(&self, input: &super::shader_discovery::PreparedShaderBatch,
        control: &BuildControl) -> Result<PreparedShaderCompilation, String>;
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct PreparedShaderArtifactReport {
    pub out_dir: PathBuf,
    pub bundle_dir: PathBuf,
    pub index: PathBuf,
    pub summary: PreparedShaderCompileSummary,
}

//! Host-independent shader discovery and preparation ports.
use std::{collections::BTreeMap, path::PathBuf};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use super::build::BuildControl;

#[derive(Clone, Debug)]
pub struct ShaderDiscoveryInput {
    pub catalog_json: Vec<u8>,
    pub source_store: PathBuf,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct ShaderDiscoveryCounts {
    pub consumers: usize,
    pub active_pass_uses: usize,
    pub unique_pass_variants: usize,
    pub unique_shader_variants: usize,
    pub disabled_pass_uses: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct ShaderDiscoverySummary {
    pub catalog_sha256: String,
    pub discovery_sha256: String,
    pub discovery_fingerprint: String,
    pub target: String,
    pub toolchain_sha256: String,
    pub counts: ShaderDiscoveryCounts,
    pub build_qualified: bool,
}
#[derive(Debug)]
pub struct ShaderDiscovery {
    pub summary: ShaderDiscoverySummary,
    pub report_json: Vec<u8>,
}
/// Engine-owned renderer policy, never executable host configuration.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag="mode", rename_all="kebab-case", deny_unknown_fields)]
pub enum ShaderPreparationMode {
    Reflected { policy: Value },
    Material { context: Value },
    UiMask { context: Value, stages: Value },
    DynamicMaterial { context: Value, flags: u32 },
    DynamicUiMask { context: Value, stages: Value, flags: u32 },
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all="camelCase")]
pub struct ShaderPreparationSelection {
    pub version: u32,
    pub catalog_sha256: String,
    pub discovery_fingerprint: String,
    pub group_key: String,
    #[serde(flatten)]
    pub mode: ShaderPreparationMode,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct ShaderPreparationSummary {
    pub request_sha256: String,
    pub preparation_sha256: String,
    pub source_count: usize,
    pub source_bytes: u64,
    pub catalog_sha256: String,
    pub discovery_fingerprint: String,
    pub group_key: String,
    pub source_fingerprint: String,
    pub target: String,
    pub toolchain_sha256: String,
    pub pipeline_count: usize,
    pub build_qualified: bool,
    pub runtime_qualified: bool,
}
#[derive(Debug)]
pub struct PreparedShaderBatch {
    pub summary: ShaderPreparationSummary,
    pub request_json: Vec<u8>,
    pub preparation_json: Vec<u8>,
    /// Verified bytes detached from the child process staging directory.
    pub sources: BTreeMap<String, Vec<u8>>,
}
pub trait ShaderDiscoveryService: Send + Sync {
    fn discover(&self, input: &ShaderDiscoveryInput, control: &BuildControl) -> Result<ShaderDiscovery, String>;
}
pub trait ShaderPreparationService: Send + Sync {
    fn prepare(&self, input: &ShaderDiscoveryInput, selection: &ShaderPreparationSelection,
        control: &BuildControl) -> Result<PreparedShaderBatch, String>;
}

//! Independent integrity checks at the discovery/preparation process boundary.
use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};
use serde_json::Value;
use sha2::{Digest, Sha256};
use crate::application::{build::BuildControl, semantic_generation::valid_fingerprint,
    shader_discovery::{PreparedShaderBatch, ShaderDiscovery, ShaderDiscoveryCounts, ShaderDiscoverySummary,
        ShaderPreparationSelection, ShaderPreparationSummary}};
use super::{shader_artifacts::{MAX_JSON, expected_request}, web_compilation::read_plain};

const MAX_TOTAL: u64 = 64 * 1024 * 1024;
pub(super) fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn parse(bytes: &[u8]) -> Result<Value, String> { serde_json::from_slice(bytes).map_err(|e| e.to_string()) }
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key].as_str().ok_or_else(|| format!("Missing shader metadata field {key}"))
}
fn exact(v: &Value, keys: &[&str]) -> Result<(), String> {
    let obj = v.as_object().ok_or("Expected shader metadata object")?;
    if obj.len() != keys.len() || keys.iter().any(|k| !obj.contains_key(*k)) {
        return Err("Unexpected shader metadata fields".into());
    }
    Ok(())
}
fn plain_dir(path: &Path) -> Result<(), String> {
    if !path.is_absolute() || !fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Expected absolute plain shader directory".into());
    }
    Ok(())
}
fn exact_entries(path: &Path, expected: &BTreeSet<String>) -> Result<(), String> {
    plain_dir(path)?;
    let mut seen = BTreeSet::new();
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().into_string().map_err(|_| "Non-UTF-8 shader file")?;
        if !expected.contains(&name) || !seen.insert(name) { return Err("Unexpected shader output entry".into()); }
    }
    if &seen != expected { return Err("Missing shader output entry".into()); }
    Ok(())
}
fn names(values: &[&str]) -> BTreeSet<String> { values.iter().map(|s| (*s).to_owned()).collect() }
pub(super) fn validate_catalog(bytes: &[u8], source: &Path) -> Result<Value, String> {
    plain_dir(source)?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_JSON { return Err("Shader catalog size limit exceeded".into()); }
    let v = parse(bytes)?;
    exact(&v, &["version","request","catalog","chunkCatalog"])?;
    if v["version"].as_u64() != Some(1) || !valid_fingerprint(text(&v["request"], "toolchainSha256")?)
        || v["request"]["features"]["target"].as_str().is_none() {
        return Err("Invalid shader catalog identity".into());
    }
    Ok(v)
}
pub(super) fn verify_discovery(dir: &Path, catalog_bytes: &[u8], catalog: &Value, summary: ShaderDiscoverySummary,
    control: &BuildControl) -> Result<ShaderDiscovery, String> {
    control.checkpoint()?;
    exact_entries(dir, &names(&["discovery.json"]))?;
    let bytes = read_plain(&dir.join("discovery.json"), MAX_JSON)?;
    let v = parse(&bytes)?;
    exact(&v, &["version","catalogSha256","discovery"])?;
    let d = &v["discovery"];
    exact(d,&["version","status","buildQualified","request","planFingerprint","groups","skipped","counts","fingerprint"])?;
    let counts: ShaderDiscoveryCounts = serde_json::from_value(d["counts"].clone()).map_err(|e| e.to_string())?;
    let groups = d["groups"].as_array().ok_or("Missing discovered groups")?;
    let skipped = d["skipped"].as_array().ok_or("Missing skipped shader passes")?;
    if v["version"].as_u64() != Some(1) || d["version"].as_u64() != Some(1)
        || d["status"].as_str() != Some("variants-discovered") || d["buildQualified"].as_bool() != Some(false)
        || summary.build_qualified || digest(catalog_bytes) != summary.catalog_sha256
        || digest(&bytes) != summary.discovery_sha256 || text(&v,"catalogSha256")? != summary.catalog_sha256
        || !valid_fingerprint(&summary.discovery_fingerprint) || text(d,"fingerprint")? != summary.discovery_fingerprint
        || !valid_fingerprint(text(d,"planFingerprint")?)
        || text(&d["request"],"toolchainSha256")? != summary.toolchain_sha256
        || text(&catalog["request"],"toolchainSha256")? != summary.toolchain_sha256
        || text(&d["request"]["features"],"target")? != summary.target
        || text(&catalog["request"]["features"],"target")? != summary.target
        || counts != summary.counts || groups.is_empty() || groups.len() > 8192
        || groups.len() != counts.unique_pass_variants || skipped.len() != counts.disabled_pass_uses
        || counts.unique_shader_variants > 4096 || counts.active_pass_uses.checked_add(counts.disabled_pass_uses).is_none_or(|n| n > 8192) {
        return Err("Shader discovery identity or count mismatch".into());
    }
    let mut keys = BTreeSet::new();
    let mut active = 0usize;
    for group in groups {
        control.checkpoint()?;
        let key = text(group,"key")?;
        let consumers = group["consumers"].as_array().ok_or("Missing shader group consumers")?;
        if !valid_fingerprint(key) || !keys.insert(key) || consumers.is_empty() {
            return Err("Invalid shader discovery group".into());
        }
        active = active.checked_add(consumers.len()).ok_or("Shader group count overflow")?;
    }
    if active != counts.active_pass_uses { return Err("Shader discovery consumer count mismatch".into()); }
    control.checkpoint()?;
    Ok(ShaderDiscovery { summary, report_json: bytes })
}
pub(super) fn verify_preparation(dir: &Path, selection: &ShaderPreparationSelection, catalog: &Value,
    summary: ShaderPreparationSummary, control: &BuildControl) -> Result<PreparedShaderBatch, String> {
    control.checkpoint()?;
    exact_entries(dir, &names(&["request.json","preparation.json","sources"]))?;
    let request_json = read_plain(&dir.join("request.json"), MAX_JSON)?;
    let preparation_json = read_plain(&dir.join("preparation.json"), MAX_JSON)?;
    let expected = expected_request(&request_json)?;
    let request = parse(&request_json)?;
    let provenance = parse(&preparation_json)?;
    let selection_json = serde_json::to_value(selection).map_err(|e| e.to_string())?;
    exact(&provenance,&["version","requestSha256","catalogSha256","discoveryFingerprint","groupKey","sourceFingerprint","mode","variants"])?;
    if summary.build_qualified || summary.runtime_qualified || summary.target != "linux-vulkan"
        || summary.toolchain_sha256 != expected.toolchain || text(&catalog["request"],"toolchainSha256")? != summary.toolchain_sha256
        || summary.catalog_sha256 != selection.catalog_sha256 || summary.discovery_fingerprint != selection.discovery_fingerprint
        || summary.group_key != selection.group_key || !valid_fingerprint(&summary.source_fingerprint)
        || digest(&request_json) != summary.request_sha256 || digest(&preparation_json) != summary.preparation_sha256
        || provenance["version"].as_u64() != Some(1) || text(&provenance,"requestSha256")? != summary.request_sha256
        || text(&provenance,"catalogSha256")? != summary.catalog_sha256
        || text(&provenance,"discoveryFingerprint")? != summary.discovery_fingerprint
        || text(&provenance,"groupKey")? != summary.group_key || text(&provenance,"sourceFingerprint")? != summary.source_fingerprint
        || provenance["mode"] != selection_json["mode"] {
        return Err("Shader preparation identity mismatch".into());
    }
    let pipelines = request["pipelineManifest"]["pipelines"].as_array().ok_or("Missing prepared pipelines")?;
    let ids: BTreeSet<&str> = pipelines.iter().map(|p| text(&p["pipeline"],"id")).collect::<Result<_,_>>()?;
    let variants = provenance["variants"].as_array().ok_or("Missing preparation variants")?;
    let mut mapped = BTreeSet::new();
    let mut uses = 0usize;
    for variant in variants {
        control.checkpoint()?;
        exact(variant,&["pipelineId","consumers"])?;
        let id = text(variant,"pipelineId")?;
        let consumers = variant["consumers"].as_array().ok_or("Missing prepared consumers")?;
        uses = uses.checked_add(consumers.len()).ok_or("Prepared consumer count overflow")?;
        if !ids.contains(id) || !mapped.insert(id) || consumers.is_empty() || uses > 16384 {
            return Err("Invalid preparation consumer mapping".into());
        }
    }
    if mapped != ids || ids.len() != summary.pipeline_count { return Err("Incomplete prepared pipeline mapping".into()); }
    // Engine owns graph and draw-state semantics. Rust independently
    // checks every emitted source byte and the exact source file closure.
    let artifacts = request["artifactManifest"]["artifacts"].as_array().ok_or("Missing source artifacts")?;
    if artifacts.is_empty() || artifacts.len() > 4096 { return Err("Invalid prepared source count".into()); }
    let mut sizes = BTreeMap::new();
    for artifact in artifacts {
        let id = text(artifact,"sha256")?;
        let size = artifact["bytes"].as_u64().filter(|n| *n > 0 && *n <= MAX_JSON).ok_or("Invalid prepared source size")?;
        if !valid_fingerprint(id) || sizes.insert(id.to_owned(), Some(size)).is_some() {
            return Err("Invalid prepared source identity".into());
        }
    }
    let effect = text(&request["effectDescriptor"],"sha256")?;
    if !valid_fingerprint(effect) { return Err("Invalid prepared effect hash".into()); }
    sizes.entry(effect.to_owned()).or_insert(None);
    if sizes.len() != summary.source_count { return Err("Prepared source count mismatch".into()); }
    let source_dir = dir.join("sources");
    exact_entries(&source_dir,&sizes.keys().cloned().collect())?;
    let mut sources = BTreeMap::new();
    let mut total = 0u64;
    for (id, size) in sizes {
        control.checkpoint()?;
        let bytes = read_plain(&source_dir.join(&id),size.unwrap_or(MAX_JSON).min(MAX_TOTAL-total))?;
        if bytes.is_empty() || size.is_some_and(|n| n != bytes.len() as u64) || digest(&bytes) != id {
            return Err("Prepared source size or SHA-256 mismatch".into());
        }
        total += bytes.len() as u64;
        if total > MAX_TOTAL { return Err("Prepared source budget exceeded".into()); }
        sources.insert(id,bytes);
    }
    if total != summary.source_bytes { return Err("Prepared source byte count mismatch".into()); }
    control.checkpoint()?;
    Ok(PreparedShaderBatch { summary, request_json, preparation_json, sources })
}

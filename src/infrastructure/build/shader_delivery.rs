//! Export independently of the original shader aggregate. All payloads are
//! immutable byte snapshots, addressed by SHA-256, with no cross-output links.
use std::{collections::{BTreeMap, BTreeSet}, fs::{self, OpenOptions}, io::{ErrorKind, Write}, path::Path};
use serde_json::Value;
use crate::application::{
    build::{BuildControl, BuildStage},
    semantic_generation::valid_fingerprint,
    shader_delivery::{plan_delivery, package_manifest, plan_delta, DeliveryGroup, ShaderDeliveryManifest, ShaderDeliveryReport, ShaderDeliveryDelta, PackageDeliverySummary},
};
use crate::infrastructure::{prepared_shader_bundle::read_published_bundle, shader_artifacts::MAX_JSON,
    shader_discovery::digest, web_compilation::read_plain};
use super::{output::StagedOutput, shader_batch_verifier::verify_shader_batches};

const MARKER: &str = ".cocos-shader-delivery";
const OWNER: &[u8] = b"cocos-shader-delivery-v1\n";
const MAX_OBJECTS: usize = 8192 + 256 * 4 + 2 + 512;
const MAX_BYTES: u64 = 528 * 1024 * 1024;

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    OpenOptions::new().write(true).create_new(true).open(path)
        .and_then(|mut f| f.write_all(bytes)).map_err(|e| format!("Write delivery object: {e}"))
}

fn owned(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Ok(m) if m.file_type().is_dir()
            && read_plain(&path.join(MARKER), OWNER.len() as u64).ok().as_deref() == Some(OWNER) => Ok(()),
        _ => Err("Refusing to replace unowned shader delivery output".into()),
    }
}

#[derive(Default)]
struct Objects {
    sizes: BTreeMap<String, u64>,
    bytes: u64,
}
impl Objects {
    fn put(&mut self, dir: &Path, bytes: &[u8], control: &BuildControl) -> Result<String, String> {
        control.checkpoint()?;
        let len = bytes.len() as u64;
        if len == 0 || len > MAX_JSON { return Err("Invalid delivery object size".into()); }
        let id = digest(bytes);
        if let Some(previous) = self.sizes.get(&id) {
            if *previous != len { return Err("Conflicting delivery object size".into()); }
        } else {
            if self.sizes.len() >= MAX_OBJECTS { return Err("Delivery object count exceeded".into()); }
            self.bytes = self.bytes.checked_add(len).filter(|n| *n <= MAX_BYTES)
                .ok_or("Delivery object byte budget exceeded")?;
            write_new(&dir.join(&id), bytes)?;
            self.sizes.insert(id.clone(), len);
        }
        Ok(id)
    }
}

fn pinned(path: &Path, sha: &str) -> Result<Vec<u8>, String> {
    let bytes = read_plain(path, MAX_JSON)?;
    if digest(&bytes) != sha { return Err("Shader delivery source digest mismatch".into()); }
    Ok(bytes)
}

/// A trusted aggregate receipt is required from the caller. Locks serialize
/// cooperating publishers; this operation never publishes to the source.
pub fn publish_shader_delivery(project: &Path, receipt: &str, control: &BuildControl)
    -> Result<ShaderDeliveryReport, String> {
    control.checkpoint()?;
    if control.stage() != BuildStage::Queued || !valid_fingerprint(receipt) {
        return Err("Shader delivery requires fresh control and trusted receipt".into());
    }
    let root = fs::canonicalize(project).map_err(|e| e.to_string())?;
    if !root.is_dir() { return Err("Expected project directory".into()); }
    control.advance(BuildStage::Enumerating)?;
    let source = root.join("build/shader-batches");
    let destination = root.join("build/shader-delivery");
    let _source_lock = StagedOutput::begin(&source)?;
    let index = verify_shader_batches(&source, receipt, control)?;
    let index_bytes = pinned(&source.join("shader-batches.json"), receipt)?;
    let discovery_bytes = pinned(&source.join("discovery.json"), &index.discovery_sha256)?;
    let raw: Value = serde_json::from_slice(&discovery_bytes).map_err(|e| e.to_string())?;
    let discovery = &raw["discovery"];
    let plan = plan_delivery(discovery)?;
    let groups = discovery["groups"].as_array().ok_or("Missing delivery groups")?;
    let transaction = StagedOutput::begin(&destination)?;
    owned(&destination)?;
    let stage = transaction.stage();
    let store = stage.join("objects");
    fs::create_dir(&store).map_err(|e| e.to_string())?;
    let mut objects = Objects::default();
    objects.put(&store, &index_bytes, control)?;
    objects.put(&store, &discovery_bytes, control)?;
    let mut delivered = Vec::new();
    control.advance(BuildStage::WritingArtifacts)?;
    for entry in &index.batches {
        control.checkpoint()?;
        let group = groups.iter().find(|g| g["key"].as_str() == Some(entry.group_key.as_str()))
            .ok_or("Missing delivery source group")?;
        let files = read_published_bundle(&source.join("batches").join(&entry.group_key),
            entry, &index, group, control)?;
        let mut refs = BTreeMap::new();
        for (name, bytes) in files {
            refs.insert(name, objects.put(&store, &bytes, control)?);
        }
        delivered.push(DeliveryGroup { group_key: entry.group_key.clone(), files: refs });
    }
    let mut manifest = ShaderDeliveryManifest {
        version: 2, status: "shader-delivery-published".into(), target: index.target,
        toolchain_sha256: index.toolchain_sha256, source_index_sha256: receipt.into(),
        discovery_sha256: index.discovery_sha256, build_qualified: false, runtime_qualified: false,
        plan, groups: delivered, package_manifests: BTreeMap::new(),
        objects: BTreeMap::new(), unique_bytes: objects.bytes,
    };
    // Keep one canonical inventory in memory at a time. Its payload includes
    // group files, not a reference back to the global manifest (no hash cycle).
    std::mem::swap(&mut manifest.objects, &mut objects.sizes);
    let mut packages = Vec::with_capacity(manifest.plan.packages.len());
    for package in &manifest.plan.packages {
        control.checkpoint()?;
        let inventory = package_manifest(&manifest, package)?;
        let bytes = serde_json::to_vec(&inventory).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_JSON { return Err("Package manifest budget exceeded".into()); }
        // The payload inventory never includes other package manifest objects.
        // Temporarily lend the inventory map to the content store.
        std::mem::swap(&mut manifest.objects, &mut objects.sizes);
        let id = objects.put(&store, &bytes, control)?;
        std::mem::swap(&mut manifest.objects, &mut objects.sizes);
        packages.push(PackageDeliverySummary {
            id: package.id.clone(), phase: package.phase.clone(), dependencies: package.dependencies.clone(),
            direct_group_count: package.direct_groups.len(), required_group_count: package.required_groups.len(),
            object_count: inventory.objects.len(), unique_bytes: inventory.unique_bytes, manifest_sha256: id.clone(),
        });
        manifest.package_manifests.insert(package.id.clone(), id);
    }
    manifest.unique_bytes = objects.bytes;
    let bytes = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_JSON { return Err("Delivery manifest budget exceeded".into()); }
    let sha = digest(&bytes);
    write_new(&stage.join(MARKER), OWNER)?;
    write_new(&stage.join("shader-delivery.json"), &bytes)?;
    verify_shader_delivery(stage, &sha, control)?;
    control.advance(BuildStage::Publishing)?;
    transaction.publish()?;
    Ok(ShaderDeliveryReport { out_dir: destination, manifest_sha256: sha,
        package_count: manifest.plan.packages.len(), boot_group_count: manifest.plan.boot_groups.len(),
        group_count: manifest.groups.len(), unique_object_count: manifest.objects.len(),
        unique_bytes: manifest.unique_bytes, package_manifest_count: manifest.package_manifests.len(), packages })
}

fn exact(dir: &Path, files: &BTreeSet<String>, dirs: &BTreeSet<String>) -> Result<(), String> {
    if !fs::symlink_metadata(dir).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Expected plain delivery directory".into());
    }
    let mut actual_files = BTreeSet::new();
    let mut actual_dirs = BTreeSet::new();
    for e in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let name = e.file_name().into_string().map_err(|_| "Invalid delivery filename")?;
        let kind = e.file_type().map_err(|e| e.to_string())?;
        if kind.is_file() { actual_files.insert(name); }
        else if kind.is_dir() { actual_dirs.insert(name); }
        else { return Err("Unexpected delivery entry".into()); }
        if actual_files.len() > files.len() || actual_dirs.len() > dirs.len() {
            return Err("Unexpected delivery entry count".into());
        }
    }
    if &actual_files != files || &actual_dirs != dirs { return Err("Unexpected delivery file closure".into()); }
    Ok(())
}

/// Offline transport integrity, not a signature or GPU qualification.
/// The manifest digest must be pinned independently by a trusted caller.
pub fn verify_shader_delivery(dir: &Path, sha: &str, control: &BuildControl)
    -> Result<ShaderDeliveryManifest, String> {
    control.checkpoint()?;
    if !dir.is_absolute() || !valid_fingerprint(sha) { return Err("Invalid delivery verification input".into()); }
    exact(dir, &BTreeSet::from([MARKER.into(), "shader-delivery.json".into()]),
        &BTreeSet::from(["objects".into()]))?;
    if read_plain(&dir.join(MARKER), OWNER.len() as u64)? != OWNER { return Err("Invalid delivery marker".into()); }
    let manifest: ShaderDeliveryManifest = serde_json::from_slice(&pinned(&dir.join("shader-delivery.json"), sha)?)
        .map_err(|e| e.to_string())?;
    if ![1, 2].contains(&manifest.version) || manifest.status != "shader-delivery-published" || manifest.target != "linux-vulkan"
        || manifest.build_qualified || manifest.runtime_qualified || manifest.groups.is_empty()
        || manifest.groups.len() > 256 || manifest.objects.len() > MAX_OBJECTS || manifest.unique_bytes > MAX_BYTES
        || (manifest.version == 1 && !manifest.package_manifests.is_empty())
        || (manifest.version == 2 && (manifest.package_manifests.is_empty() || manifest.package_manifests.len() > 512))
        || [&manifest.toolchain_sha256, &manifest.source_index_sha256, &manifest.discovery_sha256].iter()
            .any(|id| !valid_fingerprint(id)) { return Err("Invalid shader delivery manifest identity".into()); }
    let store = dir.join("objects");
    let mut total = 0u64;
    for (id, len) in &manifest.objects {
        control.checkpoint()?;
        if !valid_fingerprint(id) || *len == 0 || *len > MAX_JSON { return Err("Invalid delivery object reference".into()); }
        total = total.checked_add(*len).filter(|n| *n <= MAX_BYTES).ok_or("Delivery byte budget exceeded")?;
    }
    if total != manifest.unique_bytes { return Err("Delivery byte accounting mismatch".into()); }
    exact(&store, &manifest.objects.keys().cloned().collect(), &BTreeSet::new())?;
    for (id, len) in &manifest.objects {
        control.checkpoint()?;
        let bytes = read_plain(&store.join(id), *len)?;
        if bytes.len() as u64 != *len || digest(&bytes) != *id {
            return Err("Delivery object SHA-256 or size mismatch".into());
        }
    }
    let index: crate::application::shader_batch::ShaderBatchIndex = serde_json::from_slice(
        &pinned(&store.join(&manifest.source_index_sha256), &manifest.source_index_sha256)?).map_err(|e| e.to_string())?;
    let raw: Value = serde_json::from_slice(&pinned(&store.join(&manifest.discovery_sha256), &manifest.discovery_sha256)?)
        .map_err(|e| e.to_string())?;
    if index.version != 1 || index.status != "shader-batches-published"
        || raw["version"].as_u64() != Some(1) || raw["catalogSha256"] != index.catalog_sha256
        || raw["discovery"]["fingerprint"] != index.discovery_fingerprint
        || raw["discovery"]["request"]["toolchainSha256"] != index.toolchain_sha256
        || raw["discovery"]["request"]["features"]["target"] != index.target
        || index.target != manifest.target || index.toolchain_sha256 != manifest.toolchain_sha256
        || index.discovery_sha256 != manifest.discovery_sha256 || index.build_qualified || index.runtime_qualified
        || index.batches.len() != manifest.groups.len() || plan_delivery(&raw["discovery"])? != manifest.plan {
        return Err("Delivery source index or package plan mismatch".into());
    }
    let demanded: BTreeSet<_> = manifest.plan.packages.iter().flat_map(|p| p.direct_groups.iter().cloned()).collect();
    if demanded != manifest.groups.iter().map(|g| g.group_key.clone()).collect() {
        return Err("Delivery package/group closure mismatch".into());
    }
    let mut used = BTreeSet::from([manifest.source_index_sha256.clone(), manifest.discovery_sha256.clone()]);
    let mut prior = "";
    for (group, entry) in manifest.groups.iter().zip(&index.batches) {
        control.checkpoint()?;
        if group.group_key != entry.group_key || group.group_key.as_str() <= prior
            || !valid_fingerprint(&group.group_key) || entry.artifact_count > 2048
            || group.files.len() != entry.artifact_count + 4
            || [&entry.request_sha256,&entry.preparation_sha256,&entry.bundle_sha256,&entry.manifest_sha256]
                .iter().any(|s| !valid_fingerprint(s)) {
            return Err("Delivery group identity or count mismatch".into());
        }
        prior = &group.group_key;
        for (name, hash) in [("request.json", &entry.request_sha256), ("preparation.json", &entry.preparation_sha256),
            ("prepared-bundle.json", &entry.bundle_sha256), ("compiled/shader-artifacts.json", &entry.manifest_sha256)] {
            if group.files.get(name) != Some(hash) { return Err("Delivery metadata identity mismatch".into()); }
        }
        let compiled: Value = serde_json::from_slice(&pinned(&store.join(&entry.manifest_sha256), &entry.manifest_sha256)?)
            .map_err(|e| e.to_string())?;
        let artifacts = compiled["artifacts"].as_array().filter(|a| a.len() == entry.artifact_count)
            .ok_or("Delivery compiled artifact count mismatch")?;
        let mut expected = BTreeSet::from(["request.json".to_owned(), "preparation.json".into(),
            "prepared-bundle.json".into(), "compiled/shader-artifacts.json".into()]);
        for artifact in artifacts {
            let id = artifact["sha256"].as_str().filter(|s| valid_fingerprint(s)).ok_or("Invalid delivery binary digest")?;
            let name = format!("compiled/{id}.spv");
            if !expected.insert(name.clone()) || group.files.get(&name).map(String::as_str) != Some(id)
                || manifest.objects.get(id).copied() != artifact["bytes"].as_u64() {
                return Err("Delivery compiled binary mapping mismatch".into());
            }
        }
        if group.files.keys().cloned().collect::<BTreeSet<_>>() != expected {
            return Err("Delivery group file closure mismatch".into());
        }
        for id in group.files.values() {
            if !manifest.objects.contains_key(id) { return Err("Missing delivery object".into()); }
            used.insert(id.clone());
        }
    }
    if manifest.version == 2 {
        if manifest.package_manifests.len() != manifest.plan.packages.len() {
            return Err("Delivery package manifest count mismatch".into());
        }
        for package in &manifest.plan.packages {
            control.checkpoint()?;
            let id = manifest.package_manifests.get(&package.id).filter(|id| valid_fingerprint(id))
                .ok_or("Missing package manifest digest")?;
            if !manifest.objects.contains_key(id) { return Err("Missing package manifest object".into()); }
            let expected = serde_json::to_vec(&package_manifest(&manifest, package)?).map_err(|e| e.to_string())?;
            if expected.len() as u64 > MAX_JSON || pinned(&store.join(id), id)? != expected {
                return Err("Package manifest projection mismatch".into());
            }
            used.insert(id.clone());
        }
    }
    if used != manifest.objects.keys().cloned().collect() { return Err("Unreferenced delivery objects".into()); }
    control.checkpoint()?;
    Ok(manifest)
}

 /// Compare complete independently verified stores. The result is a detached
/// transport plan; no files are moved, deleted, downloaded or activated.
pub fn compare_shader_delivery(base: &Path, base_sha: &str, target: &Path, target_sha: &str,
    control: &BuildControl) -> Result<ShaderDeliveryDelta, String> {
    let base = verify_shader_delivery(base, base_sha, control)?;
    let next = verify_shader_delivery(target, target_sha, control)?;
    let manifest_bytes = pinned(&target.join("shader-delivery.json"), target_sha)?.len() as u64;
    control.checkpoint()?;
    plan_delta(&base, base_sha, &next, target_sha, manifest_bytes)
}

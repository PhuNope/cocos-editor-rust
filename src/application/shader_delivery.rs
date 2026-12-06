//! Deterministic shader delivery plan, independent of filesystem and UI.
//! Package demand is based on actual discovery consumers, not effect ownership.
use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use super::semantic_generation::valid_fingerprint;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageDelivery {
    pub id: String,
    pub phase: String,
    pub dependencies: Vec<String>,
    pub direct_groups: Vec<String>,
    pub required_groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeliveryPlan {
    pub packages: Vec<PackageDelivery>,
    pub boot_groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeliveryGroup {
    pub group_key: String,
    /// Relative bundle file name -> content-addressed object SHA-256.
    pub files: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderDeliveryManifest {
    pub version: u32,
    pub status: String,
    pub target: String,
    pub toolchain_sha256: String,
    pub source_index_sha256: String,
    pub discovery_sha256: String,
    pub build_qualified: bool,
    pub runtime_qualified: bool,
    pub plan: DeliveryPlan,
    pub groups: Vec<DeliveryGroup>,
    /// V2: opaque package ID -> independently addressable package manifest.
    /// V1 readers did not have this field.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub package_manifests: BTreeMap<String, String>,
    /// Includes the original aggregate index/discovery metadata.
    pub objects: BTreeMap<String, u64>,
    pub unique_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderDeliveryReport {
    pub out_dir: std::path::PathBuf,
    pub manifest_sha256: String,
    pub package_count: usize,
    pub boot_group_count: usize,
    pub group_count: usize,
    pub unique_object_count: usize,
    pub unique_bytes: u64,
    #[serde(default)]
    pub package_manifest_count: usize,
    #[serde(default)]
    pub packages: Vec<PackageDeliverySummary>,
}

/// Compact worker-produced UI projection; never read object files per frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageDeliverySummary {
    pub id: String,
    pub phase: String,
    pub dependencies: Vec<String>,
    pub direct_group_count: usize,
    pub required_group_count: usize,
    pub object_count: usize,
    pub unique_bytes: u64,
    pub manifest_sha256: String,
}

/// One-shot commands, intentionally not persisted in BuildOptions or profiles.
#[derive(Clone, Debug)]
pub enum ShaderDeliveryAction {
    Package { receipt: String },
    Compare { base_dir: std::path::PathBuf, base_sha256: String, target_sha256: String },
    Transfer { target_sha256: String, scope: super::shader_transfer::TransferScope, cache_dir: Option<std::path::PathBuf> },
}

impl ShaderDeliveryAction {
    pub fn validate(&self) -> Result<(), String> {
        let valid = match self {
            Self::Package { receipt } => valid_fingerprint(receipt),
            Self::Compare { base_dir, base_sha256, target_sha256 } =>
                base_dir.is_absolute() && valid_fingerprint(base_sha256) && valid_fingerprint(target_sha256),
            Self::Transfer { target_sha256, scope, cache_dir } =>
                valid_fingerprint(target_sha256) && scope.validate().is_ok()
                    && cache_dir.as_ref().is_none_or(|p|p.is_absolute()),
        };
        if !valid { return Err("Shader delivery requires an absolute archive path and trusted SHA-256 digests (as applicable)".into()); }
        Ok(())
    }
}

/// Standalone package payload inventory; its hash is pinned by the global
/// manifest. Includes transitive group mappings, but not the global audit
/// index/discovery or other packages' manifest objects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderPackageManifest {
    pub version: u32,
    pub status: String,
    pub target: String,
    pub toolchain_sha256: String,
    pub package: PackageDelivery,
    pub groups: Vec<DeliveryGroup>,
    pub objects: BTreeMap<String, u64>,
    pub unique_bytes: u64,
    pub runtime_qualified: bool,
}

/// Derive canonical package bytes from already verified group/file mappings.
/// Package IDs are opaque keys; only object digests are filesystem names.
pub fn package_manifest(manifest: &ShaderDeliveryManifest, package: &PackageDelivery)
    -> Result<ShaderPackageManifest, String> {
    let groups_by_key: BTreeMap<_, _> = manifest.groups.iter().map(|g| (g.group_key.as_str(), g)).collect();
    if groups_by_key.len() != manifest.groups.len() {
        return Err("Duplicate delivery group".into());
    }
    let mut groups = Vec::with_capacity(package.required_groups.len());
    let mut objects = BTreeMap::new();
    let mut unique_bytes = 0u64;
    let mut previous = "";
    for key in &package.required_groups {
        if key.as_str() <= previous { return Err("Invalid package group order".into()); }
        previous = key;
        let group = groups_by_key.get(key.as_str()).ok_or("Missing required package group")?;
        for id in group.files.values() {
            let len = *manifest.objects.get(id).ok_or("Missing package object")?;
            if objects.insert(id.clone(), len).is_none() {
                unique_bytes = unique_bytes.checked_add(len).ok_or("Package byte count overflow")?;
            }
        }
        groups.push((**group).clone());
    }
    Ok(ShaderPackageManifest { version: 1, status: "shader-package-published".into(),
        target: manifest.target.clone(), toolchain_sha256: manifest.toolchain_sha256.clone(),
        package: package.clone(), groups, objects, unique_bytes, runtime_qualified: false })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderDeliveryDelta {
    pub version: u32,
    pub status: String,
    pub base_manifest_sha256: String,
    pub target_manifest_sha256: String,
    pub target: String,
    pub toolchain_sha256: String,
    /// Missing objects assuming a complete verified base store.
    pub download_objects: BTreeMap<String, u64>,
    pub reused_objects: BTreeMap<String, u64>,
    /// Advisory only; other versions/packages can still reference these.
    pub obsolete_objects: BTreeMap<String, u64>,
    pub download_bytes: u64,
    pub reused_bytes: u64,
    pub target_manifest_bytes: u64,
    pub added_packages: Vec<String>,
    pub changed_packages: Vec<String>,
    pub removed_packages: Vec<String>,
    pub runtime_qualified: bool,
}

/// Compare verified manifests only. This never performs network IO,
/// cache eviction or runtime activation.
pub fn plan_delta(base: &ShaderDeliveryManifest, base_sha: &str,
    target: &ShaderDeliveryManifest, target_sha: &str, target_manifest_bytes: u64)
    -> Result<ShaderDeliveryDelta, String> {
    if !valid_fingerprint(base_sha) || !valid_fingerprint(target_sha)
        || base.target != target.target || base.toolchain_sha256 != target.toolchain_sha256 {
        return Err("Delta requires matching target and toolchain and pinned manifest digests".into());
    }
    let mut download_objects = BTreeMap::new();
    let mut reused_objects = BTreeMap::new();
    let mut obsolete_objects = BTreeMap::new();
    let (mut download_bytes, mut reused_bytes) = (0u64, 0u64);
    for (id, len) in &target.objects {
        match base.objects.get(id) {
            Some(old) if old == len => {
                reused_objects.insert(id.clone(), *len);
                reused_bytes = reused_bytes.checked_add(*len).ok_or("Delta reused bytes overflow")?;
            }
            Some(_) => return Err("Conflicting content-addressed object sizes".into()),
            None => {
                download_objects.insert(id.clone(), *len);
                download_bytes = download_bytes.checked_add(*len).ok_or("Delta download bytes overflow")?;
            }
        }
    }
    for (id, len) in &base.objects {
        if !target.objects.contains_key(id) { obsolete_objects.insert(id.clone(), *len); }
    }
    if download_bytes.checked_add(reused_bytes) != Some(target.unique_bytes) {
        return Err("Delta object byte accounting mismatch".into());
    }
    let old_ids: BTreeSet<_> = base.plan.packages.iter().map(|p| p.id.clone()).collect();
    let new_ids: BTreeSet<_> = target.plan.packages.iter().map(|p| p.id.clone()).collect();
    let added_packages = new_ids.difference(&old_ids).cloned().collect();
    let removed_packages = old_ids.difference(&new_ids).cloned().collect();
    // Legacy v1 has no package digest; compare the canonical projection
    // rather than incorrectly claiming an unchanged package is identical.
    let mut changed_packages = Vec::new();
    for id in old_ids.intersection(&new_ids) {
        let changed = match (base.package_manifests.get(id), target.package_manifests.get(id)) {
            (Some(a), Some(b)) => a != b,
            _ => {
                let a = base.plan.packages.iter().find(|p| &p.id == id).ok_or("Missing base package")?;
                let b = target.plan.packages.iter().find(|p| &p.id == id).ok_or("Missing target package")?;
                package_manifest(base, a)? != package_manifest(target, b)?
            }
        };
        if changed { changed_packages.push(id.clone()); }
    }
    Ok(ShaderDeliveryDelta { version: 1, status: "shader-delta-planned".into(),
        base_manifest_sha256: base_sha.into(), target_manifest_sha256: target_sha.into(),
        target: target.target.clone(), toolchain_sha256: target.toolchain_sha256.clone(),
        download_objects, reused_objects, obsolete_objects, download_bytes, reused_bytes,
        target_manifest_bytes: if base_sha == target_sha { 0 } else { target_manifest_bytes },
        added_packages, changed_packages, removed_packages, runtime_qualified: false })
}

fn token(v: &Value) -> Result<String, String> {
    let s = v.as_str().ok_or("Missing package identity")?;
    if s.is_empty() || s.len() > 128 || !s.bytes().all(|b|
        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':' | b'/')) {
        return Err("Invalid package identity".into());
    }
    Ok(s.to_owned())
}

fn tokens(v: &Value, max: usize) -> Result<BTreeSet<String>, String> {
    let values = v.as_array().filter(|a| a.len() <= max).ok_or("Invalid package list")?;
    let result = values.iter().map(token).collect::<Result<BTreeSet<_>, _>>()?;
    if result.len() != values.len() { return Err("Duplicate package identity".into()); }
    Ok(result)
}

fn visit(id: &str, graph: &BTreeMap<String, BTreeSet<String>>,
    active: &mut BTreeSet<String>, done: &mut BTreeSet<String>) -> Result<(), String> {
    if done.contains(id) { return Ok(()); }
    if !active.insert(id.into()) { return Err("Package dependency cycle".into()); }
    for dep in graph.get(id).ok_or("Unknown package dependency")? {
        visit(dep, graph, active, done)?;
    }
    active.remove(id);
    done.insert(id.into());
    Ok(())
}

fn closure(graph: &BTreeMap<String, BTreeSet<String>>, roots: &BTreeSet<String>) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    let mut stack: Vec<_> = roots.iter().cloned().collect();
    while let Some(id) = stack.pop() {
        if result.insert(id.clone()) {
            stack.extend(graph[&id].iter().cloned());
        }
    }
    result
}

/// Input is discovery from a receipt-verified aggregate. Check the graph
/// independently; package names remain opaque IDs and never become paths.
pub fn plan_delivery(discovery: &Value) -> Result<DeliveryPlan, String> {
    let request = &discovery["request"];
    let packages = request["packages"].as_array().filter(|p| p.len() <= 512)
        .ok_or("Invalid delivery package count")?;
    let mut graph = BTreeMap::new();
    for package in packages {
        if graph.insert(token(&package["id"])?, tokens(&package["dependencies"], 128)?).is_some() {
            return Err("Duplicate delivery package".into());
        }
    }
    let mut done = BTreeSet::new();
    for id in graph.keys() { visit(id, &graph, &mut BTreeSet::new(), &mut done)?; }
    let boot = tokens(&request["boot"], 512)?;
    let demand = tokens(&request["onDemand"], 512)?;
    let roots = boot.union(&demand).cloned().collect::<BTreeSet<_>>();
    if roots.iter().any(|id| !graph.contains_key(id)) { return Err("Unknown delivery root".into()); }
    let eager = closure(&graph, &boot);
    let selected = closure(&graph, &roots);
    let mut direct: BTreeMap<String, BTreeSet<String>> =
        selected.iter().map(|id| (id.clone(), BTreeSet::new())).collect();
    let mut group_keys = BTreeSet::new();
    let mut uses = 0usize;
    let groups = discovery["groups"].as_array().filter(|g| !g.is_empty() && g.len() <= 256)
        .ok_or("Invalid delivery group count")?;
    for group in groups {
        let key = group["key"].as_str().filter(|s| valid_fingerprint(s)).ok_or("Invalid delivery group key")?;
        if !group_keys.insert(key) { return Err("Duplicate delivery group".into()); }
        let owner = token(&group["owner"])?;
        let consumers = group["consumers"].as_array().filter(|c| !c.is_empty()).ok_or("Missing delivery consumers")?;
        for consumer in consumers {
            uses += 1;
            if uses > 8192 { return Err("Delivery consumer budget exceeded".into()); }
            let id = token(&consumer["package"])?;
            let entry = direct.get_mut(&id).ok_or("Consumer package is not selected")?;
            if !closure(&graph, &BTreeSet::from([id])).contains(&owner) {
                return Err("Consumer cannot reach effect owner".into());
            }
            entry.insert(key.to_owned());
        }
    }
    let mut result = Vec::new();
    let mut boot_groups = BTreeSet::new();
    for id in selected {
        let required = closure(&graph, &BTreeSet::from([id.clone()])).iter()
            .flat_map(|dep| direct[dep].iter().cloned()).collect::<BTreeSet<_>>();
        if eager.contains(&id) { boot_groups.extend(required.iter().cloned()); }
        result.push(PackageDelivery {
            phase: if eager.contains(&id) { "boot" } else { "on-demand" }.into(),
            dependencies: graph[&id].iter().cloned().collect(),
            direct_groups: direct[&id].iter().cloned().collect(),
            required_groups: required.into_iter().collect(),
            id,
        });
    }
    Ok(DeliveryPlan { packages: result, boot_groups: boot_groups.into_iter().collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture() -> Value {
        json!({"request":{"boot":["core"],"onDemand":["dlc"],"packages":[
            {"id":"dlc","dependencies":["shared"]},{"id":"core","dependencies":["shared"]},
            {"id":"shared","dependencies":[]},{"id":"unused","dependencies":[]}]},
            "groups":[{"key":"a".repeat(64),"owner":"shared","consumers":[{"package":"core"},{"package":"dlc"}]},
            {"key":"b".repeat(64),"owner":"shared","consumers":[{"package":"dlc"}]},
            {"key":"c".repeat(64),"owner":"shared","consumers":[{"package":"shared"}]}]})
    }
    #[test]
    fn package_demand_does_not_promote_dlc_only_shader_to_boot() {
        let plan = plan_delivery(&fixture()).unwrap();
        assert_eq!(plan.boot_groups, vec!["a".repeat(64), "c".repeat(64)]);
        let dlc = plan.packages.iter().find(|p| p.id == "dlc").unwrap();
        assert_eq!(dlc.phase, "on-demand");
        assert_eq!(dlc.required_groups, vec!["a".repeat(64), "b".repeat(64), "c".repeat(64)]);
        assert_eq!(plan.packages.len(), 3);
        let mut reordered = fixture();
        reordered["request"]["packages"].as_array_mut().unwrap().reverse();
        reordered["groups"].as_array_mut().unwrap().reverse();
        assert_eq!(plan_delivery(&reordered).unwrap(), plan);
    }
    fn inventory() -> ShaderDeliveryManifest {
        let plan = plan_delivery(&fixture()).unwrap();
        let groups = ["a","b","c"].into_iter().map(|key| DeliveryGroup {
            group_key: key.repeat(64),
            files: BTreeMap::from([("compiled/shared.spv".into(), "d".repeat(64)),
                ("preparation.json".into(), match key { "a" => "1", "b" => "2", _ => "3" }.repeat(64))]),
        }).collect();
        ShaderDeliveryManifest { version: 1, status: "shader-delivery-published".into(),
            target: "linux-vulkan".into(), toolchain_sha256: "e".repeat(64),
            source_index_sha256: "f".repeat(64), discovery_sha256: "0".repeat(64),
            build_qualified: false, runtime_qualified: false, plan, groups,
            package_manifests: BTreeMap::new(),
            objects: BTreeMap::from([("d".repeat(64), 20), ("1".repeat(64), 10),
                ("2".repeat(64), 10), ("3".repeat(64), 10)]), unique_bytes: 50 }
    }
    #[test]
    fn package_inventory_deduplicates_dependency_objects() {
        let manifest = inventory();
        let core = package_manifest(&manifest, &manifest.plan.packages[0]).unwrap();
        assert_eq!(core.package.id, "core");
        assert_eq!(core.groups.len(), 2);
        assert_eq!(core.objects.len(), 3);
        assert_eq!(core.unique_bytes, 40);
        assert!(!core.objects.contains_key(&"2".repeat(64)));
        let dlc = package_manifest(&manifest, &manifest.plan.packages[1]).unwrap();
        assert_eq!(dlc.groups.len(), 3);
        assert_eq!(dlc.unique_bytes, 50);
    }
    #[test]
    fn delta_counts_only_missing_content_and_never_requests_deletion() {
        let base = inventory();
        let mut next = base.clone();
        next.groups[1].files.insert("preparation.json".into(), "4".repeat(64));
        next.objects.remove(&"2".repeat(64));
        next.objects.insert("4".repeat(64), 12);
        next.unique_bytes = 52;
        let delta = plan_delta(&base, &"a".repeat(64), &next, &"b".repeat(64), 100).unwrap();
        assert_eq!(delta.download_objects, BTreeMap::from([("4".repeat(64), 12)]));
        assert_eq!(delta.obsolete_objects, BTreeMap::from([("2".repeat(64), 10)]));
        assert_eq!(delta.reused_bytes, 40);
        assert_eq!(delta.target_manifest_bytes, 100);
        assert_eq!(delta.changed_packages, vec!["dlc".to_owned()]);
        let same = plan_delta(&base, &"a".repeat(64), &base, &"a".repeat(64), 100).unwrap();
        assert_eq!(same.download_bytes + same.target_manifest_bytes, 0);
        assert!(same.changed_packages.is_empty());
        next.toolchain_sha256 = "f".repeat(64);
        assert!(plan_delta(&base, &"a".repeat(64), &next, &"b".repeat(64), 100).is_err());
    }
    #[test]
    fn rejects_invalid_graph_and_consumer_reachability() {
        let mut v = fixture();
        v["request"]["packages"][2]["dependencies"] = json!(["dlc"]);
        assert!(plan_delivery(&v).is_err());
        let mut v = fixture();
        v["groups"][0]["owner"] = json!("unused");
        assert!(plan_delivery(&v).is_err());
        let mut v = fixture();
        v["groups"][0]["consumers"][0]["package"] = json!("unused");
        assert!(plan_delivery(&v).is_err());
    }
}

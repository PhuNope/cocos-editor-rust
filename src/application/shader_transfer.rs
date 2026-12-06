//! Scoped, read-only shader transfer planning. No transport or activation.
use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
use super::{semantic_generation::valid_fingerprint, shader_delivery::ShaderDeliveryManifest};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum TransferScope {
    #[default]
    Boot,
    Package { id: String },
}

impl TransferScope {
    pub fn validate(&self) -> Result<(), String> {
        if let Self::Package { id } = self {
            if id.is_empty() || id.len() > 128 || !id.bytes().all(|b|
                b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':' | b'/')) {
                return Err("Invalid package ID".into());
            }
        }
        Ok(())
    }
}

/// Inventory excludes global audit objects (source index and discovery).
/// Package manifests and all dependency group files are included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferInventory {
    pub packages: Vec<String>,
    pub groups: Vec<String>,
    pub objects: BTreeMap<String, u64>,
}

pub fn required_inventory(manifest: &ShaderDeliveryManifest, scope: &TransferScope)
    -> Result<TransferInventory, String> {
    scope.validate()?;
    if manifest.version != 2 { return Err("Scoped transfer requires a v2 delivery; repackage legacy v1".into()); }
    let packages: BTreeMap<_, _> = manifest.plan.packages.iter().map(|p| (p.id.as_str(), p)).collect();
    if packages.len() != manifest.plan.packages.len() || packages.len() > 512 {
        return Err("Invalid scoped package graph".into());
    }
    let mut pending: Vec<&str> = match scope {
        TransferScope::Boot => packages.values().filter(|p| p.phase == "boot").map(|p| p.id.as_str()).collect(),
        TransferScope::Package { id } => vec![id.as_str()],
    };
    let mut selected = BTreeSet::new();
    let mut groups = BTreeSet::new();
    let mut objects = BTreeMap::new();
    let mut add = |hash: &str| -> Result<(), String> {
        if !valid_fingerprint(hash) { return Err("Invalid scoped object hash".into()); }
        let len = *manifest.objects.get(hash).ok_or("Missing scoped object inventory")?;
        if len == 0 { return Err("Empty scoped object".into()); }
        objects.insert(hash.to_owned(), len);
        Ok(())
    };
    while let Some(id) = pending.pop() {
        if !selected.insert(id) { continue; }
        let package = packages.get(id).ok_or("Unknown selected package or dependency")?;
        pending.extend(package.dependencies.iter().map(String::as_str));
        groups.extend(package.required_groups.iter().map(String::as_str));
        add(manifest.package_manifests.get(id).ok_or("Missing scoped package manifest")?)?;
    }
    if matches!(scope, TransferScope::Boot) &&
        groups != manifest.plan.boot_groups.iter().map(String::as_str).collect() {
        return Err("Scoped boot group closure mismatch".into());
    }
    let by_key: BTreeMap<_, _> = manifest.groups.iter().map(|g| (g.group_key.as_str(), g)).collect();
    for key in &groups {
        let group = by_key.get(key).ok_or("Missing scoped group")?;
        for hash in group.files.values() { add(hash)?; }
    }
    Ok(TransferInventory { packages: selected.into_iter().map(str::to_owned).collect(),
        groups: groups.into_iter().map(str::to_owned).collect(), objects })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheState { Verified, Missing, Invalid }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderTransferPlan {
    pub version: u32,
    pub status: String,
    pub manifest_sha256: String,
    pub target: String,
    pub toolchain_sha256: String,
    pub scope: TransferScope,
    pub packages: Vec<String>,
    pub groups: Vec<String>,
    pub download_objects: BTreeMap<String, u64>,
    pub reused_objects: BTreeMap<String, u64>,
    /// Invalid cache entries are included in download_objects; do not delete them.
    pub invalid_cache_objects: Vec<String>,
    pub download_bytes: u64,
    pub reused_bytes: u64,
    /// Conservatively charge the root manifest once, even with warm object cache.
    pub global_manifest_bytes: u64,
    pub runtime_qualified: bool,
}

pub fn plan_transfer(manifest: &ShaderDeliveryManifest, manifest_sha: &str, scope: &TransferScope,
    inventory: TransferInventory, global_manifest_bytes: u64,
    mut probe: impl FnMut(&str, u64) -> Result<CacheState, String>)
    -> Result<ShaderTransferPlan, String> {
    if !valid_fingerprint(manifest_sha) { return Err("Invalid pinned delivery digest".into()); }
    let mut result = ShaderTransferPlan {
        version: 1, status: "shader-transfer-planned".into(), manifest_sha256: manifest_sha.into(),
        target: manifest.target.clone(), toolchain_sha256: manifest.toolchain_sha256.clone(),
        scope: scope.clone(), packages: inventory.packages, groups: inventory.groups,
        download_objects: BTreeMap::new(), reused_objects: BTreeMap::new(), invalid_cache_objects: vec![],
        download_bytes: 0, reused_bytes: 0, global_manifest_bytes, runtime_qualified: false,
    };
    for (id, len) in inventory.objects {
        match probe(&id, len)? {
            CacheState::Verified => {
                result.reused_objects.insert(id, len);
                result.reused_bytes = result.reused_bytes.checked_add(len).ok_or("Reuse byte overflow")?;
            }
            state => {
                if state == CacheState::Invalid { result.invalid_cache_objects.push(id.clone()); }
                result.download_objects.insert(id, len);
                result.download_bytes = result.download_bytes.checked_add(len).ok_or("Download byte overflow")?;
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::shader_delivery::{DeliveryPlan, DeliveryGroup, PackageDelivery};
    fn fixture() -> ShaderDeliveryManifest {
        let group = |key: &str, object: &str| DeliveryGroup {
            group_key: key.repeat(64), files: BTreeMap::from([
                ("compiled/shared.spv".into(), "a".repeat(64)), ("preparation.json".into(), object.repeat(64))]),
        };
        let package = |id: &str, phase: &str, deps: Vec<String>, direct: Vec<String>, required: Vec<String>| PackageDelivery {
            id:id.into(), phase:phase.into(), dependencies:deps, direct_groups:direct, required_groups:required,
        };
        ShaderDeliveryManifest { version:2, status:"shader-delivery-published".into(), target:"linux-vulkan".into(),
            toolchain_sha256:"0".repeat(64), source_index_sha256:"1".repeat(64), discovery_sha256:"2".repeat(64),
            build_qualified:false, runtime_qualified:false,
            plan:DeliveryPlan { packages:vec![
                package("core","boot",vec![],vec!["3".repeat(64)],vec!["3".repeat(64)]),
                package("dlc","on-demand",vec!["core".into()],vec!["4".repeat(64)],vec!["3".repeat(64),"4".repeat(64)]),
                package("extra","on-demand",vec![],vec!["5".repeat(64)],vec!["5".repeat(64)])],
                boot_groups:vec!["3".repeat(64)] },
            groups:vec![group("3","b"),group("4","c"),group("5","d")],
            package_manifests:BTreeMap::from([("core".into(),"6".repeat(64)),("dlc".into(),"7".repeat(64)),("extra".into(),"8".repeat(64))]),
            objects:["a","b","c","d","6","7","8","1","2"].into_iter().map(|id|(id.repeat(64),10)).collect(), unique_bytes:90 }
    }
    #[test]
    fn scoped_transfer_excludes_unrelated_packages_and_deduplicates_dependencies() {
        let m=fixture();
        let boot=required_inventory(&m,&TransferScope::Boot).unwrap();
        assert_eq!(boot.packages,vec!["core"]);
        assert_eq!(boot.objects.len(),3);
        let scope=TransferScope::Package{id:"dlc".into()};
        let dlc=required_inventory(&m,&scope).unwrap();
        assert_eq!(dlc.packages,vec!["core","dlc"]);
        assert_eq!(dlc.objects.len(),5);
        assert!(!dlc.objects.contains_key(&"d".repeat(64)));
        assert!(!dlc.objects.contains_key(&m.source_index_sha256));
        let report=plan_transfer(&m,&"f".repeat(64),&scope,dlc,100,|id,_|
            Ok(if id=="a".repeat(64){CacheState::Verified}else if id=="b".repeat(64){CacheState::Invalid}else{CacheState::Missing})).unwrap();
        assert_eq!((report.download_bytes,report.reused_bytes,report.global_manifest_bytes),(40,10,100));
        assert_eq!(report.invalid_cache_objects,vec!["b".repeat(64)]);
        assert!(report.download_objects.contains_key(&"b".repeat(64)));
    }
    #[test]
    fn scope_rejects_unknown_package_and_legacy_manifest() {
        let mut m=fixture();
        assert!(required_inventory(&m,&TransferScope::Package{id:"missing".into()}).is_err());
        m.version=1;
        assert!(required_inventory(&m,&TransferScope::Boot).is_err());
    }
}

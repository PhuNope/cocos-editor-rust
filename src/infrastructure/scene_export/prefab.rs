//! Resolve editor prefab variants and export materialized snapshots without changing sources.
use std::collections::{BTreeMap, BTreeSet};
use crate::domain::{NodeId, Scene};
use crate::domain::asset::uuid_for_url;
use crate::domain::prefab::{PrefabAsset, PrefabFile, PrefabLink, VariantOverrides, apply_overrides, nth_component};
use super::{AssetKind, Diagnostic, LinkPolicy, SceneExport, error, export_graph, graph::Graph, registry::ExportResolver};

/// All entries come from the runtime build walk; editor-only files are not available.
#[derive(Default)]
pub struct PrefabCatalog {
    files: BTreeMap<String, PrefabFile>,
    urls_by_uuid: BTreeMap<String, String>,
    strict_identity:bool,
}

#[derive(Clone, Debug)]
pub struct ResolvedPrefab {
    pub asset: PrefabAsset,
    pub variant_depth: usize,
}

impl PrefabCatalog {
    pub fn require_stable_identities(&mut self,strict:bool){self.strict_identity=strict;}
    pub fn insert(&mut self, url: String, file: PrefabFile) -> Result<(), Diagnostic> {
        let uuid = uuid_for_url(&url);
        self.insert_with_uuid(url,uuid,file)
    }
    pub fn insert_with_uuid(&mut self,url:String,uuid:String,file:PrefabFile)->Result<(),Diagnostic>{
        if self.files.contains_key(&url) || self.urls_by_uuid.contains_key(&uuid) {
            return Err(error(url, "duplicate prefab URL or UUID"));
        }
        self.urls_by_uuid.insert(uuid, url.clone());
        self.files.insert(url, file);
        Ok(())
    }

    fn url(&self, uuid: &str, fallback: &str) -> Result<String, Diagnostic> {
        if let Some(url) = self.urls_by_uuid.get(uuid) { return Ok(url.clone()); }
        // Legacy pre-migration projects retain their documented fallback only.
        if !self.strict_identity&&self.files.contains_key(fallback){return Ok(fallback.to_owned());}
        Err(error(fallback, format!("missing or excluded prefab dependency {uuid}")))
    }

    pub fn validate_link(&self, link: &PrefabLink) -> Result<(), Diagnostic> {
        self.url(&link.asset, &link.url).map(|_| ())
    }

    /// Validate all variant and nested dependency chains, caching results across assets.
    pub fn resolve_all(&self) -> Result<BTreeMap<String, ResolvedPrefab>, Diagnostic> {
        let mut cache = BTreeMap::new();
        for url in self.files.keys() {
            self.resolve(url, &mut BTreeSet::new(), &mut cache)?;
        }
        Ok(cache)
    }

    fn resolve(&self, url: &str, visiting: &mut BTreeSet<String>, cache: &mut BTreeMap<String, ResolvedPrefab>) -> Result<ResolvedPrefab, Diagnostic> {
        if visiting.len() >= 64 || !visiting.insert(url.to_owned()) {
            return Err(error(url, "prefab dependency cycle or depth limit"));
        }
        if let Some(cached) = cache.get(url) {
            visiting.remove(url);
            return Ok(cached.clone());
        }
        let file = self.files.get(url).ok_or_else(|| error(url,"missing prefab"))?;
        let resolved = match file {
            PrefabFile::Prefab(asset) => ResolvedPrefab { asset: asset.clone(), variant_depth: 0 },
            PrefabFile::Variant(variant) => {
                if !variant.overrides.managed_component_overrides.is_empty(){return Err(error(url,"Managed variant requires S6 native hydration"))}
                let base_url = self.url(&variant.base, &variant.base_url)?;
                let base = self.resolve(&base_url, visiting, cache)?;
                validate_overrides(&base.asset, &variant.overrides, url)?;
                let mut asset = apply_overrides(&base.asset, &variant.overrides);
                // Domain apply clears links on newly added nodes. With collision-free
                // IDs, restore the authored nested links in this export-only copy.
                for added in &variant.overrides.added {
                    for source in &added.nodes {
                        if let Some(node) = asset.nodes.iter_mut().find(|n| n.id == source.id) {
                            node.prefab = source.prefab.clone();
                        }
                    }
                }
                ResolvedPrefab { asset, variant_depth: base.variant_depth + 1 }
            }
        };
        validated_scene(&resolved.asset, url)?;
        // Nested instances are already complete trees in the editor file. Verify
        // dependencies exist and are acyclic, but never instantiate them again.
        for link in resolved.asset.nodes.iter().filter_map(|node| node.prefab.as_ref()) {
            let dependency = self.url(&link.asset, &link.url)?;
            self.resolve(&dependency, visiting, cache)?;
        }
        visiting.remove(url);
        cache.insert(url.to_owned(), resolved.clone());
        Ok(resolved)
    }
}

fn validated_scene(asset: &PrefabAsset, name: &str) -> Result<Scene, Diagnostic> {
    if asset.kind != "prefab" { return Err(error(name, "invalid plain prefab type")); }
    if asset.nodes.iter().any(|n| n.id.0 == u64::MAX || n.components.iter().any(|c| c.id.0 == u64::MAX)) {
        return Err(error(name,"ID allocator overflow"));
    }
    let scene = Scene::from_prefab(name, asset.root, asset.nodes.clone()).map_err(|e| error(name,e))?;
    Graph::allocate(&scene).map_err(|e| error(format!("{name}:{}",e.path), e.message))?;
    Ok(scene)
}

/// Existing domain override application is permissive for stale targets and
/// renumbers added node collisions without rewriting Value::Node. Reject those
/// cases before application so strict export cannot silently change references.
fn validate_overrides(base: &PrefabAsset, overrides: &VariantOverrides, path: &str) -> Result<(), Diagnostic> {
    let nodes: BTreeMap<_,_> = base.nodes.iter().map(|n| (n.id.0,n)).collect();
    let mut removed = BTreeSet::new();
    let mut stack = overrides.removed.clone();
    while let Some(id) = stack.pop() {
        if id == base.root.0 { return Err(error(path,"variant removes its root")); }
        let node = nodes.get(&id).ok_or_else(|| error(path,format!("missing removed node {id}")))?;
        if removed.insert(id) { stack.extend(node.children.iter().map(|c| c.0)); }
    }
    for (id, edit) in &overrides.nodes {
        let node = nodes.get(id).ok_or_else(|| error(path,format!("stale override node {id}")))?;
        if removed.contains(id) { return Err(error(path,format!("override targets removed node {id}"))); }
        let mut keys = Vec::new();
        for key in edit.removed_components.iter().chain(edit.components.iter().map(|c| &c.key)) {
            if nth_component(node, &key.type_id, key.nth).is_none() || keys.contains(&key) {
                return Err(error(path,format!("stale or conflicting component override on node {id}")));
            }
            keys.push(key);
        }
    }
    let mut used: BTreeSet<_> = nodes.keys().copied().collect();
    for added in &overrides.added {
        if !nodes.contains_key(&added.parent) || removed.contains(&added.parent) {
            return Err(error(path,"added subtree parent missing or removed"));
        }
        let root = added.nodes.first().ok_or_else(|| error(path,"empty added subtree"))?;
        if root.parent.is_some() && root.parent != Some(NodeId(added.parent)) {
            return Err(error(path,"added subtree root parent mismatch"));
        }
        let mut subtree = PrefabAsset { kind:"prefab".into(),root:root.id,nodes:added.nodes.clone() };
        subtree.nodes[0].parent = None;
        validated_scene(&subtree,path)?;
        for node in &added.nodes {
            if !used.insert(node.id.0) { return Err(error(path,format!("ambiguous added node ID {}; fix variant before export",node.id.0))); }
        }
    }
    Ok(())
}

/// Native plain prefab with local file IDs and component prefab metadata.
/// Flatten policy is required for variant inheritance and nested snapshot links.
pub fn export_prefab(resolved: &ResolvedPrefab, name: &str, namespace: &str, resolver: &dyn ExportResolver, links: LinkPolicy) -> Result<SceneExport, Diagnostic> {
    if resolved.variant_depth != 0 && links == LinkPolicy::Reject {
        return Err(error(namespace,"variant requires explicit flattening"));
    }
    let scene = validated_scene(&resolved.asset, name)?;
    let mut output = export_graph(&scene, namespace, resolver, AssetKind::Prefab, links)?;
    if resolved.variant_depth != 0 {
        output.warnings.push(error(namespace,format!("flattened {} variant level(s); native inheritance not retained",resolved.variant_depth)));
    }
    Ok(output)
}

//! Prefabs: a node subtree saved as an asset (`.prefab`), instantiated into scenes. Instance
//! nodes remember which prefab node they come from (`PrefabLink`), so an instance can be
//! applied back to the asset, reverted from it, or unlinked — like Unity and the original.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::scene::{Node, NodeId, Scene, Subtree};

/// On an instance node: the prefab asset and the node inside it this one comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefabLink {
    /// Asset uuid of the `.prefab`.
    pub asset: String,
    /// `db://` url when linked (for display; the uuid is the identity).
    pub url: String,
    /// Id of the matching node inside the prefab file.
    pub file_id: u64,
    /// The instance's root node.
    pub root: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrefabAsset {
    #[serde(rename = "__type__")]
    pub kind: String,
    pub root: NodeId,
    pub nodes: Vec<Node>,
}

impl PrefabAsset {
    /// Prefab from an instance (or plain) subtree. Nodes keep the ids they have in the file
    /// (`file_id` for linked nodes) so instances stay matched after an Apply.
    pub fn from_subtree(tree: &Subtree) -> PrefabAsset {
        let mut next = tree.nodes.iter().filter_map(|n| n.prefab.as_ref().map(|l| l.file_id)).max().unwrap_or(0).max(tree.nodes.iter().map(|n| n.id.0).max().unwrap_or(0)) + 1;
        let mut ids: BTreeMap<NodeId, NodeId> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        for n in &tree.nodes {
            let id = match &n.prefab {
                Some(l) if used.insert(l.file_id) => NodeId(l.file_id),
                _ => {
                    while used.contains(&next) {
                        next += 1;
                    }
                    used.insert(next);
                    NodeId(next)
                }
            };
            ids.insert(n.id, id);
        }
        let nodes = tree
            .nodes
            .iter()
            .map(|n| {
                let mut c = n.clone();
                c.id = ids[&n.id];
                c.parent = if n.id == tree.root { None } else { n.parent.map(|p| *ids.get(&p).unwrap_or(&p)) };
                c.children = n.children.iter().map(|ch| ids[ch]).collect();
                c.prefab = None;
                c
            })
            .collect();
        PrefabAsset { kind: "prefab".into(), root: ids[&tree.root], nodes }
    }

    /// A new instance under `parent` at `index`, with fresh ids and links to this prefab.
    pub fn instantiate(&self, scene: &mut Scene, parent: NodeId, index: usize, asset: &str, url: &str) -> Subtree {
        let as_tree = Subtree { root: self.root, parent: Some(parent), index, nodes: self.nodes.clone() };
        let mut copy = scene.clone_with_new_ids(&as_tree);
        // clone_with_new_ids keeps the order of nodes, so file ids line up with copies by position.
        for (n, original) in copy.nodes.iter_mut().zip(self.nodes.iter()) {
            n.prefab = Some(PrefabLink { asset: asset.to_owned(), url: url.to_owned(), file_id: original.id.0, root: original.id == self.root });
        }
        copy.parent = Some(parent);
        copy.index = index;
        copy
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<PrefabAsset, String> {
        serde_json::from_str(text).map_err(|e| format!("not a prefab file ({e})"))
    }
}

// ---- Prefab Variants ----------------------------------------------------------------------------

/// A Prefab Variant (Unity): a prefab that inherits another prefab (its base, which may be a
/// variant too) and stores only what it changes. Base edits flow into the variant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrefabVariant {
    #[serde(rename = "__type__")]
    pub kind: String,
    /// Asset uuid of the base prefab.
    pub base: String,
    /// The base's url when saved (for people reading the file; the uuid is the identity).
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub overrides: VariantOverrides,
}

pub const VARIANT_KIND: &str = "prefab-variant";

/// What a variant changes in its base, by base node id (`file_id`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VariantOverrides {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nodes: BTreeMap<u64, NodeOverride>,
    /// Nodes the variant adds, each subtree under a base node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<AddedSubtree>,
    /// Base nodes the variant removes (with their children).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<u64>,
}

impl VariantOverrides {
    pub fn count(&self) -> usize {
        self.nodes.len() + self.added.len() + self.removed.len()
    }
}

/// Changed fields of one base node; `None` keeps the base's value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NodeOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<super::Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<super::Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<super::Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Property changes of base components.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<ComponentOverride>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_components: Vec<super::scene::Component>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed_components: Vec<ComponentKey>,
}

impl NodeOverride {
    fn is_empty(&self) -> bool {
        *self == NodeOverride::default()
    }
}

/// A base component: its type and which one of that type on the node (0 = first).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentKey {
    #[serde(rename = "type")]
    pub type_id: String,
    #[serde(default)]
    pub nth: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentOverride {
    #[serde(flatten)]
    pub key: ComponentKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, super::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AddedSubtree {
    /// Base node it goes under.
    pub parent: u64,
    /// Place among the parent's children.
    #[serde(default)]
    pub index: usize,
    /// The subtree, its root first.
    pub nodes: Vec<Node>,
}

/// What a prefab file holds: a plain prefab or a variant of another one.
#[derive(Clone, Debug, PartialEq)]
pub enum PrefabFile {
    Prefab(PrefabAsset),
    Variant(PrefabVariant),
}

impl PrefabFile {
    pub fn from_json(text: &str) -> Result<PrefabFile, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not a prefab file ({e})"))?;
        if v.get("__type__").and_then(|t| t.as_str()) == Some(VARIANT_KIND) {
            serde_json::from_value(v).map(PrefabFile::Variant).map_err(|e| format!("not a prefab variant ({e})"))
        } else {
            serde_json::from_value(v).map(PrefabFile::Prefab).map_err(|e| format!("not a prefab file ({e})"))
        }
    }
}

impl PrefabVariant {
    pub fn new(base: &str, base_url: &str, overrides: VariantOverrides) -> Self {
        Self { kind: VARIANT_KIND.into(), base: base.into(), base_url: base_url.into(), overrides }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// Components keyed by (type, nth of that type), in order.
fn keyed(components: &[super::scene::Component]) -> Vec<(ComponentKey, &super::scene::Component)> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    components
        .iter()
        .map(|c| {
            let n = seen.entry(c.type_id.as_str()).or_default();
            let k = ComponentKey { type_id: c.type_id.clone(), nth: *n };
            *n += 1;
            (k, c)
        })
        .collect()
}

/// What turns `base` into `target` (both in base ids: nodes that came from the base keep its ids).
pub fn diff_prefabs(base: &PrefabAsset, target: &PrefabAsset) -> VariantOverrides {
    let base_by: BTreeMap<u64, &Node> = base.nodes.iter().map(|n| (n.id.0, n)).collect();
    let target_by: BTreeMap<u64, &Node> = target.nodes.iter().map(|n| (n.id.0, n)).collect();
    let mut out = VariantOverrides::default();
    for b in &base.nodes {
        let Some(t) = target_by.get(&b.id.0) else {
            // Only the topmost removed node: its children go with it.
            if b.parent.is_none_or(|p| target_by.contains_key(&p.0)) {
                out.removed.push(b.id.0);
            }
            continue;
        };
        let mut o = NodeOverride {
            name: (t.name != b.name).then(|| t.name.clone()),
            active: (t.active != b.active).then_some(t.active),
            position: (t.position != b.position).then_some(t.position),
            rotation: (t.rotation != b.rotation).then_some(t.rotation),
            scale: (t.scale != b.scale).then_some(t.scale),
            layer: (t.layer != b.layer).then_some(t.layer),
            tag: (t.tag != b.tag).then(|| t.tag.clone()),
            ..Default::default()
        };
        let bk = keyed(&b.components);
        let tk = keyed(&t.components);
        for (k, bc) in &bk {
            match tk.iter().find(|(tk, _)| tk == k) {
                Some((_, tc)) => {
                    let props: BTreeMap<String, super::Value> = tc.props.iter().filter(|(name, v)| bc.props.get(*name) != Some(*v)).map(|(n, v)| (n.clone(), v.clone())).collect();
                    if !props.is_empty() || tc.enabled != bc.enabled {
                        o.components.push(ComponentOverride { key: k.clone(), enabled: (tc.enabled != bc.enabled).then_some(tc.enabled), props });
                    }
                }
                None => o.removed_components.push(k.clone()),
            }
        }
        for (k, tc) in &tk {
            if !bk.iter().any(|(bk, _)| bk == k) {
                o.added_components.push((*tc).clone());
            }
        }
        if !o.is_empty() {
            out.nodes.insert(b.id.0, o);
        }
    }
    // Added subtrees: target nodes not in the base whose parent is a base node.
    for t in &target.nodes {
        if base_by.contains_key(&t.id.0) {
            continue;
        }
        let Some(parent) = t.parent.filter(|p| base_by.contains_key(&p.0)) else { continue };
        let index = target_by.get(&parent.0).and_then(|p| p.children.iter().position(|c| *c == t.id)).unwrap_or(0);
        let mut nodes = Vec::new();
        let mut stack = vec![t.id];
        while let Some(id) = stack.pop() {
            if let Some(n) = target_by.get(&id.0) {
                nodes.push((*n).clone());
                stack.extend(n.children.iter().rev().copied());
            }
        }
        out.added.push(AddedSubtree { parent: parent.0, index, nodes });
    }
    out
}

/// The base with a variant's changes: the prefab a variant instantiates as.
pub fn apply_overrides(base: &PrefabAsset, o: &VariantOverrides) -> PrefabAsset {
    let mut nodes: Vec<Node> = base.nodes.clone();
    // Removed nodes and everything under them.
    let mut gone: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
    let mut stack: Vec<u64> = o.removed.iter().copied().filter(|id| *id != base.root.0).collect();
    while let Some(id) = stack.pop() {
        if gone.insert(id)
            && let Some(n) = nodes.iter().find(|n| n.id.0 == id)
        {
            stack.extend(n.children.iter().map(|c| c.0));
        }
    }
    nodes.retain(|n| !gone.contains(&n.id.0));
    for n in &mut nodes {
        n.children.retain(|c| !gone.contains(&c.0));
    }
    for n in &mut nodes {
        let Some(ov) = o.nodes.get(&n.id.0) else { continue };
        if let Some(v) = &ov.name {
            n.name = v.clone();
        }
        if let Some(v) = ov.active {
            n.active = v;
        }
        if let Some(v) = ov.position {
            n.position = v;
        }
        if let Some(v) = ov.rotation {
            n.rotation = v;
        }
        if let Some(v) = ov.scale {
            n.scale = v;
        }
        if let Some(v) = ov.layer {
            n.layer = v;
        }
        if let Some(v) = &ov.tag {
            n.tag = v.clone();
        }
        let keys: Vec<ComponentKey> = keyed(&n.components).into_iter().map(|(k, _)| k).collect();
        let mut kept = Vec::new();
        for (k, mut c) in keys.into_iter().zip(std::mem::take(&mut n.components)) {
            if ov.removed_components.contains(&k) {
                continue;
            }
            if let Some(co) = ov.components.iter().find(|co| co.key == k) {
                if let Some(e) = co.enabled {
                    c.enabled = e;
                }
                for (name, v) in &co.props {
                    c.props.insert(name.clone(), v.clone());
                }
            }
            kept.push(c);
        }
        kept.extend(ov.added_components.iter().cloned());
        n.components = kept;
    }
    // Added subtrees; ids that a later base edit took are renumbered.
    let mut used: std::collections::BTreeSet<u64> = nodes.iter().map(|n| n.id.0).collect();
    let mut next = used.iter().max().copied().unwrap_or(0) + 1;
    for add in &o.added {
        if !nodes.iter().any(|n| n.id.0 == add.parent) {
            continue;
        }
        let mut remap: BTreeMap<u64, u64> = BTreeMap::new();
        for n in &add.nodes {
            let id = if used.contains(&n.id.0) {
                while used.contains(&next) {
                    next += 1;
                }
                next
            } else {
                n.id.0
            };
            used.insert(id);
            remap.insert(n.id.0, id);
        }
        let Some(first) = add.nodes.first() else { continue };
        let root_id = NodeId(remap[&first.id.0]);
        for n in &add.nodes {
            let mut c = n.clone();
            c.id = NodeId(remap[&n.id.0]);
            c.parent = if n.id == first.id { Some(NodeId(add.parent)) } else { n.parent.map(|p| NodeId(*remap.get(&p.0).unwrap_or(&p.0))) };
            c.children = n.children.iter().map(|ch| NodeId(*remap.get(&ch.0).unwrap_or(&ch.0))).collect();
            c.prefab = None;
            nodes.push(c);
        }
        if let Some(p) = nodes.iter_mut().find(|n| n.id.0 == add.parent) {
            let at = add.index.min(p.children.len());
            p.children.insert(at, root_id);
        }
    }
    PrefabAsset { kind: "prefab".into(), root: base.root, nodes }
}

/// How many nodes of an instance differ from the prefab (ignoring the root's transform and
/// name, which every instance sets). Added and removed nodes count too.
pub fn count_overrides(instance: &Subtree, prefab: &PrefabAsset) -> usize {
    let by_file: BTreeMap<u64, &Node> = prefab.nodes.iter().map(|n| (n.id.0, n)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut count = 0;
    for n in &instance.nodes {
        let Some(link) = &n.prefab else {
            count += 1;
            continue;
        };
        let Some(p) = by_file.get(&link.file_id) else {
            count += 1;
            continue;
        };
        seen.insert(link.file_id);
        let same_comps = n.components.len() == p.components.len()
            && n.components.iter().zip(&p.components).all(|(a, b)| a.type_id == b.type_id && a.enabled == b.enabled && a.props == b.props);
        let same_node = n.active == p.active && n.layer == p.layer && n.tag == p.tag;
        let same_transform = link.root || (n.position == p.position && n.rotation == p.rotation && n.scale == p.scale && n.name == p.name);
        if !(same_comps && same_node && same_transform) {
            count += 1;
        }
    }
    count + prefab.nodes.iter().filter(|n| !seen.contains(&n.id.0)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefab_roundtrip_and_overrides() {
        let mut s = Scene::new("s");
        let a = s.create_node(s.root, "Enemy", None).unwrap();
        let _b = s.create_node(a, "Eye", None).unwrap();
        let prefab = PrefabAsset::from_subtree(&s.snapshot(a).unwrap());
        assert_eq!(prefab.nodes.len(), 2);
        assert!(prefab.nodes.iter().all(|n| n.prefab.is_none()));
        let scene_root = s.root;
        let inst = prefab.instantiate(&mut s, scene_root, 0, "uuid-1", "db://assets/e.prefab");
        assert!(inst.nodes.iter().all(|n| n.prefab.as_ref().is_some_and(|l| l.asset == "uuid-1")));
        assert_eq!(count_overrides(&inst, &prefab), 0);
        let root = inst.root;
        s.insert_subtree(inst).unwrap();
        // Change the child: one override; apply keeps the file ids.
        let eye = s.node(root).unwrap().children[0];
        s.node_mut(eye).unwrap().active = false;
        let snap = s.snapshot(root).unwrap();
        assert_eq!(count_overrides(&snap, &prefab), 1);
        let applied = PrefabAsset::from_subtree(&snap);
        let mut ids: Vec<u64> = applied.nodes.iter().map(|n| n.id.0).collect();
        let mut orig: Vec<u64> = prefab.nodes.iter().map(|n| n.id.0).collect();
        ids.sort();
        orig.sort();
        assert_eq!(ids, orig);
        assert_eq!(count_overrides(&snap, &applied), 0);
    }

    #[test]
    fn variant_diff_and_apply_roundtrip() {
        use crate::domain::{Component, ComponentId, Value};
        let mut s = Scene::new("s");
        let a = s.create_node(s.root, "Enemy", None).unwrap();
        let eye = s.create_node(a, "Eye", None).unwrap();
        let _tail = s.create_node(a, "Tail", None).unwrap();
        s.node_mut(a).unwrap().components.push(Component { id: ComponentId(900), type_id: "Hp".into(), enabled: true, props: [("max".to_owned(), Value::Int(10))].into() });
        let base = PrefabAsset::from_subtree(&s.snapshot(a).unwrap());

        // The variant: more hp, no tail, a hat on the eye, the eye hidden.
        let mut v = base.clone();
        let root = v.root;
        v.nodes.iter_mut().find(|n| n.id == root).unwrap().components[0].props.insert("max".into(), Value::Int(30));
        let tail = v.nodes.iter().find(|n| n.name == "Tail").unwrap().id;
        v.nodes.retain(|n| n.id != tail);
        v.nodes.iter_mut().for_each(|n| n.children.retain(|c| *c != tail));
        let eye_id = v.nodes.iter().find(|n| n.name == "Eye").unwrap().id;
        let mut hat = v.nodes.iter().find(|n| n.id == eye_id).unwrap().clone();
        hat.id = NodeId(777);
        hat.name = "Hat".into();
        hat.parent = Some(eye_id);
        hat.children.clear();
        v.nodes.push(hat);
        let e = v.nodes.iter_mut().find(|n| n.id == eye_id).unwrap();
        e.children.push(NodeId(777));
        e.active = false;

        let o = diff_prefabs(&base, &v);
        assert_eq!(o.removed, vec![tail.0]);
        assert_eq!(o.added.len(), 1);
        assert_eq!(o.nodes.len(), 2, "root hp + eye active");
        let rebuilt = apply_overrides(&base, &o);
        assert!(diff_prefabs(&rebuilt, &v).count() == 0, "apply(diff) gives the variant back");

        // A base edit (rename the eye) flows into the variant; the variant's own edits stay.
        let mut base2 = base.clone();
        base2.nodes.iter_mut().find(|n| n.id == eye_id).unwrap().name = "BigEye".into();
        let v2 = apply_overrides(&base2, &o);
        let e2 = v2.nodes.iter().find(|n| n.id == eye_id).unwrap();
        assert_eq!(e2.name, "BigEye");
        assert!(!e2.active);
        assert!(v2.nodes.iter().any(|n| n.name == "Hat"));
        let _ = eye;
    }
}

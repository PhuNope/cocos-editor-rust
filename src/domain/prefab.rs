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
    /// Instance component ID -> stable prefab component file ID.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub file_components:BTreeMap<super::scene::ComponentId,super::scene::ComponentId>,
    /// Outer prefab file identities for nodes belonging to nested instances.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub outer_scopes:BTreeMap<String,PrefabScope>,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct PrefabScope{
    pub file_id:u64,
    pub file_components:BTreeMap<super::scene::ComponentId,super::scene::ComponentId>,
}
impl PrefabLink{
    pub fn scope(&self,asset:&str)->Option<PrefabScope>{
        if self.asset==asset{Some(PrefabScope{file_id:self.file_id,file_components:self.file_components.clone()})}
        else{self.outer_scopes.get(asset).cloned()}
    }
    pub fn remap_components(&mut self,ids:&super::semantic::managed_prefab::ComponentMap){
        let rewrite=|map:&mut super::semantic::managed_prefab::ComponentMap|{*map=map.iter().filter_map(|(id,file)|ids.get(id).map(|new|(*new,*file))).collect();};
        rewrite(&mut self.file_components);for scope in self.outer_scopes.values_mut(){rewrite(&mut scope.file_components);}
    }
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
        let mut next = tree
            .nodes
            .iter()
            .filter_map(|n| n.prefab.as_ref().map(|l| l.file_id))
            .max()
            .unwrap_or(0)
            .max(tree.nodes.iter().map(|n| n.id.0).max().unwrap_or(0))
            + 1;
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
        let mut component_used:std::collections::BTreeSet<u64>=ids.values().map(|id|id.0).collect();
        let mut component_next=component_used.iter().copied().chain(tree.nodes.iter().flat_map(|n|n.components.iter().map(|c|c.id.0))).max().unwrap_or(0).saturating_add(1);
        let outer = tree
            .nodes
            .iter()
            .find(|n| n.id == tree.root)
            .and_then(|n| n.prefab.as_ref().map(|l| l.asset.clone()));
        let nodes = tree
            .nodes
            .iter()
            .map(|n| {
                let mut c = n.clone();
                c.id = ids[&n.id];
                c.parent = if n.id == tree.root {
                    None
                } else {
                    n.parent.map(|p| *ids.get(&p).unwrap_or(&p))
                };
                c.children = n.children.iter().map(|ch| ids[ch]).collect();
                for component in &mut c.components{
                    if !component_used.insert(component.id.0){
                        while component_used.contains(&component_next)&&component_next<u64::MAX{component_next+=1;}
                        component.id=super::scene::ComponentId(component_next);
                        component_used.insert(component_next);component_next=component_next.saturating_add(1);
                    }
                    for value in component.props.values_mut(){value.map_node_references(&mut |id|ids.get(&id).copied());}
                }
                // A nested instance keeps its own prefab link. Links to the prefab being saved do not.
                c.prefab = n
                    .prefab
                    .clone()
                    .filter(|l| outer.as_ref() != Some(&l.asset));
                c
            })
            .collect();
        PrefabAsset {
            kind: "prefab".into(),
            root: ids[&tree.root],
            nodes,
        }
    }

    /// A new instance under `parent` at `index`, with fresh ids and links to this prefab.
    pub fn instantiate(
        &self,
        scene: &mut Scene,
        parent: NodeId,
        index: usize,
        asset: &str,
        url: &str,
    ) -> Subtree {
        let as_tree = Subtree {
            root: self.root,
            parent: Some(parent),
            index,
            nodes: self.nodes.clone(),
        };
        let mut copy = scene.clone_with_new_ids(&as_tree);
        // clone_with_new_ids keeps the order of nodes, so file ids line up with copies by position.
        for (n, original) in copy.nodes.iter_mut().zip(self.nodes.iter()) {
            if let Some(mut inner) = original.prefab.clone() {
                inner.remap_components(&original.components.iter().zip(&n.components).map(|(a,b)|(a.id,b.id)).collect());
                inner.outer_scopes.insert(asset.into(),PrefabScope{file_id:original.id.0,file_components:super::semantic::managed_prefab::link_component_ids(n,original)});
                n.prefab = Some(inner);
            } else {
                n.prefab = Some(PrefabLink {
                    asset: asset.to_owned(),
                    url: url.to_owned(),
                    file_id: original.id.0,
                    root: original.id == self.root,
                    file_components:super::semantic::managed_prefab::link_component_ids(n,original),
                    outer_scopes:Default::default(),
                });
            }
        }
        copy.parent = Some(parent);
        copy.index = index;
        copy
    }

    /// Components are matched by type/order for variant deltas; scene-local
    /// component IDs are not overrides, unlike node hierarchy and property refs.
    pub fn equivalent_variant_graph(&self,other:&Self)->bool{
        if self.root!=other.root{return false;}
        if super::semantic::managed_prefab::has_graph(&self.nodes)||super::semantic::managed_prefab::has_graph(&other.nodes){
            let mut a=self.nodes.clone();let mut b=other.nodes.clone();a.sort_by_key(|n|n.id);b.sort_by_key(|n|n.id);return a==b;
        }
        let normalize=|asset:&Self|{
            let mut nodes=asset.nodes.clone();
            nodes.sort_by_key(|n|n.id.0);
            for n in &mut nodes{for c in &mut n.components{c.id=super::scene::ComponentId(0);}}
            nodes
        };
        normalize(self)==normalize(other)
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
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub managed_component_overrides:BTreeMap<u64,super::semantic::managed_variant::ComponentDelta>,
}

impl VariantOverrides {
    pub fn count(&self) -> usize {
        self.nodes.len() + self.added.len() + self.removed.len() + self.managed_component_overrides.len()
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
        let v: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("not a prefab file ({e})"))?;
        if v.get("__type__").and_then(|t| t.as_str()) == Some(VARIANT_KIND) {
            serde_json::from_value(v)
                .map(PrefabFile::Variant)
                .map_err(|e| format!("not a prefab variant ({e})"))
        } else {
            serde_json::from_value(v)
                .map(PrefabFile::Prefab)
                .map_err(|e| format!("not a prefab file ({e})"))
        }
    }
}

impl PrefabVariant {
    pub fn new(base: &str, base_url: &str, overrides: VariantOverrides) -> Self {
        Self {
            kind: VARIANT_KIND.into(),
            base: base.into(),
            base_url: base_url.into(),
            overrides,
        }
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
            let k = ComponentKey {
                type_id: c.type_id.clone(),
                nth: *n,
            };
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
                    let props: BTreeMap<String, super::Value> = tc
                        .props
                        .iter()
                        .filter(|(name, v)| bc.props.get(*name) != Some(*v))
                        .map(|(n, v)| (n.clone(), v.clone()))
                        .collect();
                    if !props.is_empty() || tc.enabled != bc.enabled {
                        o.components.push(ComponentOverride {
                            key: k.clone(),
                            enabled: (tc.enabled != bc.enabled).then_some(tc.enabled),
                            props,
                        });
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
        let Some(parent) = t.parent.filter(|p| base_by.contains_key(&p.0)) else {
            continue;
        };
        let index = target_by
            .get(&parent.0)
            .and_then(|p| p.children.iter().position(|c| *c == t.id))
            .unwrap_or(0);
        let mut nodes = Vec::new();
        let mut stack = vec![t.id];
        while let Some(id) = stack.pop() {
            if let Some(n) = target_by.get(&id.0) {
                nodes.push((*n).clone());
                stack.extend(n.children.iter().rev().copied());
            }
        }
        out.added.push(AddedSubtree {
            parent: parent.0,
            index,
            nodes,
        });
    }
    out
}

/// The base with a variant's changes: the prefab a variant instantiates as.
pub fn apply_overrides(base: &PrefabAsset, o: &VariantOverrides) -> PrefabAsset {
    let mut nodes: Vec<Node> = base.nodes.clone();
    // Removed nodes and everything under them.
    let mut gone: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
    let mut stack: Vec<u64> = o
        .removed
        .iter()
        .copied()
        .filter(|id| *id != base.root.0)
        .collect();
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
    let live_base:std::collections::BTreeSet<u64>=nodes.iter().map(|n|n.id.0).collect();
    let mut used:std::collections::BTreeSet<u64>=nodes.iter().flat_map(|n|
        std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0))).collect();
    let mut next=used.iter().copied()
        .chain(o.added.iter().flat_map(|a|a.nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0)))))
        .chain(o.nodes.values().flat_map(|n|n.added_components.iter().map(|c|c.id.0)))
        .max().unwrap_or(0).saturating_add(1);
    fn reserve(used:&mut std::collections::BTreeSet<u64>,next:&mut u64,id:u64)->u64{
        if used.insert(id){return id;}
        while used.contains(next)&&*next<u64::MAX{*next+=1;}
        let value=*next;used.insert(value);*next=next.saturating_add(1);value
    }
    let mut remap=BTreeMap::<NodeId,NodeId>::new();
    for add in &o.added{
        if !live_base.contains(&add.parent){continue;}
        for n in &add.nodes{remap.insert(n.id,NodeId(reserve(&mut used,&mut next,n.id.0)));}
    }
    let rewrite=|value:&mut super::Value|value.map_node_references(&mut |id|Some(remap.get(&id).copied().unwrap_or(id)));
    for n in &mut nodes {
        let Some(ov) = o.nodes.get(&n.id.0) else { continue; };
        if let Some(v) = &ov.name { n.name = v.clone(); }
        if let Some(v) = ov.active { n.active = v; }
        if let Some(v) = ov.position { n.position = v; }
        if let Some(v) = ov.rotation { n.rotation = v; }
        if let Some(v) = ov.scale { n.scale = v; }
        if let Some(v) = ov.layer { n.layer = v; }
        if let Some(v) = &ov.tag { n.tag = v.clone(); }
        let keys: Vec<ComponentKey> = keyed(&n.components).into_iter().map(|(k, _)| k).collect();
        let mut kept = Vec::new();
        for (k, mut c) in keys.into_iter().zip(std::mem::take(&mut n.components)) {
            if ov.removed_components.contains(&k) { continue; }
            if let Some(co) = ov.components.iter().find(|co| co.key == k) {
                if let Some(e) = co.enabled { c.enabled = e; }
                for (name, v) in &co.props {
                    let mut value=v.clone();rewrite(&mut value);c.props.insert(name.clone(),value);
                }
            }
            kept.push(c);
        }
        for component in &ov.added_components{
            let mut c=component.clone();
            c.id=super::scene::ComponentId(reserve(&mut used,&mut next,c.id.0));
            for v in c.props.values_mut(){rewrite(v);}
            kept.push(c);
        }
        n.components = kept;
    }
    for add in &o.added {
        if !live_base.contains(&add.parent){continue;}
        let Some(first)=add.nodes.first()else{continue};
        let Some(&root_id)=remap.get(&first.id)else{continue};
        for n in &add.nodes {
            let Some(&id)=remap.get(&n.id)else{continue};
            let mut c=n.clone();c.id=id;
            c.parent=if n.id==first.id{Some(NodeId(add.parent))}
                else{n.parent.map(|p|remap.get(&p).copied().unwrap_or(p))};
            c.children=n.children.iter().map(|ch|remap.get(ch).copied().unwrap_or(*ch)).collect();
            for component in &mut c.components{
                component.id=super::scene::ComponentId(reserve(&mut used,&mut next,component.id.0));
                for v in component.props.values_mut(){rewrite(v);}
            }
            // Keep nested instance links carried by locally added subtree.
            nodes.push(c);
        }
        if let Some(p)=nodes.iter_mut().find(|n|n.id.0==add.parent){
            let at=add.index.min(p.children.len());p.children.insert(at,root_id);
        }
    }
    PrefabAsset {
        kind: "prefab".into(),
        root: base.root,
        nodes,
    }
}

/// One field of a prefab instance that can be applied or reverted on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrefabField {
    Name,
    Active,
    Position,
    Rotation,
    Scale,
    Layer,
    Tag,
    ComponentProp {
        type_id: String,
        nth: usize,
        name: String,
    },
}

/// `true` when `instance` differs from the prefab node. The instance root's transform and name
/// are its place in the parent, not an override.
pub fn field_is_override(instance: &Node, prefab: &Node, field: &PrefabField) -> bool {
    let root = instance.prefab.as_ref().is_some_and(|l| l.root);
    match field {
        PrefabField::Name => !root && instance.name != prefab.name,
        PrefabField::Active => instance.active != prefab.active,
        PrefabField::Position => !root && instance.position != prefab.position,
        PrefabField::Rotation => !root && instance.rotation != prefab.rotation,
        PrefabField::Scale => !root && instance.scale != prefab.scale,
        PrefabField::Layer => instance.layer != prefab.layer,
        PrefabField::Tag => instance.tag != prefab.tag,
        PrefabField::ComponentProp { type_id, nth, name } => {
            prop_of(instance, type_id, *nth, name) != prop_of(prefab, type_id, *nth, name)
        }
    }
}

/// Raw equality, including the instance root's placement (which is not an override).
pub fn field_equals(a: &Node, b: &Node, field: &PrefabField) -> bool {
    match field {
        PrefabField::Name => a.name == b.name,
        PrefabField::Active => a.active == b.active,
        PrefabField::Position => a.position == b.position,
        PrefabField::Rotation => a.rotation == b.rotation,
        PrefabField::Scale => a.scale == b.scale,
        PrefabField::Layer => a.layer == b.layer,
        PrefabField::Tag => a.tag == b.tag,
        PrefabField::ComponentProp { type_id, nth, name } => {
            prop_of(a, type_id, *nth, name) == prop_of(b, type_id, *nth, name)
        }
    }
}

fn prop_of(node: &Node, type_id: &str, nth: usize, name: &str) -> Option<super::Value> {
    nth_component(node, type_id, nth).and_then(|c| c.props.get(name).cloned())
}

/// Copy one field from `source` onto `target`. False when the component is missing on either.
pub fn copy_field(source: &Node, target: &mut Node, field: &PrefabField) -> bool {
    match field {
        PrefabField::Name => target.name = source.name.clone(),
        PrefabField::Active => target.active = source.active,
        PrefabField::Position => target.position = source.position,
        PrefabField::Rotation => target.rotation = source.rotation,
        PrefabField::Scale => target.scale = source.scale,
        PrefabField::Layer => target.layer = source.layer,
        PrefabField::Tag => target.tag = source.tag.clone(),
        PrefabField::ComponentProp { type_id, nth, name } => {
            let Some(value) = prop_of(source, type_id, *nth, name) else {
                return false;
            };
            let Some(comp) = target
                .components
                .iter_mut()
                .filter(|c| c.type_id == *type_id)
                .nth(*nth)
            else {
                return false;
            };
            comp.props.insert(name.clone(), value);
        }
    }
    true
}

/// Write one field of node `file_id` inside a plain prefab. False if that node cannot take it.
pub fn set_prefab_field(
    prefab: &mut PrefabAsset,
    file_id: u64,
    field: &PrefabField,
    source: &Node,
) -> bool {
    let Some(n) = prefab.nodes.iter_mut().find(|n| n.id.0 == file_id) else {
        return false;
    };
    copy_field(source, n, field)
}

/// Record one field on a variant. `same_as_base` drops the override so the variant follows the base.
pub fn write_variant_field(
    o: &mut VariantOverrides,
    file_id: u64,
    field: &PrefabField,
    source: &Node,
    same_as_base: bool,
) {
    let entry = o.nodes.entry(file_id).or_default();
    match field {
        PrefabField::Name => entry.name = (!same_as_base).then(|| source.name.clone()),
        PrefabField::Active => entry.active = (!same_as_base).then_some(source.active),
        PrefabField::Position => entry.position = (!same_as_base).then_some(source.position),
        PrefabField::Rotation => entry.rotation = (!same_as_base).then_some(source.rotation),
        PrefabField::Scale => entry.scale = (!same_as_base).then_some(source.scale),
        PrefabField::Layer => entry.layer = (!same_as_base).then_some(source.layer),
        PrefabField::Tag => entry.tag = (!same_as_base).then(|| source.tag.clone()),
        PrefabField::ComponentProp { type_id, nth, name } => {
            let key = ComponentKey {
                type_id: type_id.clone(),
                nth: *nth,
            };
            if same_as_base {
                if let Some(co) = entry.components.iter_mut().find(|c| c.key == key) {
                    co.props.remove(name);
                }
            } else if let Some(value) = prop_of(source, type_id, *nth, name) {
                if let Some(co) = entry.components.iter_mut().find(|c| c.key == key) {
                    co.props.insert(name.clone(), value);
                } else {
                    entry.components.push(ComponentOverride {
                        key,
                        enabled: None,
                        props: BTreeMap::from([(name.clone(), value)]),
                    });
                }
            }
            entry
                .components
                .retain(|c| c.enabled.is_some() || !c.props.is_empty());
        }
    }
    if entry.is_empty() {
        o.nodes.remove(&file_id);
    }
}

/// One stored difference of a prefab variant, addressed so it can be listed or dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideTarget {
    ManagedComponents{node:u64},
    ManagedOwner{node:u64,component:u64},
    ManagedSource{node:u64,component:u64},
    ManagedPath{node:u64,component:u64,path:String},

    NodeField {
        node: u64,
        field: OverrideField,
    },
    AddedComponent {
        node: u64,
        type_id: String,
        nth: usize,
    },
    RemovedComponent {
        node: u64,
        type_id: String,
        nth: usize,
    },
    AddedSubtree {
        parent: u64,
        index: usize,
    },
    RemovedNode {
        node: u64,
    },
}

/// A field a variant can override. Wider than [`PrefabField`]: component enable is an override too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideField {
    Name,
    Active,
    Position,
    Rotation,
    Scale,
    Layer,
    Tag,
    ComponentEnabled {
        type_id: String,
        nth: usize,
    },
    ComponentProp {
        type_id: String,
        nth: usize,
        name: String,
    },
}

/// One row of a variant's override list: which node, which component, which field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideRow {
    pub target: OverrideTarget,
    pub node: String,
    pub component: String,
    pub field: String,
    pub detail: String,
}

/// Flatten a variant diff into rows. `base` supplies node names; missing nodes show as `#id`.
pub fn list_overrides(base: &PrefabAsset, o: &VariantOverrides) -> Vec<OverrideRow> {
    let mut rows = Vec::new();
    for id in &o.removed {
        rows.push(OverrideRow {
            target: OverrideTarget::RemovedNode { node: *id },
            node: node_label(base, *id),
            component: String::new(),
            field: "removed".into(),
            detail: String::new(),
        });
    }
    for add in &o.added {
        let name = add
            .nodes
            .first()
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "node".into());
        rows.push(OverrideRow {
            target: OverrideTarget::AddedSubtree {
                parent: add.parent,
                index: add.index,
            },
            node: name,
            component: String::new(),
            field: "added".into(),
            detail: format!("under {}", node_label(base, add.parent)),
        });
    }
    for (id, n) in &o.nodes {
        let node = node_label(base, *id);
        let mut push = |field: &str, detail: String, target: OverrideTarget| {
            rows.push(OverrideRow {
                target,
                node: node.clone(),
                component: String::new(),
                field: field.into(),
                detail,
            });
        };
        if let Some(v) = &n.name {
            push(
                "name",
                v.clone(),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Name,
                },
            );
        }
        if let Some(v) = n.active {
            push(
                "active",
                v.to_string(),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Active,
                },
            );
        }
        if let Some(v) = n.position {
            push(
                "position",
                format_vec3(v),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Position,
                },
            );
        }
        if let Some(v) = n.rotation {
            push(
                "rotation",
                format_vec3(v),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Rotation,
                },
            );
        }
        if let Some(v) = n.scale {
            push(
                "scale",
                format_vec3(v),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Scale,
                },
            );
        }
        if let Some(v) = n.layer {
            push(
                "layer",
                v.to_string(),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Layer,
                },
            );
        }
        if let Some(v) = &n.tag {
            push(
                "tag",
                v.clone(),
                OverrideTarget::NodeField {
                    node: *id,
                    field: OverrideField::Tag,
                },
            );
        }
        for co in &n.components {
            let comp = short_type(&co.key.type_id);
            if let Some(enabled) = co.enabled {
                rows.push(OverrideRow {
                    target: OverrideTarget::NodeField {
                        node: *id,
                        field: OverrideField::ComponentEnabled {
                            type_id: co.key.type_id.clone(),
                            nth: co.key.nth,
                        },
                    },
                    node: node.clone(),
                    component: comp.clone(),
                    field: "enabled".into(),
                    detail: enabled.to_string(),
                });
            }
            for (name, value) in &co.props {
                rows.push(OverrideRow {
                    target: OverrideTarget::NodeField {
                        node: *id,
                        field: OverrideField::ComponentProp {
                            type_id: co.key.type_id.clone(),
                            nth: co.key.nth,
                            name: name.clone(),
                        },
                    },
                    node: node.clone(),
                    component: comp.clone(),
                    field: name.clone(),
                    detail: value.to_json().to_string(),
                });
            }
        }
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for c in &n.added_components {
            let nth = *seen.entry(c.type_id.as_str()).or_default();
            *seen.get_mut(c.type_id.as_str()).unwrap() += 1;
            rows.push(OverrideRow {
                target: OverrideTarget::AddedComponent {
                    node: *id,
                    type_id: c.type_id.clone(),
                    nth,
                },
                node: node.clone(),
                component: short_type(&c.type_id),
                field: "added component".into(),
                detail: String::new(),
            });
        }
        for k in &n.removed_components {
            rows.push(OverrideRow {
                target: OverrideTarget::RemovedComponent {
                    node: *id,
                    type_id: k.type_id.clone(),
                    nth: k.nth,
                },
                node: node.clone(),
                component: short_type(&k.type_id),
                field: "removed component".into(),
                detail: String::new(),
            });
        }
    }
    for (id,delta) in &o.managed_component_overrides{
        let node=node_label(base,*id);
        if !delta.added.is_empty()||!delta.removed.is_empty()||delta.order.is_some(){
            rows.push(OverrideRow{target:OverrideTarget::ManagedComponents{node:*id},node:node.clone(),component:"Stable components".into(),field:"Add/remove/order".into(),detail:format!("{} added, {} removed",delta.added.len(),delta.removed.len())});
        }
        for (idc,edit) in &delta.edits{
            if edit.enabled.is_some()||!edit.props.is_empty(){
                rows.push(OverrideRow{target:OverrideTarget::ManagedOwner{node:*id,component:idc.0},node:node.clone(),component:format!("{} #{}",edit.type_id,idc.0),field:"Owner properties".into(),detail:"Stable component identity".into()});
            }
            if let Some(graph)=&edit.graph{
                for c in &graph.changes{
                    if let Ok(path)=serde_json::to_string(&(&c.path,matches!(c.after,Some(super::semantic::managed_delta::Atom::Order(_))))){
                        rows.push(OverrideRow{target:OverrideTarget::ManagedPath{node:*id,component:idc.0,path},node:node.clone(),component:format!("{} #{}",edit.type_id,idc.0),field:c.label(),detail:"Typed managed override".into()});
                    }
                }
                if let Some(source)=&graph.target_source{rows.push(OverrideRow{target:OverrideTarget::ManagedSource{node:*id,component:idc.0},node:node.clone(),component:format!("{} #{}",edit.type_id,idc.0),field:"Script source".into(),detail:source.clone()});}
                if graph.changes.is_empty()&&graph.target_source.is_none(){rows.push(OverrideRow{target:OverrideTarget::ManagedOwner{node:*id,component:idc.0},node:node.clone(),component:format!("{} #{}",edit.type_id,idc.0),field:"ID counter".into(),detail:"Owner identity allocation".into()});}
            }
        }
    }
    rows
}

/// Drop one override. Empty node entries are removed. Returns false when it was not there.
pub fn drop_override(o: &mut VariantOverrides, target: &OverrideTarget) -> bool {
    match target {
        OverrideTarget::ManagedComponents{node}=>{
            let Some(d)=o.managed_component_overrides.get_mut(node)else{return false};
            d.added.clear();d.removed.clear();d.order=None;
            if d.is_empty(){o.managed_component_overrides.remove(node);}true
        },
        OverrideTarget::ManagedOwner{node,component}=>{
            let Some(d)=o.managed_component_overrides.get_mut(node)else{return false};
            let id=super::scene::ComponentId(*component);let Some(edit)=d.edits.get_mut(&id)else{return false};
            edit.enabled=None;edit.props.clear();if edit.graph.as_ref().is_none_or(|g|g.changes.is_empty()&&g.target_source.is_none()){d.edits.remove(&id);}
            if d.is_empty(){o.managed_component_overrides.remove(node);}true
        },
        OverrideTarget::ManagedSource{node,component}=>{
            let Some(d)=o.managed_component_overrides.get_mut(node)else{return false};
            let id=super::scene::ComponentId(*component);let Some(e)=d.edits.get_mut(&id)else{return false};
            let Some(g)=e.graph.as_mut()else{return false};if g.target_source.take().is_none(){return false}
            if g.changes.is_empty(){e.graph=None;}
            if e.graph.is_none()&&e.enabled.is_none()&&e.props.is_empty(){d.edits.remove(&id);}
            if d.is_empty(){o.managed_component_overrides.remove(node);}true
        },
        OverrideTarget::ManagedPath{node,component,path}=>{
            let Some(d)=o.managed_component_overrides.get_mut(node)else{return false};
            let id=super::scene::ComponentId(*component);let Some(e)=d.edits.get_mut(&id)else{return false};
            let Some(g)=e.graph.as_mut()else{return false};
            let before=g.changes.len();
            g.changes.retain(|c|serde_json::to_string(&(&c.path,matches!(c.after,Some(super::semantic::managed_delta::Atom::Order(_))))).as_ref().ok()!=Some(path));
            if g.changes.len()==before{return false}
            if g.changes.is_empty()&&g.target_source.is_none(){e.graph=None;}
            if e.graph.is_none()&&e.enabled.is_none()&&e.props.is_empty(){d.edits.remove(&id);}
            if d.is_empty(){o.managed_component_overrides.remove(node);}true
        },
        OverrideTarget::NodeField { node, field } => {
            let Some(entry) = o.nodes.get_mut(node) else {
                return false;
            };
            match field {
                OverrideField::Name => entry.name = None,
                OverrideField::Active => entry.active = None,
                OverrideField::Position => entry.position = None,
                OverrideField::Rotation => entry.rotation = None,
                OverrideField::Scale => entry.scale = None,
                OverrideField::Layer => entry.layer = None,
                OverrideField::Tag => entry.tag = None,
                OverrideField::ComponentEnabled { type_id, nth } => {
                    if let Some(co) = entry
                        .components
                        .iter_mut()
                        .find(|c| c.key.type_id == *type_id && c.key.nth == *nth)
                    {
                        co.enabled = None;
                    }
                    entry
                        .components
                        .retain(|c| c.enabled.is_some() || !c.props.is_empty());
                }
                OverrideField::ComponentProp { type_id, nth, name } => {
                    if let Some(co) = entry
                        .components
                        .iter_mut()
                        .find(|c| c.key.type_id == *type_id && c.key.nth == *nth)
                    {
                        co.props.remove(name);
                    }
                    entry
                        .components
                        .retain(|c| c.enabled.is_some() || !c.props.is_empty());
                }
            }
            if entry.is_empty() {
                o.nodes.remove(node);
            }
            true
        }
        OverrideTarget::AddedComponent { node, type_id, nth } => {
            let Some(entry) = o.nodes.get_mut(node) else {
                return false;
            };
            let mut seen = 0usize;
            let before = entry.added_components.len();
            entry.added_components.retain(|c| {
                if c.type_id != *type_id {
                    return true;
                }
                let keep = seen != *nth;
                seen += 1;
                keep
            });
            let changed = entry.added_components.len() != before;
            if entry.is_empty() {
                o.nodes.remove(node);
            }
            changed
        }
        OverrideTarget::RemovedComponent { node, type_id, nth } => {
            let Some(entry) = o.nodes.get_mut(node) else {
                return false;
            };
            let before = entry.removed_components.len();
            entry
                .removed_components
                .retain(|k| !(k.type_id == *type_id && k.nth == *nth));
            let changed = entry.removed_components.len() != before;
            if entry.is_empty() {
                o.nodes.remove(node);
            }
            changed
        }
        OverrideTarget::AddedSubtree { parent, index } => {
            let Some(at) = o
                .added
                .iter()
                .position(|a| a.parent == *parent && a.index == *index)
            else {
                return false;
            };
            o.added.remove(at);
            true
        }
        OverrideTarget::RemovedNode { node } => {
            let before = o.removed.len();
            o.removed.retain(|id| id != node);
            o.removed.len() != before
        }
    }
}

fn node_label(base: &PrefabAsset, id: u64) -> String {
    base.nodes
        .iter()
        .find(|n| n.id.0 == id)
        .map(|n| n.name.clone())
        .unwrap_or_else(|| format!("#{id}"))
}

fn short_type(type_id: &str) -> String {
    type_id.trim_start_matches("cc.").to_owned()
}

fn format_vec3(v: super::Vec3) -> String {
    format!("({}, {}, {})", v.x, v.y, v.z)
}

pub fn nth_component<'a>(
    node: &'a Node,
    type_id: &str,
    nth: usize,
) -> Option<&'a super::scene::Component> {
    node.components
        .iter()
        .filter(|c| c.type_id == type_id)
        .nth(nth)
}

/// Replace nested instances of `inner_uuid` inside `host` with `new_inner`, keeping overrides
/// the host already had relative to `old_inner`. Returns None when `host` does not contain it.
/// One pass: it does not walk into the replacement looking for another copy of the same prefab.
pub fn refresh_nested(
    host: &PrefabAsset,
    inner_uuid: &str,
    inner_url: &str,
    old_inner: &PrefabAsset,
    new_inner: &PrefabAsset,
) -> Option<PrefabAsset> {
    let roots: Vec<NodeId> = host
        .nodes
        .iter()
        .filter(|n| {
            n.prefab
                .as_ref()
                .is_some_and(|l| l.root && l.asset == inner_uuid)
        })
        .map(|n| n.id)
        .collect();
    // An instance of this prefab nested inside another instance of it is replaced with the outer one.
    let roots: Vec<NodeId> = roots
        .iter()
        .copied()
        .filter(|r| {
            !roots
                .iter()
                .any(|other| *other != *r && descendant_ids(&host.nodes, *other).contains(r))
        })
        .collect();
    if roots.is_empty() {
        return None;
    }
    let mut nodes = host.nodes.clone();
    for root in roots {
        if !nodes.iter().any(|n| n.id == root) {
            continue;
        }
        let parent = nodes.iter().find(|n| n.id == root).and_then(|n| n.parent);
        let index = parent
            .and_then(|p| nodes.iter().find(|n| n.id == p))
            .and_then(|p| p.children.iter().position(|c| *c == root))
            .unwrap_or(0);
        let remove = descendant_ids(&nodes, root);
        let prior_links: BTreeMap<NodeId, PrefabLink> = nodes
            .iter()
            .filter(|n| remove.contains(&n.id))
            .filter_map(|n| n.prefab.clone().map(|l| (n.id, l)))
            .collect();
        let prior_nodes:Vec<Node>=nodes.iter().filter(|n|remove.contains(&n.id)).cloned().collect();
        // A host-local external ref is not representable in the inner file's
        // identity space. Preserve that host rather than clearing it.
        if prior_nodes.iter().any(|n|n.components.iter().any(|c|c.props.values().any(|v|{
            let mut copy=v.clone();let mut external=false;
            copy.map_node_references(&mut |id|{if !remove.contains(&id){external=true;}Some(id)});external
        }))){return None;}
        let nested=PrefabAsset::from_subtree_checked(&Subtree{root,parent,index,nodes:prior_nodes.clone()},Some(old_inner)).ok()?;
        let old_host:BTreeMap<_,_>=nested.nodes.iter().zip(&prior_nodes).map(|(file,host)|(file.id,host.id)).collect();
        let overrides=diff_prefabs_checked(old_inner,&nested).ok()?;
        let updated=apply_overrides_checked(new_inner,&overrides).ok()?;
        let retained:std::collections::BTreeSet<_>=updated.nodes.iter().filter_map(|n|old_host.get(&n.id).copied()).collect();
        if remove.difference(&retained).any(|id|nodes.iter().filter(|n|!remove.contains(&n.id)).any(|n|
            n.components.iter().any(|c|c.props.values().any(|v|v.references_node(*id))))){return None;}
        nodes.retain(|n| !remove.contains(&n.id));
        for n in &mut nodes {n.children.retain(|c| !remove.contains(c));}
        let mut used:std::collections::BTreeSet<u64>=nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0))).collect();
        let mut next=used.iter().copied().chain(prior_nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0))))
            .chain(updated.nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0))))
            .max().unwrap_or(0).checked_add(1)?;
        let mut remap=BTreeMap::<NodeId,NodeId>::new();
        for n in &updated.nodes{
            if let Some(old)=old_host.get(&n.id).filter(|id|!used.contains(&id.0)){
                used.insert(old.0);remap.insert(n.id,*old);
            }
        }
        for n in &updated.nodes{
            if !remap.contains_key(&n.id){
                while used.contains(&next){next=next.checked_add(1)?;}
                remap.insert(n.id,NodeId(next));used.insert(next);next=next.checked_add(1)?;
            }
        }
        let new_root = remap[&updated.root];
        let mut component_map=super::semantic::managed_prefab::ComponentMap::new();
        for n in &updated.nodes{
            let prior=old_host.get(&n.id).and_then(|id|prior_nodes.iter().find(|node|node.id==*id));
            let scope=prior.and_then(|n|n.prefab.as_ref()?.scope(inner_uuid));
            for (index,component) in n.components.iter().enumerate(){
                let stable=scope.as_ref().and_then(|s|s.file_components.iter().find(|(_,id)|**id==component.id).map(|(id,_)|*id))
                    .filter(|id|prior.is_some_and(|n|n.component_by_id(*id).is_some_and(|c|c.type_id==component.type_id)));
                let legacy=prior.and_then(|n|n.components.get(index)).filter(|c|c.type_id==component.type_id).map(|c|c.id);
                let chosen=stable.or_else(||if scope.as_ref().is_none_or(|s|s.file_components.is_empty())&&!super::semantic::managed_prefab::has_graph(&updated.nodes){legacy}else{None});
                let id=chosen.map(|c|c.0).filter(|id|!used.contains(id)).unwrap_or_else(||{let id=next;next=next.saturating_add(1);id});
                if !used.insert(id){return None;}
                component_map.insert(component.id,super::scene::ComponentId(id));
            }
        }
        let inner_ids: BTreeMap<u64, Option<PrefabLink>> = new_inner
            .nodes
            .iter()
            .map(|n| (n.id.0, n.prefab.clone()))
            .collect();
        for n in &updated.nodes {
            let mut c = n.clone();
            let file_id = c.id.0;
            let is_root = c.id == updated.root;
            c.id = remap[&n.id];
            c.parent = if is_root {
                parent
            } else {
                c.parent.and_then(|p| remap.get(&p).copied())
            };
            c.children = c
                .children
                .iter()
                .filter_map(|ch| remap.get(ch).copied())
                .collect();
            for component in &mut c.components{
                super::semantic::managed_prefab::remap(&mut component.props,&remap,&component_map).ok()?;
                component.id=component_map[&component.id];
                for value in component.props.values_mut(){value.map_node_references(&mut |id|remap.get(&id).copied());}
            }
            c.prefab = match inner_ids.get(&file_id) {
                Some(Some(l)) if l.asset != inner_uuid => Some(l.clone()),
                Some(_) => Some(PrefabLink {
                    asset: inner_uuid.to_owned(),
                    url: inner_url.to_owned(),
                    file_id,
                    root: is_root,
                    file_components:super::semantic::managed_prefab::link_component_ids(&c,n),
                    outer_scopes:Default::default(),
                }),
                None => n.prefab.clone().or_else(||old_host.get(&n.id).and_then(|id|prior_links.get(id).cloned()))
                    .filter(|l| l.asset != inner_uuid),
            };
            let link_map=super::semantic::managed_prefab::link_component_ids(&c,n);
            if let Some(link)=c.prefab.as_mut(){
                if link.asset!=inner_uuid{
                    link.remap_components(&component_map);
                    link.outer_scopes.insert(inner_uuid.into(),PrefabScope{file_id,file_components:link_map});
                }
            }
            nodes.push(c);
        }
        if let Some(p) = parent
            && let Some(p) = nodes.iter_mut().find(|n| n.id == p)
        {
            let at = index.min(p.children.len());
            p.children.insert(at, new_root);
        }
    }
    super::semantic::managed_prefab::validate_scope(&nodes).ok()?;
    Some(PrefabAsset {
        kind: host.kind.clone(),
        root: host.root,
        nodes,
    })
}

fn descendant_ids(nodes: &[Node], root: NodeId) -> std::collections::BTreeSet<NodeId> {
    let mut out = std::collections::BTreeSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if !out.insert(id) {
            continue;
        }
        if let Some(n) = nodes.iter().find(|n| n.id == id) {
            stack.extend(n.children.iter().copied());
        }
    }
    out
}

/// How many nodes of an instance differ from the prefab (ignoring the root's transform and
/// name, which every instance sets). Added and removed nodes count too.
pub fn count_overrides(instance: &Subtree, prefab: &PrefabAsset) -> usize {
    let by_file: BTreeMap<u64, &Node> = prefab.nodes.iter().map(|n| (n.id.0, n)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut count = 0;
    let reference_map:BTreeMap<_,_>=instance.nodes.iter().filter_map(|n|n.prefab.as_ref().map(|l|(n.id,NodeId(l.file_id)))).collect();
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
            && n.components.iter().zip(&p.components).all(|(a, b)| {
                let mut props=a.props.clone();
                for value in props.values_mut(){value.map_node_references(&mut |id|Some(reference_map.get(&id).copied().unwrap_or(NodeId(u64::MAX))));}
                a.type_id == b.type_id && a.enabled == b.enabled && props == b.props
            });
        let same_node = n.active == p.active && n.layer == p.layer && n.tag == p.tag;
        let same_transform = link.root
            || (n.position == p.position
                && n.rotation == p.rotation
                && n.scale == p.scale
                && n.name == p.name);
        if !(same_comps && same_node && same_transform) {
            count += 1;
        }
    }
    count
        + prefab
            .nodes
            .iter()
            .filter(|n| !seen.contains(&n.id.0))
            .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reusable_prefab_refs_roundtrip_and_variant_added_nodes_remap_globally(){
        use crate::domain::{Component,ComponentId,Value};
        let mut scene=Scene::new("source");
        let root=scene.create_node(scene.root,"Parent",None).unwrap();
        let child=scene.create_node(root,"Child",None).unwrap();
        let external=scene.create_node(scene.root,"Outside",None).unwrap();
        let id=ComponentId(scene.alloc_id());
        scene.node_mut(root).unwrap().components.push(Component{id,type_id:"Ref".into(),enabled:true,props:BTreeMap::from([
            ("refs".into(),Value::Array(vec![Value::Node(Some(child)),Value::Node(Some(external))]))
        ])});
        let prefab=PrefabAsset::from_subtree(&scene.snapshot(root).unwrap());
        let source_root=prefab.nodes.iter().find(|n|n.id==prefab.root).unwrap();
        assert_eq!(source_root.components[0].props["refs"],Value::Array(vec![Value::Node(Some(source_root.children[0])),Value::Node(None)]));
        let inst=prefab.instantiate(&mut scene,NodeId(1),0,"prefab","db://assets/p.prefab");
        let copied=inst.nodes.iter().find(|n|n.id==inst.root).unwrap();
        assert_eq!(copied.components[0].props["refs"],Value::Array(vec![Value::Node(Some(copied.children[0])),Value::Node(None)]));
        let mut base_scene=Scene::new("Base");
        let base_root=base_scene.root;
        let component=ComponentId(base_scene.alloc_id());
        base_scene.node_mut(base_root).unwrap().components.push(Component{id:component,type_id:"Ref".into(),enabled:true,props:BTreeMap::new()});
        let (r,nodes)=base_scene.prefab_parts();
        let base=PrefabAsset{kind:"prefab".into(),root:r,nodes};
        let mut a=base.nodes[0].clone();a.id=NodeId(component.0);a.parent=Some(base.root);a.name="Added A".into();a.children.clear();
        a.components[0].id=ComponentId(101);a.components[0].props.insert("peer".into(),Value::Node(Some(NodeId(77))));
        a.prefab=Some(PrefabLink{asset:"nested".into(),url:"db://assets/nested.prefab".into(),file_id:1,root:true,file_components:Default::default(),outer_scopes:Default::default()});
        let mut b=a.clone();b.id=NodeId(77);b.name="Added B".into();b.prefab=None;
        b.components[0].id=ComponentId(102);b.components[0].props.insert("peer".into(),Value::Node(Some(a.id)));
        let diff=VariantOverrides{added:vec![AddedSubtree{parent:r.0,index:0,nodes:vec![a]},AddedSubtree{parent:r.0,index:1,nodes:vec![b]}],..Default::default()};
        let rebuilt=apply_overrides(&base,&diff);
        let a=rebuilt.nodes.iter().find(|n|n.name=="Added A").unwrap();
        let b=rebuilt.nodes.iter().find(|n|n.name=="Added B").unwrap();
        assert_ne!(a.id.0,component.0);
        assert_eq!(a.components[0].props["peer"],Value::Node(Some(b.id)));
        assert_eq!(b.components[0].props["peer"],Value::Node(Some(a.id)));
        assert_eq!(a.prefab.as_ref().unwrap().asset,"nested");
        Scene::from_prefab("resolved",rebuilt.root,rebuilt.nodes).unwrap().validate_loaded_graph().unwrap();
    }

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
        assert!(
            inst.nodes
                .iter()
                .all(|n| n.prefab.as_ref().is_some_and(|l| l.asset == "uuid-1"))
        );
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
        s.node_mut(a).unwrap().components.push(Component {
            id: ComponentId(900),
            type_id: "Hp".into(),
            enabled: true,
            props: [("max".to_owned(), Value::Int(10))].into(),
        });
        let base = PrefabAsset::from_subtree(&s.snapshot(a).unwrap());

        // The variant: more hp, no tail, a hat on the eye, the eye hidden.
        let mut v = base.clone();
        let root = v.root;
        v.nodes
            .iter_mut()
            .find(|n| n.id == root)
            .unwrap()
            .components[0]
            .props
            .insert("max".into(), Value::Int(30));
        let tail = v.nodes.iter().find(|n| n.name == "Tail").unwrap().id;
        v.nodes.retain(|n| n.id != tail);
        v.nodes
            .iter_mut()
            .for_each(|n| n.children.retain(|c| *c != tail));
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
        assert!(
            diff_prefabs(&rebuilt, &v).count() == 0,
            "apply(diff) gives the variant back"
        );

        // A base edit (rename the eye) flows into the variant; the variant's own edits stay.
        let mut base2 = base.clone();
        base2
            .nodes
            .iter_mut()
            .find(|n| n.id == eye_id)
            .unwrap()
            .name = "BigEye".into();
        let v2 = apply_overrides(&base2, &o);
        let e2 = v2.nodes.iter().find(|n| n.id == eye_id).unwrap();
        assert_eq!(e2.name, "BigEye");
        assert!(!e2.active);
        assert!(v2.nodes.iter().any(|n| n.name == "Hat"));
        let _ = eye;
    }

    #[test]
    fn nested_instance_survives_in_the_host_and_follows_the_inner_prefab() {
        let mut s = Scene::new("s");
        let body = s.create_node(s.root, "Body", None).unwrap();
        let _eye = s.create_node(body, "Eye", None).unwrap();
        let inner = PrefabAsset::from_subtree(&s.snapshot(body).unwrap());
        let rig = s.create_node(s.root, "Rig", None).unwrap();
        let inst = inner.instantiate(&mut s, rig, 0, "uuid-b", "db://assets/b.prefab");
        assert!(inst.nodes.iter().any(|n| {
            n.prefab
                .as_ref()
                .is_some_and(|l| l.asset == "uuid-b" && l.root)
        }));
        s.insert_subtree(inst).unwrap();
        let host = PrefabAsset::from_subtree(&s.snapshot(rig).unwrap());
        assert!(
            host.nodes
                .iter()
                .find(|n| n.id == host.root)
                .unwrap()
                .prefab
                .is_none()
        );
        assert!(
            host.nodes
                .iter()
                .any(|n| n.prefab.as_ref().is_some_and(|l| l.asset == "uuid-b"))
        );

        let mut changed = inner.clone();
        changed
            .nodes
            .iter_mut()
            .find(|n| n.name == "Eye")
            .unwrap()
            .active = false;
        let updated =
            refresh_nested(&host, "uuid-b", "db://assets/b.prefab", &inner, &changed).unwrap();
        let eye = updated.nodes.iter().find(|n| n.name == "Eye").unwrap();
        assert!(!eye.active);
        assert_eq!(eye.prefab.as_ref().unwrap().asset, "uuid-b");
        let again = refresh_nested(
            &updated,
            "uuid-b",
            "db://assets/b.prefab",
            &changed,
            &changed,
        )
        .unwrap();
        assert!(!again.nodes.iter().find(|n| n.name == "Eye").unwrap().active);
        assert!(refresh_nested(&host, "other", "db://x", &inner, &changed).is_none());

        // A second refresh must not retarget the host root, and instantiating the host keeps B's link.
        assert!(
            updated
                .nodes
                .iter()
                .find(|n| n.id == updated.root)
                .unwrap()
                .prefab
                .is_none()
        );
        let mut scene = Scene::new("out");
        let parent = scene.root;
        let inst = updated.instantiate(&mut scene, parent, 0, "uuid-a", "db://assets/a.prefab");
        assert!(
            inst.nodes
                .iter()
                .find(|n| n.id == inst.root)
                .unwrap()
                .prefab
                .as_ref()
                .is_some_and(|l| l.asset == "uuid-a" && l.root)
        );
        assert!(inst.nodes.iter().any(|n| {
            n.prefab
                .as_ref()
                .is_some_and(|l| l.asset == "uuid-b" && l.root)
        }));
    }

    #[test]
    fn refresh_keeps_host_overrides_and_one_field_does_not_rewrite_the_rest() {
        use crate::domain::{Component, ComponentId, Value};
        let mut s = Scene::new("s");
        let body = s.create_node(s.root, "Body", None).unwrap();
        let _eye = s.create_node(body, "Eye", None).unwrap();
        s.node_mut(body).unwrap().components.push(Component {
            id: ComponentId(3),
            type_id: "Hp".into(),
            enabled: true,
            props: [
                ("max".into(), Value::Int(10)),
                ("min".into(), Value::Int(1)),
            ]
            .into(),
        });
        let inner = PrefabAsset::from_subtree(&s.snapshot(body).unwrap());
        let rig = s.create_node(s.root, "Rig", None).unwrap();
        let nested_tree = inner.instantiate(&mut s, rig, 0, "uuid-b", "db://assets/b.prefab");
        s.insert_subtree(nested_tree).unwrap();
        let nested = s.node(rig).unwrap().children[0];
        let eye_id = s
            .node(nested)
            .unwrap()
            .children
            .iter()
            .copied()
            .find(|id| s.node(*id).unwrap().name == "Eye")
            .unwrap();
        s.node_mut(eye_id).unwrap().name = "Big".into();
        s.create_node(nested, "Hat", None).unwrap();
        let host = PrefabAsset::from_subtree(&s.snapshot(rig).unwrap());

        let mut changed = inner.clone();
        changed
            .nodes
            .iter_mut()
            .find(|n| n.name == "Eye")
            .unwrap()
            .active = false;
        let updated =
            refresh_nested(&host, "uuid-b", "db://assets/b.prefab", &inner, &changed).unwrap();
        let eye = updated.nodes.iter().find(|n| n.name == "Big").unwrap();
        assert!(!eye.active, "base edit arrives");
        assert_eq!(eye.prefab.as_ref().unwrap().asset, "uuid-b");
        let hat = updated.nodes.iter().find(|n| n.name == "Hat").unwrap();
        assert!(
            hat.prefab.is_none(),
            "a node the host added is not part of B"
        );

        let file_id = updated
            .nodes
            .iter()
            .find(|n| n.prefab.as_ref().is_some_and(|l| l.root))
            .unwrap()
            .prefab
            .as_ref()
            .unwrap()
            .file_id;
        let mut only = inner.clone();
        let source = Node {
            components: vec![Component {
                id: ComponentId(1),
                type_id: "Hp".into(),
                enabled: true,
                props: [("max".into(), Value::Int(40))].into(),
            }],
            ..s.node(body).unwrap().clone()
        };
        assert!(set_prefab_field(
            &mut only,
            file_id,
            &PrefabField::ComponentProp {
                type_id: "Hp".into(),
                nth: 0,
                name: "max".into()
            },
            &source
        ));
        let hp = only
            .nodes
            .iter()
            .find(|n| n.id.0 == file_id)
            .unwrap()
            .components[0]
            .props
            .clone();
        assert_eq!(hp.get("max"), Some(&Value::Int(40)));
        assert_eq!(
            hp.get("min"),
            Some(&Value::Int(1)),
            "the other property stays"
        );

        let root = inner.nodes.iter().find(|n| n.id == inner.root).unwrap();
        assert!(!field_is_override(root, root, &PrefabField::Position));
        let mut overrides = VariantOverrides::default();
        let hidden = Node {
            active: false,
            ..source.clone()
        };
        write_variant_field(
            &mut overrides,
            file_id,
            &PrefabField::Active,
            &hidden,
            false,
        );
        assert_eq!(
            overrides.nodes.get(&file_id).and_then(|n| n.active),
            Some(false)
        );
        write_variant_field(&mut overrides, file_id, &PrefabField::Active, &hidden, true);
        assert!(
            overrides.nodes.get(&file_id).is_none(),
            "matching the base drops the override"
        );
    }

    #[test]
    fn variant_file_lists_each_override_and_stores_only_the_diff() {
        use crate::domain::{Component, ComponentId, Value};
        let mut s = Scene::new("s");
        let body = s.create_node(s.root, "Body", None).unwrap();
        let eye = s.create_node(body, "Eye", None).unwrap();
        let tail = s.create_node(body, "Tail", None).unwrap();
        s.node_mut(body).unwrap().components.push(Component {
            id: ComponentId(3),
            type_id: "Hp".into(),
            enabled: true,
            props: [("max".into(), Value::Int(10))].into(),
        });
        let base = PrefabAsset::from_subtree(&s.snapshot(body).unwrap());
        let mut changed = base.clone();
        changed
            .nodes
            .iter_mut()
            .find(|n| n.name == "Eye")
            .unwrap()
            .active = false;
        changed
            .nodes
            .iter_mut()
            .find(|n| n.id == changed.root)
            .unwrap()
            .components[0]
            .props
            .insert("max".into(), Value::Int(30));
        let tail_id = changed.nodes.iter().find(|n| n.name == "Tail").unwrap().id;
        changed.nodes.retain(|n| n.id != tail_id);
        changed
            .nodes
            .iter_mut()
            .for_each(|n| n.children.retain(|c| *c != tail_id));
        let o = diff_prefabs(&base, &changed);
        let file = PrefabVariant::new("uuid-base", "db://assets/b.prefab", o.clone()).to_json();
        let PrefabFile::Variant(stored) = PrefabFile::from_json(&file).unwrap() else {
            panic!("a variant file stays a diff, it is not rewritten as a plain prefab");
        };
        assert_eq!(stored.overrides.removed, o.removed);
        assert!(
            stored.overrides.nodes.values().all(|n| n.name.is_none()),
            "unchanged name is not stored"
        );
        assert!(
            !file.contains("Tail"),
            "a removed node is stored by id, not copied"
        );

        let rows = list_overrides(&base, &o);
        assert!(
            rows.iter()
                .any(|r| r.node == "Eye" && r.field == "active" && r.detail == "false")
        );
        assert!(rows.iter().any(|r| r.node == "Body"
            && r.component == "Hp"
            && r.field == "max"
            && r.detail == "30"));
        assert!(
            rows.iter()
                .any(|r| r.node == "Tail" && r.field == "removed")
        );
        assert!(
            !rows.iter().any(|r| r.node == "Body" && r.field == "name"),
            "unchanged fields are not listed"
        );

        let active = rows
            .iter()
            .find(|r| r.field == "active")
            .unwrap()
            .target
            .clone();
        let mut left = o.clone();
        assert!(drop_override(&mut left, &active));
        let again = list_overrides(&base, &left);
        assert!(!again.iter().any(|r| r.field == "active"));
        assert!(again.iter().any(|r| r.field == "max"));
        assert!(again.iter().any(|r| r.field == "removed"));
        let _ = (eye, tail);
    }
}

/// S5 checked authoring APIs. Legacy read/export paths keep their previous
/// format; no managed owner may enter runtime materialization before S6.
impl PrefabAsset{
    pub fn from_subtree_checked(tree:&Subtree,base:Option<&PrefabAsset>)->Result<Self,String>{
        use super::{scene::ComponentId,semantic::managed_prefab as m};
        let mut asset=Self::from_subtree(tree);
        if !m::has_graph(&tree.nodes)&&!base.is_some_and(|b|m::has_graph(&b.nodes))&&!(base.is_some()&&tree.nodes.iter().any(|n|n.prefab.as_ref().is_some_and(|l|!l.file_components.is_empty()))){return Ok(asset)}
        // Two-pass allocation: first all nodes, then all components, then
        // rewrite typed references (including keys) in a detached asset.
        let outer=tree.nodes.iter().find(|n|n.id==tree.root).and_then(|n|n.prefab.as_ref()).map(|l|l.asset.clone());
        let mut ns=m::NodeMap::new();
        let mut used=std::collections::BTreeSet::new();
        let reserved:std::collections::BTreeSet<_>=base.into_iter().flat_map(|b|b.nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0)))).collect();
        let mut next=reserved.iter().copied().chain(tree.nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0)))).max().unwrap_or(0).checked_add(1).ok_or("Prefab ID exhausted")?;
        for n in &tree.nodes{
            let stable=outer.as_ref().and_then(|a|n.prefab.as_ref()?.scope(a)).map(|s|s.file_id).filter(|id|base.is_some_and(|b|b.nodes.iter().any(|n|n.id.0==*id)));
            let id=if let Some(id)=stable{if !used.insert(id){return Err("Duplicate stable node identity".into())}id}else{
                while used.contains(&next)||reserved.contains(&next){next=next.checked_add(1).ok_or("Prefab IDs exhausted")?}
                let id=next;used.insert(id);next=next.checked_add(1).ok_or("Prefab IDs exhausted")?;id
            };
            ns.insert(n.id,NodeId(id));
        }
        asset.root=ns[&tree.root];
        for (old,new) in tree.nodes.iter().zip(&mut asset.nodes){
            new.id=ns[&old.id];new.parent=if old.id==tree.root{None}else{old.parent.and_then(|id|ns.get(&id).copied())};new.children=old.children.iter().map(|id|ns[id]).collect();
            // Rebuild ordinary legacy node references from the unmodified source.
            new.components=old.components.clone();
        }
        let mut cs=m::ComponentMap::new();
        for (old,new) in tree.nodes.iter().zip(&mut asset.nodes){
            let file_node=base.and_then(|b|b.nodes.iter().find(|n|n.id==new.id));
            for (a,b) in old.components.iter().zip(&mut new.components){
                let stable=outer.as_ref().and_then(|asset|old.prefab.as_ref()?.scope(asset)).and_then(|scope|scope.file_components.get(&a.id).copied()).filter(|id|file_node.is_some_and(|n|n.component_by_id(*id).is_some_and(|c|c.type_id==a.type_id)));
                if file_node.is_some()&&outer.as_ref().and_then(|asset|old.prefab.as_ref()?.scope(asset)).is_none_or(|s|s.file_components.is_empty())&&file_node.is_some_and(|n|n.components.iter().any(|c|c.type_id==a.type_id)){
                    return Err("Legacy prefab component identities are ambiguous; recreate or relink before managed Apply".into())
                }
                let id=if let Some(id)=stable{if !used.insert(id.0){return Err("Duplicate stable component identity".into())}id}else{
                    while used.contains(&next)||reserved.contains(&next){next=next.checked_add(1).ok_or("Prefab IDs exhausted")?}
                    let id=ComponentId(next);used.insert(next);next=next.checked_add(1).ok_or("Prefab IDs exhausted")?;id
                };
                cs.insert(a.id,id);b.id=id;for v in b.props.values_mut(){v.map_node_references(&mut |id|ns.get(&id).copied());}
            }
            if let Some(link)=new.prefab.as_mut(){link.remap_components(&cs);if let Some(outer)=&outer{link.outer_scopes.remove(outer);}
                link.outer_scopes.retain(|asset,_|tree.nodes.iter().any(|n|n.id!=tree.root&&n.prefab.as_ref().is_some_and(|l|l.root&&l.asset==*asset)));
            }
        }
        m::remap_nodes(&mut asset.nodes,&ns,&cs)?;m::validate_scope(&asset.nodes)?;Ok(asset)
    }
    pub fn instantiate_checked(&self,scene:&mut Scene,parent:NodeId,index:usize,asset:&str,url:&str)->Result<Subtree,String>{
        use super::semantic::managed_prefab as m;
        m::validate_scope(&self.nodes)?;
        let mut scratch=scene.clone();let tree=self.instantiate(&mut scratch,parent,index,asset,url);
        let ns:m::NodeMap=self.nodes.iter().zip(&tree.nodes).map(|(a,b)|(a.id,b.id)).collect();
        let cs:m::ComponentMap=self.nodes.iter().zip(&tree.nodes).flat_map(|(a,b)|a.components.iter().zip(&b.components).map(|(a,b)|(a.id,b.id))).collect();
        let mut tree=tree;m::remap_nodes(&mut tree.nodes,&ns,&cs)?;
        // Reserve IDs only after successful remap.
        scene.replace_graph_preserving_allocator(scratch);Ok(tree)
    }
}

pub fn diff_prefabs_checked(base:&PrefabAsset,target:&PrefabAsset)->Result<VariantOverrides,String>{
    use super::semantic::{managed_prefab as m,managed_variant::ComponentDelta};
    let mut out=diff_prefabs(base,target);
    if !m::has_graph(&base.nodes)&&!m::has_graph(&target.nodes){return Ok(out)}
    m::validate_scope(&base.nodes)?;m::validate_scope(&target.nodes)?;
    for n in &base.nodes{if let Some(t)=target.nodes.iter().find(|t|t.id==n.id){
        let delta=ComponentDelta::between(n,t)?;
        if let Some(d)=out.nodes.get_mut(&n.id.0){d.components.clear();d.added_components.clear();d.removed_components.clear();}
        if !delta.is_empty(){out.managed_component_overrides.insert(n.id.0,delta);}
    }}
    out.nodes.retain(|_,d|!d.is_empty());Ok(out)
}
pub fn apply_overrides_checked(base:&PrefabAsset,o:&VariantOverrides)->Result<PrefabAsset,String>{
    use super::semantic::managed_prefab as m;
    let managed=m::has_graph(&base.nodes)||!o.managed_component_overrides.is_empty()||o.added.iter().any(|a|m::has_graph(&a.nodes))
        ||o.nodes.values().any(|n|n.components.iter().any(|c|c.props.contains_key(super::semantic::managed_authoring::SLOT))||n.added_components.iter().any(|c|c.props.contains_key(super::semantic::managed_authoring::SLOT)));
    if managed{
        // Never guess what an added ID refers to after a base allocation
        // collision. Preserve original variant and show conflict instead.
        let mut ids:std::collections::BTreeSet<_>=base.nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0))).collect();
        for id in o.added.iter().flat_map(|a|a.nodes.iter().flat_map(|n|std::iter::once(n.id.0).chain(n.components.iter().map(|c|c.id.0))))
            .chain(o.nodes.values().flat_map(|n|n.added_components.iter().map(|c|c.id.0)))
            .chain(o.managed_component_overrides.values().flat_map(|n|n.added.iter().map(|c|c.id.0))){
            if !ids.insert(id){return Err("Managed variant added file identity collides with base; resolve explicitly".into())}
        }
    }
    let mut result=apply_overrides(base,o);
    for (id,delta) in &o.managed_component_overrides{
        let node=result.nodes.iter_mut().find(|n|n.id.0==*id).ok_or("Stale managed variant owner node")?;
        if o.nodes.get(id).is_some_and(|n|!n.components.is_empty()||!n.added_components.is_empty()||!n.removed_components.is_empty()){return Err("Conflicting legacy and stable variant component overrides".into())}
        delta.apply(node)?;
    }
    if managed{m::validate_scope(&result.nodes)?}
    Scene::from_prefab("variant",result.root,result.nodes.clone())?.validate_loaded_graph()?;
    Ok(result)
}

/// Link a scene subtree to a checked saved file, keeping nested inner links
/// and recording the outer identity independently on each node.
pub fn links_for_instance(tree:&Subtree,file:&PrefabAsset,asset:&str,url:&str)->Vec<(NodeId,Option<PrefabLink>)>{
    use super::semantic::managed_prefab::link_component_ids;
    tree.nodes.iter().zip(&file.nodes).map(|(n,p)|{
        let components=link_component_ids(n,p);
        let link=if let Some(mut inner)=p.prefab.clone(){
            inner.remap_components(&p.components.iter().zip(&n.components).map(|(a,b)|(a.id,b.id)).collect());
            inner.outer_scopes.insert(asset.into(),PrefabScope{file_id:p.id.0,file_components:components});inner
        }else{PrefabLink{asset:asset.into(),url:url.into(),file_id:p.id.0,root:p.id==file.root,file_components:components,outer_scopes:Default::default()}};
        (n.id,Some(link))
    }).collect()
}

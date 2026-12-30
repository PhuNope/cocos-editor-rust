//! The scene graph: an arena of nodes with parent/child links, each carrying a transform
//! and a list of data components. Pure model: every edit the editor makes goes through
//! commands (see `application::commands`) that call these primitives.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::math::{Affine2, Vec2, Vec3};
use super::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ComponentId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: ComponentId,
    pub type_id: String,
    pub enabled: bool,
    pub props: BTreeMap<String, Value>,
}

impl Component {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.props.get(name)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub active: bool,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub position: Vec3,
    /// Euler angles in degrees.
    pub rotation: Vec3,
    pub scale: Vec3,
    pub layer: i64,
    pub components: Vec<Component>,
    /// Tag from Project Settings (empty = untagged).
    #[serde(default)]
    pub tag: String,
    /// Set on nodes that belong to a prefab instance.
    #[serde(default)]
    pub prefab: Option<super::prefab::PrefabLink>,
}

impl Node {
    pub fn component(&self, type_id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.type_id == type_id)
    }

    pub fn component_by_id(&self, id: ComponentId) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn component_by_id_mut(&mut self, id: ComponentId) -> Option<&mut Component> {
        self.components.iter_mut().find(|c| c.id == id)
    }

    pub fn local_affine(&self) -> Affine2 {
        Affine2::from_trs(
            Vec2::new(self.position.x, self.position.y),
            self.rotation.z,
            Vec2::new(self.scale.x, self.scale.y),
        )
    }
}

/// A removed subtree, kept so the removal can be undone or the nodes pasted elsewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Subtree {
    pub root: NodeId,
    pub parent: Option<NodeId>,
    pub index: usize,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SceneError {
    NoSuchNode(NodeId),
    IsRoot,
    WouldCycle,
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SceneError::NoSuchNode(id) => write!(f, "node {} does not exist", id.0),
            SceneError::IsRoot => write!(f, "the scene root can't be changed this way"),
            SceneError::WouldCycle => write!(f, "a node can't become a child of itself"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub root: NodeId,
    nodes: BTreeMap<NodeId, Node>,
    next_id: u64,
    #[serde(default, skip_serializing_if="super::animation::Animation::is_empty")]
    pub animation: super::animation::Animation,
    #[serde(default,skip_serializing_if="super::runtime_ui::RuntimeUi::is_empty")]
    pub runtime_ui:super::runtime_ui::RuntimeUi,
}

impl Scene {
    pub fn new(name: &str) -> Self {
        let root = NodeId(1);
        let mut nodes = BTreeMap::new();
        nodes.insert(root, Self::blank_node(root, name, None));
        Self {
            name: name.to_owned(),
            root,
            nodes,
            next_id: 2,
            animation: Default::default(),
            runtime_ui:Default::default(),
        }
    }

    /// A scene whose graph is exactly a prefab's nodes. Used by prefab edit mode.
    pub fn from_prefab(name: &str, root: NodeId, nodes: Vec<Node>) -> Result<Self, String> {
        if !nodes.iter().any(|n| n.id == root) {
            return Err("prefab root is missing".into());
        }
        let mut map = BTreeMap::new();
        let mut next = 2u64;
        for n in nodes {
            next = next.max(n.id.0.saturating_add(1));
            for c in &n.components {
                next = next.max(c.id.0.saturating_add(1));
            }
            if map.insert(n.id, n).is_some() {
                return Err("prefab has two nodes with the same id".into());
            }
        }
        Ok(Self {
            name: name.to_owned(),
            root,
            nodes: map,
            next_id: next,
            animation: Default::default(),
            runtime_ui:Default::default(),
        })
    }

    /// Guard deserialized scene graphs before reload/recovery enters editor UI.
    pub fn validate_loaded_graph(&self)->Result<(),String>{
        self.animation.validate()?;
        use std::collections::BTreeSet;
        let root=self.nodes.get(&self.root).ok_or("Scene root missing")?;
        if root.parent.is_some(){return Err("Scene root has a parent".into());}
        let mut visited=BTreeSet::new();
        let mut all_ids=BTreeSet::new();
        let mut todo=vec![self.root];
        while let Some(id)=todo.pop(){
            if !visited.insert(id){return Err("Scene has repeated/cyclic child".into());}
            let n=self.nodes.get(&id).ok_or("Scene child missing")?;
            if n.id!=id||!all_ids.insert(id.0){return Err("Invalid scene node identity".into());}
            for c in &n.components{
                if !all_ids.insert(c.id.0){return Err("Duplicate component identity".into());}
            }
            for child in &n.children{
                let sub=self.nodes.get(child).ok_or("Scene child missing")?;
                if sub.parent!=Some(id){return Err("Scene parent/child mismatch".into());}
                todo.push(*child);
            }
        }
        if visited.len()!=self.nodes.len(){return Err("Scene contains unreachable nodes".into());}
        if all_ids.last().is_some_and(|last|self.next_id<=*last)||self.next_id==u64::MAX{return Err("Scene allocator is invalid".into());}
        Ok(())
    }

    /// Root id and nodes, in id order, to write back as a prefab file.
    pub fn prefab_parts(&self) -> (NodeId, Vec<Node>) {
        let mut nodes: Vec<Node> = self.nodes.values().cloned().collect();
        nodes.sort_by_key(|n| n.id.0);
        (self.root, nodes)
    }

    fn blank_node(id: NodeId, name: &str, parent: Option<NodeId>) -> Node {
        Node {
            id,
            name: name.to_owned(),
            active: true,
            parent,
            children: Vec::new(),
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            layer: 1 << 25,
            components: Vec::new(),
            tag: String::new(),
            prefab: None,
        }
    }

    /// Rebuild a validated authored draft without reusing previously allocated IDs.
    pub(crate) fn replace_graph_preserving_allocator(&mut self, mut next:Scene){
        next.next_id=next.next_id.max(self.next_id);
        *self=next;
    }

    /// Safe admission before planning a complete copied forest on a scratch scene.
    pub(crate) fn can_allocate_ids(&self,count:usize)->bool{
        u64::try_from(count).ok().and_then(|n|self.next_id.checked_add(n)).is_some_and(|next|next<u64::MAX)
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Bounded canonical position of a non-root node in the exported
    /// hierarchy. Verify both graph directions and reject cycles.
    pub(crate) fn root_path(&self,mut id:NodeId)->Option<Vec<usize>>{
        let mut path=vec![];
        while id!=self.root{
            if path.len()>=16{return None}
            let parent=self.node(id)?.parent?;let n=self.node(parent)?;
            let mut refs=n.children.iter().enumerate().filter(|(_,child)|**child==id);
            let (index,_)=refs.next()?;if refs.next().is_some()||index>=1024{return None}
            path.push(index);id=parent;
        }
        path.reverse();(!path.is_empty()).then_some(path)
    }
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(&id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// Create an empty child at `index` (or at the end).
    pub fn create_node(
        &mut self,
        parent: NodeId,
        name: &str,
        index: Option<usize>,
    ) -> Result<NodeId, SceneError> {
        if !self.contains(parent) {
            return Err(SceneError::NoSuchNode(parent));
        }
        let id = NodeId(self.alloc_id());
        self.nodes
            .insert(id, Self::blank_node(id, name, Some(parent)));
        let siblings = &mut self.nodes.get_mut(&parent).expect("checked").children;
        let at = index.unwrap_or(siblings.len()).min(siblings.len());
        siblings.insert(at, id);
        Ok(id)
    }

    pub fn index_in_parent(&self, id: NodeId) -> Option<usize> {
        let parent = self.node(id)?.parent?;
        self.node(parent)?.children.iter().position(|c| *c == id)
    }

    /// Depth-first ids of `id` and all of its descendants.
    pub fn descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if let Some(node) = self.node(n) {
                out.push(n);
                stack.extend(node.children.iter().rev().copied());
            }
        }
        out
    }

    pub fn is_ancestor(&self, ancestor: NodeId, mut id: NodeId) -> bool {
        while let Some(p) = self.node(id).and_then(|n| n.parent) {
            if p == ancestor {
                return true;
            }
            id = p;
        }
        false
    }

    /// Detach `id` with its descendants and return them.
    pub fn remove_subtree(&mut self, id: NodeId) -> Result<Subtree, SceneError> {
        if id == self.root {
            return Err(SceneError::IsRoot);
        }
        let parent = self.node(id).ok_or(SceneError::NoSuchNode(id))?.parent;
        let index = self.index_in_parent(id).unwrap_or(0);
        if let Some(p) = parent.and_then(|p| self.nodes.get_mut(&p)) {
            p.children.retain(|c| *c != id);
        }
        let ids = self.descendants(id);
        let nodes = ids.iter().filter_map(|i| self.nodes.remove(i)).collect();
        Ok(Subtree {
            root: id,
            parent,
            index,
            nodes,
        })
    }

    /// Put a removed subtree back where it was (or under `parent` at `index`).
    pub fn insert_subtree(&mut self, tree: Subtree) -> Result<NodeId, SceneError> {
        let parent = tree.parent.ok_or(SceneError::IsRoot)?;
        if !self.contains(parent) {
            return Err(SceneError::NoSuchNode(parent));
        }
        let root = tree.root;
        for mut n in tree.nodes {
            if n.id == root {
                n.parent = Some(parent);
            }
            self.next_id = self.next_id.max(n.id.0 + 1);
            for c in &n.components {
                self.next_id = self.next_id.max(c.id.0 + 1);
            }
            self.nodes.insert(n.id, n);
        }
        let siblings = &mut self.nodes.get_mut(&parent).expect("checked").children;
        let at = tree.index.min(siblings.len());
        siblings.insert(at, root);
        Ok(root)
    }

    /// Copy one prefab subtree with fresh ids. Hierarchy duplicate/paste uses a forest-wide typed remap.
    pub fn clone_with_new_ids(&mut self, tree: &Subtree) -> Subtree {
        let mut map = BTreeMap::new();
        for n in &tree.nodes {
            map.insert(n.id, NodeId(self.alloc_id()));
        }
        let nodes = tree
            .nodes
            .iter()
            .map(|n| {
                let mut c = n.clone();
                c.id = map[&n.id];
                c.parent = n.parent.map(|p| *map.get(&p).unwrap_or(&p));
                c.children = n.children.iter().map(|ch| map[ch]).collect();
                for comp in &mut c.components {
                    comp.id = ComponentId(self.alloc_id());
                    for value in comp.props.values_mut(){value.map_node_references(&mut |id|map.get(&id).copied());}
                }
                c
            })
            .collect();
        Subtree {
            root: map[&tree.root],
            parent: tree.parent,
            index: tree.index,
            nodes,
        }
    }

    /// Snapshot a subtree without removing it.
    pub fn snapshot(&self, id: NodeId) -> Option<Subtree> {
        let node = self.node(id)?;
        Some(Subtree {
            root: id,
            parent: node.parent,
            index: self.index_in_parent(id).unwrap_or(0),
            nodes: self
                .descendants(id)
                .iter()
                .filter_map(|i| self.node(*i).cloned())
                .collect(),
        })
    }

    /// Move `id` under `new_parent` at `index`. Returns the old parent and index.
    pub fn reparent(
        &mut self,
        id: NodeId,
        new_parent: NodeId,
        index: usize,
    ) -> Result<(NodeId, usize), SceneError> {
        if id == self.root {
            return Err(SceneError::IsRoot);
        }
        if id == new_parent || self.is_ancestor(id, new_parent) {
            return Err(SceneError::WouldCycle);
        }
        if !self.contains(new_parent) {
            return Err(SceneError::NoSuchNode(new_parent));
        }
        let old_parent = self
            .node(id)
            .ok_or(SceneError::NoSuchNode(id))?
            .parent
            .ok_or(SceneError::IsRoot)?;
        let old_index = self.index_in_parent(id).unwrap_or(0);
        self.nodes
            .get_mut(&old_parent)
            .expect("parent")
            .children
            .retain(|c| *c != id);
        let siblings = &mut self.nodes.get_mut(&new_parent).expect("checked").children;
        siblings.insert(index.min(siblings.len()), id);
        self.nodes.get_mut(&id).expect("node").parent = Some(new_parent);
        Ok((old_parent, old_index))
    }

    /// World transform in the 2D view (the root contributes nothing).
    pub fn world_affine(&self, id: NodeId) -> Affine2 {
        let mut chain = Vec::new();
        let mut cur = Some(id);
        while let Some(c) = cur {
            if c == self.root {
                break;
            }
            match self.node(c) {
                Some(n) => {
                    chain.push(n.local_affine());
                    cur = n.parent;
                }
                None => break,
            }
        }
        chain
            .iter()
            .rev()
            .fold(Affine2::IDENTITY, |acc, m| acc.mul(m))
    }

    /// Whether the node and all its ancestors are active.
    pub fn active_in_hierarchy(&self, id: NodeId) -> bool {
        let mut cur = Some(id);
        while let Some(c) = cur {
            match self.node(c) {
                Some(n) if !n.active => return false,
                Some(n) => cur = n.parent,
                None => return false,
            }
        }
        true
    }

    /// A unique sibling name: `Node`, `Node-001`, `Node-002`... (the original's "name increase").
    pub fn unique_child_name(&self, parent: NodeId, base: &str) -> String {
        let names: Vec<&str> = self
            .node(parent)
            .map(|p| {
                p.children
                    .iter()
                    .filter_map(|c| self.node(*c))
                    .map(|n| n.name.as_str())
                    .collect()
            })
            .unwrap_or_default();
        if !names.contains(&base) {
            return base.to_owned();
        }
        (1..)
            .map(|i| format!("{base}-{i:03}"))
            .find(|n| !names.contains(&n.as_str()))
            .expect("infinite")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_and_restore_keeps_order() {
        let mut s = Scene::new("s");
        let a = s.create_node(s.root, "a", None).unwrap();
        let b = s.create_node(s.root, "b", None).unwrap();
        let _c = s.create_node(a, "c", None).unwrap();
        let t = s.remove_subtree(a).unwrap();
        assert_eq!(s.len(), 2);
        s.insert_subtree(t).unwrap();
        assert_eq!(s.node(s.root).unwrap().children, vec![a, b]);
        assert_eq!(s.len(), 4);
    }

    #[test]
    fn reparent_rejects_cycles() {
        let mut s = Scene::new("s");
        let a = s.create_node(s.root, "a", None).unwrap();
        let b = s.create_node(a, "b", None).unwrap();
        assert_eq!(s.reparent(a, b, 0), Err(SceneError::WouldCycle));
    }

    #[test]
    fn prefab_edit_roundtrip_keeps_ids() {
        let mut s = Scene::new("Hero");
        let child = s.create_node(s.root, "Body", None).unwrap();
        let (root, nodes) = s.prefab_parts();
        let back = Scene::from_prefab("Hero", root, nodes).unwrap();
        assert_eq!(back.root, s.root);
        assert_eq!(back.node(child).unwrap().name, "Body");
        assert!(Scene::from_prefab("x", NodeId(99), vec![]).is_err());
    }
}

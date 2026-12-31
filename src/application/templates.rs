//! Node templates: data-defined recipes for "Create > 2D Object > Sprite" and friends.
//! The original wires each menu entry to `create-node` with a preset; here the presets are JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::domain::{Component, ComponentId, Node, NodeId, Scene, SchemaRegistry, Subtree, Value, Vec3};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeTemplate {
    pub id: String,
    /// Menu path, e.g. `2D Object/Sprite`.
    pub menu: String,
    pub name: String,
    #[serde(default)]
    pub components: Vec<ComponentSpec>,
    #[serde(default)]
    pub children: Vec<NodeTemplate>,
    #[serde(default)]
    pub position: Option<[f64; 3]>,
    /// UI nodes must live under a Canvas; one is created when missing.
    #[serde(default)]
    pub needs_canvas: bool,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComponentSpec {
    #[serde(rename = "type")]
    pub type_id: String,
    #[serde(default)]
    pub props: BTreeMap<String, Json>,
}

#[derive(Default, Clone)]
pub struct TemplateRegistry {
    items: Vec<NodeTemplate>,
}

impl TemplateRegistry {
    pub fn register(&mut self, t: NodeTemplate) {
        self.items.retain(|x| x.id != t.id);
        self.items.push(t);
        self.items.sort_by(|a, b| (a.order, &a.menu).cmp(&(b.order, &b.menu)));
    }

    pub(crate) fn remove_owner(&mut self,owner:&str){self.items.retain(|t|t.source!=owner);}

    pub fn get(&self, id: &str) -> Option<&NodeTemplate> {
        self.items.iter().find(|t| t.id == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &NodeTemplate> {
        self.items.iter()
    }
}

/// Builds components and node subtrees from schemas and templates (Factory).
pub struct NodeFactory<'a> {
    pub schemas: &'a SchemaRegistry,
}

impl NodeFactory<'_> {
    /// A component with schema defaults, plus any overrides.
    pub fn component(&self, scene: &mut Scene, type_id: &str, overrides: &BTreeMap<String, Json>) -> Component {
        let schema = self.schemas.get(type_id);
        let mut props = schema.map(|s| s.default_props()).unwrap_or_default();
        for (k, j) in overrides {
            let kind = schema.and_then(|s| s.property(k)).map(|p| p.kind);
            let v = match kind {
                Some(kind) => Value::from_json(kind, j),
                None => guess(j),
            };
            props.insert(k.clone(), v);
        }
        Component { id: ComponentId(scene.alloc_id()), type_id: type_id.to_owned(), enabled: true, props }
    }

    /// Components a type requires (`requires` in its schema), added first.
    pub fn with_requirements(&self, scene: &mut Scene, node: &Node, type_id: &str) -> Vec<Component> {
        let mut out = Vec::new();
        if let Some(s) = self.schemas.get(type_id) {
            for r in &s.requires {
                if node.component(r).is_none() {
                    out.push(self.component(scene, r, &BTreeMap::new()));
                }
            }
        }
        out.push(self.component(scene, type_id, &BTreeMap::new()));
        out
    }

    /// Build a detached subtree from a template, placed under `parent` at the end.
    pub fn build(&self, scene: &mut Scene, t: &NodeTemplate, parent: NodeId) -> Subtree {
        let mut nodes = Vec::new();
        let index = scene.node(parent).map(|p| p.children.len()).unwrap_or(0);
        let name = scene.unique_child_name(parent, &t.name);
        let root = self.build_node(scene, t, Some(parent), &name, &mut nodes);
        Subtree { root, parent: Some(parent), index, nodes }
    }

    fn build_node(&self, scene: &mut Scene, t: &NodeTemplate, parent: Option<NodeId>, name: &str, out: &mut Vec<Node>) -> NodeId {
        let id = NodeId(scene.alloc_id());
        let mut components = Vec::new();
        for spec in &t.components {
            // Required components the template forgot are added automatically.
            if let Some(s) = self.schemas.get(&spec.type_id) {
                for r in &s.requires {
                    let listed = t.components.iter().any(|c| &c.type_id == r);
                    let added = components.iter().any(|c: &Component| &c.type_id == r);
                    if !listed && !added {
                        components.push(self.component(scene, r, &BTreeMap::new()));
                    }
                }
            }
            components.push(self.component(scene, &spec.type_id, &spec.props));
        }
        let position = t.position.map(|p| Vec3::new(p[0], p[1], p[2])).unwrap_or(Vec3::ZERO);
        let idx = out.len();
        out.push(Node {
            id,
            name: name.to_owned(),
            active: true,
            parent,
            children: Vec::new(),
            position,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            layer: 1 << 25,
            components,
            tag: String::new(),
            prefab: None,
        });
        let mut kids = Vec::new();
        for c in &t.children {
            kids.push(self.build_node(scene, c, Some(id), &c.name, out));
        }
        out[idx].children = kids;
        id
    }
}

fn guess(j: &Json) -> Value {
    match j {
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) if n.is_i64() => Value::Int(n.as_i64().unwrap_or(0)),
        Json::Number(n) => Value::Float(n.as_f64().unwrap_or(0.0)),
        Json::String(s) => Value::String(s.clone()),
        _ => Value::Null,
    }
}

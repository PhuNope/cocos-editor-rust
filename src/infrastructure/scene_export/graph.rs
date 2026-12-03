use std::collections::{BTreeMap,BTreeSet};
use crate::domain::{ComponentId,NodeId,Scene};
use super::{Diagnostic,error};

/// First pass: validate topology and allocate every object index before encoding references.
pub(super) struct Graph {
    pub order: Vec<NodeId>,
    pub nodes: BTreeMap<NodeId,usize>,
    pub components: BTreeMap<ComponentId,usize>,
    pub count: usize,
}
impl Graph {
    pub fn allocate(scene: &Scene) -> Result<Self,Diagnostic> {
        let mut graph = Self { order:Vec::new(),nodes:BTreeMap::new(),components:BTreeMap::new(),count:1 };
        let mut stack = vec![(scene.root,None)];
        let mut used_ids = BTreeSet::new();
        while let Some((id,parent)) = stack.pop() {
            let path = format!("node[{}]",id.0);
            let node = scene.node(id).ok_or_else(||error(&path,"missing node"))?;
            if node.id != id || node.parent != parent { return Err(error(&path,"node id or parent does not match graph")); }
            if !used_ids.insert(id.0) { return Err(error(&path,"duplicate id, repeated child or cycle")); }
            graph.nodes.insert(id,graph.count);
            graph.order.push(id);
            graph.count+=1;
            for c in &node.components {
                if !used_ids.insert(c.id.0) { return Err(error(&path,format!("duplicate component id {}",c.id.0))); }
                graph.components.insert(c.id,graph.count);
                graph.count+=1;
            }
            stack.extend(node.children.iter().rev().map(|child|(*child,Some(id))));
        }
        if graph.order.len()!=scene.len() { return Err(error("scene","unreachable nodes")); }
        Ok(graph)
    }
}

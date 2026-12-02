//! What the user is working on. Panels react to it; the inspector shows it.

use crate::domain::NodeId;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Selection {
    #[default]
    None,
    Nodes(Vec<NodeId>),
    Asset(String),
}

/// Selection plus back/forward history (the original inspector's "Backward/Forward Selection").
#[derive(Default)]
pub struct SelectionService {
    current: Selection,
    back: Vec<Selection>,
    forward: Vec<Selection>,
}

const HISTORY_LIMIT: usize = 50;

impl SelectionService {
    pub fn current(&self) -> &Selection {
        &self.current
    }

    pub fn set(&mut self, sel: Selection) {
        if sel == self.current {
            return;
        }
        let prev = std::mem::replace(&mut self.current, sel);
        if prev != Selection::None {
            self.back.push(prev);
            if self.back.len() > HISTORY_LIMIT {
                self.back.remove(0);
            }
        }
        self.forward.clear();
    }

    pub fn select_node(&mut self, id: NodeId) {
        self.set(Selection::Nodes(vec![id]));
    }

    /// Ctrl-click behaviour: add or remove one node.
    pub fn toggle_node(&mut self, id: NodeId) {
        let mut v = self.nodes().to_vec();
        if let Some(i) = v.iter().position(|n| *n == id) {
            v.remove(i);
        } else {
            v.push(id);
        }
        self.set(if v.is_empty() { Selection::None } else { Selection::Nodes(v) });
    }

    pub fn nodes(&self) -> &[NodeId] {
        match &self.current {
            Selection::Nodes(v) => v,
            _ => &[],
        }
    }

    pub fn is_node_selected(&self, id: NodeId) -> bool {
        self.nodes().contains(&id)
    }

    pub fn clear(&mut self) {
        self.set(Selection::None);
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn go_back(&mut self) {
        if let Some(s) = self.back.pop() {
            self.forward.push(std::mem::replace(&mut self.current, s));
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(s) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.current, s));
        }
    }

    /// Drop nodes that no longer exist (after undo or delete).
    pub fn retain_nodes(&mut self, exists: impl Fn(NodeId) -> bool) {
        if let Selection::Nodes(v) = &mut self.current {
            v.retain(|n| exists(*n));
            if v.is_empty() {
                self.current = Selection::None;
            }
        }
    }
}

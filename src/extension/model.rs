//! Data types extensions describe themselves with (all deserializable from JSON).

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

/// A menu entry; `path` is `Menu/Submenu`, e.g. `Node/2D Object`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MenuItem {
    pub path: String,
    pub label: String,
    pub message: String,
    #[serde(default)]
    pub args: Json,
    #[serde(default)]
    pub order: i32,
    /// Draw a separator above this entry.
    #[serde(default)]
    pub separator: bool,
    #[serde(default)]
    pub owner: String,
}

/// A keyboard shortcut that posts a message. `when` lists panel ids (`hierarchy|scene`)
/// the shortcut is limited to; empty means everywhere.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShortcutDecl {
    pub message: String,
    pub win: String,
    #[serde(default)]
    pub mac: Option<String>,
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub args: Json,
}

/// Where a panel opens by default.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockHint {
    Left,
    #[default]
    Bottom,
    Right,
    Center,
    /// A floating window (settings windows open this way).
    Float,
}

/// Where a dragged tab is dropped on a panel group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropZone {
    /// Join the group as a tab.
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PanelDecl {
    pub title: String,
    /// `simple-json` panels are built from `layout`; others are provided by Rust code.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub layout: Vec<Widget>,
    #[serde(default)]
    pub dock: DockHint,
}

/// A data-defined custom inspector for one component or asset type (the original's
/// header / section / footer slots, plus a simple-json body).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InspectorLayout {
    #[serde(default)]
    pub header: Vec<Widget>,
    /// When given, properties are drawn in these sections instead of the plain list.
    #[serde(default)]
    pub sections: Vec<Section>,
    /// Properties never shown.
    #[serde(default)]
    pub hide: Vec<String>,
    #[serde(default)]
    pub footer: Vec<Widget>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    #[serde(default)]
    pub properties: Vec<String>,
    #[serde(default)]
    pub widgets: Vec<Widget>,
    #[serde(default)]
    pub collapsed: bool,
}

/// Building blocks for data-driven panels and inspectors.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Widget {
    /// Text; may use `{store.key}`, `{scene.nodes}`, `{selection.name}`, `{prop.<name>}`.
    Label {
        text: String,
        #[serde(default)]
        strong: bool,
        #[serde(default)]
        color: Option<String>,
    },
    Help {
        text: String,
    },
    Separator,
    Button {
        label: String,
        message: String,
        #[serde(default)]
        args: Json,
        #[serde(default)]
        tooltip: Option<String>,
    },
    /// A bar filled by `value / max`; both may be component properties or store keys.
    Progress {
        value: String,
        max: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        color: Option<String>,
    },
    /// A component property drawn with the standard (or custom) property drawer.
    Property {
        name: String,
    },
    StoreNumber {
        key: String,
        label: String,
        #[serde(default)]
        min: Option<f64>,
        #[serde(default)]
        max: Option<f64>,
        #[serde(default)]
        slider: bool,
    },
    StoreToggle {
        key: String,
        label: String,
    },
    StoreText {
        key: String,
        label: String,
    },
    /// Colour swatch from a property or a hex string.
    Swatch {
        source: String,
    },
    Row {
        children: Vec<Widget>,
    },
    Group {
        title: String,
        children: Vec<Widget>,
        #[serde(default)]
        collapsed: bool,
    },
    /// Show children only when a value (property or store key) equals something.
    If {
        value: String,
        equals: Json,
        children: Vec<Widget>,
    },
}

/// Dock layout tree, the same format as the original's `layout-web.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LayoutNode {
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub percent: Option<f32>,
    #[serde(default)]
    pub children: Vec<LayoutNode>,
    #[serde(default)]
    pub panels: Vec<String>,
    #[serde(default)]
    pub active: usize,
}

impl Default for LayoutNode {
    fn default() -> Self {
        LayoutNode { direction: None, percent: None, children: Vec::new(), panels: vec!["scene".into()], active: 0 }
    }
}

impl LayoutNode {
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }

    pub fn contains_panel(&self, id: &str) -> bool {
        self.panels.iter().any(|p| p == id) || self.children.iter().any(|c| c.contains_panel(id))
    }

    pub fn leaves_mut(&mut self) -> Vec<&mut LayoutNode> {
        if self.is_leaf() {
            return vec![self];
        }
        self.children.iter_mut().flat_map(|c| c.leaves_mut()).collect()
    }

    /// Show a panel: activate its tab if docked, else add it to the leaf matching `hint`.
    pub fn open(&mut self, id: &str, hint: DockHint) {
        for leaf in self.leaves_mut() {
            if let Some(i) = leaf.panels.iter().position(|p| p == id) {
                leaf.active = i;
                return;
            }
        }
        let wanted = match hint {
            DockHint::Left => "hierarchy",
            DockHint::Right => "inspector",
            DockHint::Center => "scene",
            DockHint::Bottom | DockHint::Float => "console",
        };
        let mut leaves = self.leaves_mut();
        let pos = leaves.iter().position(|l| l.panels.iter().any(|p| p == wanted)).unwrap_or(0);
        if let Some(leaf) = leaves.get_mut(pos) {
            leaf.panels.push(id.to_owned());
            leaf.active = leaf.panels.len() - 1;
        }
    }

    pub fn node_at_mut(&mut self, path: &[usize]) -> Option<&mut LayoutNode> {
        match path.split_first() {
            None => Some(self),
            Some((i, rest)) => self.children.get_mut(*i)?.node_at_mut(rest),
        }
    }

    pub fn panel_ids(&self) -> Vec<String> {
        let mut v = self.panels.clone();
        for c in &self.children {
            v.extend(c.panel_ids());
        }
        v
    }

    /// Move `panel` (from wherever it is, or new) into the group at `target`: as a tab, or by
    /// splitting that group on one side. Groups left empty are removed.
    pub fn dock(&mut self, panel: &str, target: &[usize], zone: DropZone) {
        const MOVING: &str = "\u{1}moving";
        {
            let Some(t) = self.node_at_mut(target) else { return };
            if !t.is_leaf() {
                return;
            }
            match zone {
                DropZone::Center => t.panels.push(MOVING.into()),
                side => {
                    let old = LayoutNode { direction: None, percent: Some(0.5), children: Vec::new(), panels: std::mem::take(&mut t.panels), active: t.active };
                    let new = LayoutNode { direction: None, percent: Some(0.5), children: Vec::new(), panels: vec![MOVING.into()], active: 0 };
                    let row = matches!(side, DropZone::Left | DropZone::Right);
                    let new_first = matches!(side, DropZone::Left | DropZone::Top);
                    t.direction = Some(if row { "row" } else { "column" }.into());
                    t.children = if new_first { vec![new, old] } else { vec![old, new] };
                    t.active = 0;
                }
            }
        }
        self.remove_panel(panel);
        for leaf in self.leaves_mut() {
            if let Some(i) = leaf.panels.iter().position(|p| p == MOVING) {
                leaf.panels[i] = panel.to_owned();
                leaf.active = i;
            }
        }
        self.prune();
    }

    pub fn remove_panel(&mut self, id: &str) {
        for leaf in self.leaves_mut() {
            if let Some(i) = leaf.panels.iter().position(|p| p == id) {
                leaf.panels.remove(i);
                if leaf.active >= i && leaf.active > 0 {
                    leaf.active -= 1;
                }
            }
        }
    }

    /// Drop empty groups and fold containers left with a single child.
    pub fn prune(&mut self) {
        for c in &mut self.children {
            c.prune();
        }
        self.children.retain(|c| !(c.is_leaf() && c.panels.is_empty()));
        if self.children.len() == 1 {
            let mut only = self.children.pop().expect("one child");
            only.percent = self.percent;
            *self = only;
        }
        if !self.panels.is_empty() {
            self.active = self.active.min(self.panels.len() - 1);
        }
    }

    pub fn close(&mut self, id: &str) {
        self.remove_panel(id);
        self.prune();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(p: &[&str]) -> LayoutNode {
        LayoutNode { direction: None, percent: None, children: vec![], panels: p.iter().map(|s| s.to_string()).collect(), active: 0 }
    }

    #[test]
    fn dock_as_tab_split_and_prune() {
        let mut root = LayoutNode { direction: Some("row".into()), percent: None, children: vec![leaf(&["hierarchy"]), leaf(&["scene", "console"])], panels: vec![], active: 0 };
        // Hierarchy joins the scene group: its old group disappears and the row folds away.
        root.dock("hierarchy", &[1], DropZone::Center);
        assert_eq!(root.panels, vec!["scene", "console", "hierarchy"]);
        assert!(root.children.is_empty());
        // Split the console off to the right.
        root.dock("console", &[], DropZone::Right);
        assert_eq!(root.direction.as_deref(), Some("row"));
        assert_eq!(root.children[0].panels, vec!["scene", "hierarchy"]);
        assert_eq!(root.children[1].panels, vec!["console"]);
        root.close("console");
        assert!(root.children.is_empty());
        assert_eq!(root.panel_ids(), vec!["scene", "hierarchy"]);
    }
}

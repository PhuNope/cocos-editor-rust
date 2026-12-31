//! Keyboard shortcuts as data: defaults come from extensions, the user can rebind or unbind
//! any of them (Shortcuts window); overrides are saved separately so defaults can change.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct KeyBinding {
    pub message: String,
    #[serde(default)]
    pub args: Json,
    /// `ctrl+shift+z`; empty means unbound.
    pub key: String,
    /// Panel ids the binding is limited to (`hierarchy|scene`); none = everywhere.
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub owner: String,
}

impl KeyBinding {
    /// Stable identity of a default binding (message + args + its default key).
    pub fn id(&self) -> String {
        format!("{}|{}|{}", self.message, self.args, self.key)
    }

    fn scopes(&self) -> Option<Vec<&str>> {
        self.when.as_deref().map(|w| w.split('|').map(str::trim).collect())
    }

    /// Two bindings clash when they use the same key in overlapping places.
    pub fn clashes_with(&self, o: &KeyBinding) -> bool {
        if self.key.is_empty() || !self.key.eq_ignore_ascii_case(&o.key) || (self.message == o.message && self.args == o.args) {
            return false;
        }
        match (self.scopes(), o.scopes()) {
            (Some(a), Some(b)) => a.iter().any(|x| b.contains(x)),
            _ => true,
        }
    }
}

#[derive(Default, Clone)]
pub struct Keymap {
    defaults: Vec<KeyBinding>,
    /// Default binding id -> user key ("" unbinds).
    overrides: BTreeMap<String, String>,
}

impl Keymap {
    pub fn add_default(&mut self, b: KeyBinding) {
        self.defaults.push(b);
    }

    pub(crate) fn remove_owner(&mut self,owner:&str){self.defaults.retain(|b|b.owner!=owner);}

    /// Effective bindings, each with its default id.
    pub fn bindings(&self) -> Vec<(String, KeyBinding)> {
        self.defaults
            .iter()
            .map(|d| {
                let mut b = d.clone();
                if let Some(k) = self.overrides.get(&d.id()) {
                    b.key = k.clone();
                }
                (d.id(), b)
            })
            .collect()
    }

    pub fn default_key(&self, id: &str) -> Option<&str> {
        self.defaults.iter().find(|d| d.id() == id).map(|d| d.key.as_str())
    }

    pub fn is_overridden(&self, id: &str) -> bool {
        self.overrides.contains_key(id)
    }

    pub fn set(&mut self, id: &str, key: &str) {
        if self.default_key(id) == Some(key) {
            self.overrides.remove(id);
        } else {
            self.overrides.insert(id.to_owned(), key.to_owned());
        }
    }

    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    /// First key bound to a message (for menu hints).
    pub fn key_for(&self, message: &str, args: &Json) -> Option<String> {
        self.bindings()
            .into_iter()
            .map(|(_, b)| b)
            .find(|b| b.message == message && (b.args.is_null() || &b.args == args) && !b.key.is_empty())
            .map(|b| b.key)
    }

    /// Ids of bindings that clash with another binding.
    pub fn conflicts(&self) -> Vec<String> {
        let all = self.bindings();
        all.iter().filter(|(_, a)| all.iter().any(|(_, b)| a.clashes_with(b))).map(|(id, _)| id.clone()).collect()
    }

    pub fn overrides_json(&self) -> Json {
        serde_json::to_value(&self.overrides).unwrap_or_default()
    }

    pub fn load_overrides(&mut self, j: &Json) {
        if let Ok(m) = serde_json::from_value::<BTreeMap<String, String>>(j.clone()) {
            self.overrides = m;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(m: &str, k: &str, w: Option<&str>) -> KeyBinding {
        KeyBinding { message: m.into(), args: Json::Null, key: k.into(), when: w.map(Into::into), owner: String::new() }
    }

    #[test]
    fn rebind_and_conflicts() {
        let mut km = Keymap::default();
        km.add_default(b("undo", "ctrl+z", None));
        km.add_default(b("copy-node", "ctrl+c", Some("hierarchy")));
        km.add_default(b("copy-asset", "ctrl+c", Some("assets")));
        assert!(km.conflicts().is_empty(), "different panels don't clash");
        let id = km.bindings()[2].0.clone();
        km.set(&id, "ctrl+z");
        assert_eq!(km.conflicts().len(), 2);
        assert_eq!(km.key_for("copy-asset", &Json::Null).as_deref(), Some("ctrl+z"));
        km.reset(&id);
        assert!(km.conflicts().is_empty());
    }
}

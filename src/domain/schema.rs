//! Data-driven component descriptions. Every component type (built-in or from an extension)
//! is declared in JSON with the same metadata the original's property dumps carry:
//! display name, tooltip, min/max/step, slider, unit, enum list, group, order, visibility,
//! read-only and a custom `ui` drawer id.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::value::{Value, ValueKind};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EnumItem {
    pub name: String,
    pub value: i64,
}

/// `visible_if` / `enabled_if`: a property is shown only when another property matches.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Condition {
    pub property: String,
    #[serde(default)]
    pub equals: Option<Json>,
    #[serde(default)]
    pub not_equals: Option<Json>,
}

impl Condition {
    pub fn holds(&self, value: Option<&Value>) -> bool {
        let v = value.map(Value::to_json).unwrap_or(Json::Null);
        let eq = |a: &Json, b: &Json| match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-9,
            _ => a == b,
        };
        if let Some(e) = &self.equals {
            return eq(&v, e);
        }
        if let Some(n) = &self.not_equals {
            return !eq(&v, n);
        }
        true
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PropertySchema {
    pub name: String,
    pub kind: ValueKind,
    #[serde(default)]
    pub default: Option<Json>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
    #[serde(default)]
    pub slide: bool,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub multiline: bool,
    #[serde(default)]
    pub enum_list: Vec<EnumItem>,
    /// For asset references: the asset type accepted (`texture`, `prefab`...).
    #[serde(default)]
    pub asset_type: Option<String>,
    /// For arrays: the kind of each element.
    #[serde(default)]
    pub element_kind: Option<ValueKind>,
    #[serde(default)]
    pub readonly: bool,
    #[serde(default)]
    pub visible_if: Option<Condition>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub display_order: i32,
    /// Id of a custom property drawer registered by an extension (like the original's `ui`).
    #[serde(default)]
    pub ui: Option<String>,
    /// For `object` values (or arrays of them): the serializable class.
    #[serde(default)]
    pub object_type: Option<String>,
    /// Bold title drawn above the field (Unity [Header], TS `@header`).
    #[serde(default)]
    pub header: Option<String>,
    /// Empty space above the field in points (Unity [Space], TS `@space`).
    #[serde(default)]
    pub space: Option<f32>,
    /// Saved but never shown in the Inspector (Unity [HideInInspector]).
    #[serde(default)]
    pub hidden: bool,
    /// For node fields typed as a component class (`player: Player`): the class the node must have.
    #[serde(default)]
    pub component_type: Option<String>,
}

impl PropertySchema {
    pub fn label(&self) -> String {
        self.display_name.clone().unwrap_or_else(|| humanize(&self.name))
    }

    pub fn default_value(&self) -> Value {
        match &self.default {
            Some(j) if self.kind == ValueKind::Array => {
                let ek = self.element_kind.unwrap_or(ValueKind::Float);
                let items = j.as_array().map(|a| a.iter().map(|x| Value::from_json(ek, x)).collect());
                Value::Array(items.unwrap_or_default())
            }
            Some(j) => Value::from_json(self.kind, j),
            None => match (self.kind, self.enum_list.first()) {
                (ValueKind::Enum, Some(first)) => Value::Enum(first.value),
                (ValueKind::Object, _) => Value::Object { type_id: self.object_type.clone().unwrap_or_default(), fields: Default::default() },
                (k, _) => Value::zero(k),
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ComponentSchema {
    /// Registered class name, e.g. `cc.Sprite` or `game.Enemy`.
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    /// Path in the "Add Component" menu, e.g. `2D` or `UI/Render`.
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub disallow_multiple: bool,
    #[serde(default)]
    pub properties: Vec<PropertySchema>,
    /// Extension that declared it (filled in by the loader), or `script:<url>` for a TypeScript class.
    #[serde(default)]
    pub source: String,
    /// A ScriptableObject type (a data asset, like Unity's): created in the Assets panel,
    /// never added to nodes.
    #[serde(default)]
    pub scriptable: bool,
    /// A plain serializable class (TS `implements ISerializable`): only used as a nested field.
    #[serde(default)]
    pub serializable: bool,
    /// Interfaces the class implements (from TypeScript `implements`).
    #[serde(default)]
    pub implements: Vec<String>,
    /// The TypeScript class name (`class Player`), when it differs from the ccclass id.
    #[serde(default)]
    pub script_class: Option<String>,
}

impl ComponentSchema {
    pub fn label(&self) -> String {
        self.display_name.clone().unwrap_or_else(|| self.id.rsplit('.').next().unwrap_or(&self.id).to_owned())
    }

    pub fn property(&self, name: &str) -> Option<&PropertySchema> {
        self.properties.iter().find(|p| p.name == name)
    }

    pub fn default_props(&self) -> BTreeMap<String, Value> {
        self.properties.iter().map(|p| (p.name.clone(), p.default_value())).collect()
    }

    /// Properties ordered for display: by group (ungrouped first), then display order, then declaration.
    pub fn ordered_properties(&self) -> Vec<&PropertySchema> {
        let mut v: Vec<(usize, &PropertySchema)> = self.properties.iter().enumerate().collect();
        v.sort_by_key(|(i, p)| (p.group.is_some(), p.group.clone(), p.display_order, *i));
        v.into_iter().map(|(_, p)| p).collect()
    }
}

/// All known component types. Open for extension: extensions register more at start-up.
#[derive(Default, Clone)]
pub struct SchemaRegistry {
    map: BTreeMap<String, ComponentSchema>,
}

impl SchemaRegistry {
    /// Registers a schema. A later registration with the same id overrides the earlier one
    /// (that's how an extension can re-describe a built-in component).
    pub fn register(&mut self, schema: ComponentSchema) -> Option<ComponentSchema> {
        self.map.insert(schema.id.clone(), schema)
    }

    pub fn get(&self, id: &str) -> Option<&ComponentSchema> {
        self.map.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &ComponentSchema> {
        self.map.values()
    }

    /// Component types (what "Add Component" offers).
    pub fn components(&self) -> impl Iterator<Item = &ComponentSchema> {
        self.map.values().filter(|s| !s.scriptable && !s.serializable)
    }

    /// ScriptableObject types (what "Create > ScriptableObject" offers).
    pub fn scriptables(&self) -> impl Iterator<Item = &ComponentSchema> {
        self.map.values().filter(|s| s.scriptable)
    }

    /// Drop every schema whose source matches (used to re-import scripts).
    pub fn remove_where(&mut self, pred: impl Fn(&ComponentSchema) -> bool) {
        self.map.retain(|_, s| !pred(s));
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// What a class-typed field (`@property({ type: Foo })`) refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassRef {
    /// A nested object stored inline (Unity `[Serializable]`).
    Serializable,
    /// A data asset (ScriptableObject).
    Scriptable,
    /// A component (or interface) on another node: stored as a node reference.
    Component,
}

/// Rewrite a field whose type is a class name (`asset_type: "so:Foo"`) once all classes are known.
pub fn link_class_reference(p: &mut PropertySchema, lookup: impl Fn(&str) -> Option<ClassRef>) {
    let Some(target) = p.asset_type.as_deref().and_then(|t| t.strip_prefix("so:")).map(str::to_owned) else { return };
    let is_array = p.kind == ValueKind::Array;
    let set_kind = |p: &mut PropertySchema, k: ValueKind| {
        if is_array {
            p.element_kind = Some(k);
        } else {
            p.kind = k;
        }
    };
    match lookup(&target) {
        Some(ClassRef::Serializable) => {
            set_kind(p, ValueKind::Object);
            p.object_type = Some(target);
            p.asset_type = None;
        }
        Some(ClassRef::Component) => {
            set_kind(p, ValueKind::Node);
            p.asset_type = None;
            p.component_type = Some(target.clone());
            if p.tooltip.is_none() {
                p.tooltip = Some(format!("A node with a {target} component"));
            }
        }
        Some(ClassRef::Scriptable) | None => {}
    }
}

/// `maxHealth` -> `Max Health`, `max_health` -> `Max Health`.
pub fn humanize(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for (i, ch) in name.trim_start_matches('_').chars().enumerate() {
        if ch == '_' || ch == '-' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        if i == 0 || out.ends_with(' ') {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }
        prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanize_names() {
        assert_eq!(humanize("maxHealth"), "Max Health");
        assert_eq!(humanize("_size_mode"), "Size Mode");
    }

    #[test]
    fn condition_numbers() {
        let c = Condition { property: "type".into(), equals: Some(Json::from(1)), not_equals: None };
        assert!(c.holds(Some(&Value::Enum(1))));
        assert!(!c.holds(Some(&Value::Enum(2))));
    }
}

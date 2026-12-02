//! Data-driven behaviour: an extension's manifest can answer a message with a list of
//! actions instead of code, e.g.
//! `"messages": { "enemy.heal": [ { "action": "set-property", "component": "game.Enemy",
//!   "property": "hp", "value": 100 }, { "action": "log", "text": "Healed {selection.name}" } ] }`.
//! Edits made by one action list become a single undo step.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::commands::{Batch, Command, NodeField, SetNodeField, SetProperty};
use super::console::LogLevel;
use super::context::{EditorContext, UiRequest};
use crate::domain::{Value, ValueKind, Vec3};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Action {
    /// Write a line in the console. Text may use `{store.x}`, `{selection.name}`...
    Log {
        #[serde(default)]
        level: Option<String>,
        text: String,
    },
    /// Set a component property on every selected node that has the component.
    SetProperty { component: String, property: String, value: Json },
    /// Add `amount` to a numeric component property on the selection (clamped by the schema).
    AddProperty { component: String, property: String, amount: f64 },
    /// Set a node field (`name`, `active`, `position`, `rotation`, `scale`) on the selection.
    SetNode { field: String, value: Json },
    CreateNode { template: String },
    AddComponent {
        #[serde(rename = "type")]
        type_id: String,
    },
    SetStore { key: String, value: Json },
    AddStore { key: String, amount: f64 },
    ToggleStore { key: String },
    /// Post another message (chaining).
    Post {
        message: String,
        #[serde(default)]
        args: Json,
    },
    OpenPanel { panel: String },
}

pub fn run(ctx: &mut EditorContext, label: &str, actions: &[Action]) {
    let mut edits: Vec<Box<dyn Command>> = Vec::new();
    for a in actions {
        match a {
            Action::Log { level, text } => {
                let t = ctx.interpolate(text);
                ctx.console.push(LogLevel::parse(level.as_deref().unwrap_or("log")), label, t);
            }
            Action::SetProperty { component, property, value } => {
                for (n, c, kind) in targets(ctx, component, property) {
                    edits.push(Box::new(SetProperty::new(n, c, property, Value::from_json(kind, value))));
                }
            }
            Action::AddProperty { component, property, amount } => {
                let schema = ctx.schemas.get(component).and_then(|s| s.property(property)).cloned();
                for (n, c, kind) in targets(ctx, component, property) {
                    let cur = ctx
                        .scene
                        .node(n)
                        .and_then(|x| x.component_by_id(c))
                        .and_then(|x| x.get(property))
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0);
                    let mut v = cur + amount;
                    if let Some(s) = &schema {
                        v = v.clamp(s.min.unwrap_or(f64::MIN), s.max.unwrap_or(f64::MAX));
                    }
                    let val = if kind == ValueKind::Int { Value::Int(v.round() as i64) } else { Value::Float(v) };
                    edits.push(Box::new(SetProperty::new(n, c, property, val)));
                }
            }
            Action::SetNode { field, value } => {
                for n in ctx.selection.nodes().to_vec() {
                    let v3 = || match Value::from_json(ValueKind::Vec3, value) {
                        Value::Vec3(v) => v,
                        _ => Vec3::ZERO,
                    };
                    let f = match field.as_str() {
                        "name" => NodeField::Name(value.as_str().unwrap_or_default().to_owned()),
                        "active" => NodeField::Active(value.as_bool().unwrap_or(true)),
                        "position" => NodeField::Position(v3()),
                        "rotation" => NodeField::Rotation(v3()),
                        "scale" => NodeField::Scale(v3()),
                        other => {
                            ctx.console.warn(format!("{label}: unknown node field '{other}'"));
                            continue;
                        }
                    };
                    edits.push(Box::new(SetNodeField::new(n, f)));
                }
            }
            Action::CreateNode { template } => {
                ctx.create_from_template(template, None);
            }
            Action::AddComponent { type_id } => {
                for n in ctx.selection.nodes().to_vec() {
                    ctx.add_component(n, type_id);
                }
            }
            Action::SetStore { key, value } => ctx.store_set(key, value.clone()),
            Action::AddStore { key, amount } => {
                let v = ctx.store_get(key).as_f64().unwrap_or(0.0) + amount;
                ctx.store_set(key, Json::from(v));
            }
            Action::ToggleStore { key } => {
                let v = !ctx.store_get(key).as_bool().unwrap_or(false);
                ctx.store_set(key, Json::from(v));
            }
            Action::Post { message, args } => ctx.post(message, args.clone()),
            Action::OpenPanel { panel } => ctx.ui_requests.push(UiRequest::OpenPanel(panel.clone())),
        }
    }
    if !edits.is_empty() {
        ctx.execute(Box::new(Batch::new(label, edits)));
    }
}

/// (node, component, property kind) for every selected node carrying `component`.
fn targets(ctx: &EditorContext, component: &str, property: &str) -> Vec<(crate::domain::NodeId, crate::domain::ComponentId, ValueKind)> {
    let kind = ctx.schemas.get(component).and_then(|s| s.property(property)).map(|p| p.kind).unwrap_or(ValueKind::Float);
    ctx.selection
        .nodes()
        .iter()
        .filter_map(|n| ctx.scene.node(*n))
        .filter_map(|n| n.component(component).map(|c| (n.id, c.id, kind)))
        .collect()
}

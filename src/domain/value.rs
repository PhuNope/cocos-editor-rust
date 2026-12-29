//! Dynamic property values. Components are data: a type id plus a map of these values,
//! described by a [`crate::domain::schema::PropertySchema`].

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::math::{Color, Vec2, Vec3};
use super::scene::NodeId;

/// The kind of value a property holds. Drives which property drawer the inspector uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueKind {
    Bool,
    Int,
    Float,
    String,
    Vec2,
    Vec3,
    Color,
    Enum,
    Asset,
    Node,
    Array,
    /// A nested serializable object (a TS class implementing `ISerializable`).
    Object,
}

impl ValueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ValueKind::Bool => "bool",
            ValueKind::Int => "int",
            ValueKind::Float => "float",
            ValueKind::String => "string",
            ValueKind::Vec2 => "vec2",
            ValueKind::Vec3 => "vec3",
            ValueKind::Color => "color",
            ValueKind::Enum => "enum",
            ValueKind::Asset => "asset",
            ValueKind::Node => "node",
            ValueKind::Array => "array",
            ValueKind::Object => "object",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "lowercase")]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Vec2(Vec2),
    Vec3(Vec3),
    Color(Color),
    Enum(i64),
    /// Reference to an asset by its uuid.
    Asset(Option<String>),
    /// Reference to another node in the same scene.
    Node(Option<NodeId>),
    Array(Vec<Value>),
    /// Nested serializable object: its class name and field values.
    Object { type_id: String, fields: std::collections::BTreeMap<String, Value> },
}

impl Value {
    /// Typed references include Node and component-owner references, nested
    /// through arrays and serializable objects, never arbitrary integers/strings.
    pub fn map_node_references(&mut self,map:&mut impl FnMut(NodeId)->Option<NodeId>){
        match self{
            Self::Node(id)=>{if let Some(old)=*id{*id=map(old);}},
            Self::Array(items)=>for value in items{value.map_node_references(map);},
            Self::Object{fields,..}=>for value in fields.values_mut(){value.map_node_references(map);},
            _=>{}
        }
    }
    pub fn references_node(&self,id:NodeId)->bool{
        match self{
            Self::Node(other)=>*other==Some(id),
            Self::Array(items)=>items.iter().any(|value|value.references_node(id)),
            Self::Object{fields,..}=>fields.values().any(|value|value.references_node(id)),
            _=>false,
        }
    }

    /// The zero value for a kind.
    pub fn zero(kind: ValueKind) -> Value {
        match kind {
            ValueKind::Bool => Value::Bool(false),
            ValueKind::Int => Value::Int(0),
            ValueKind::Float => Value::Float(0.0),
            ValueKind::String => Value::String(String::new()),
            ValueKind::Vec2 => Value::Vec2(Vec2::default()),
            ValueKind::Vec3 => Value::Vec3(Vec3::default()),
            ValueKind::Color => Value::Color(Color::WHITE),
            ValueKind::Enum => Value::Enum(0),
            ValueKind::Asset => Value::Asset(None),
            ValueKind::Node => Value::Node(None),
            ValueKind::Array => Value::Array(Vec::new()),
            ValueKind::Object => Value::Object { type_id: String::new(), fields: Default::default() },
        }
    }

    /// Convert plain JSON (as written in data files) into a typed value.
    /// Unknown shapes fall back to the kind's zero value, so bad data never panics.
    pub fn from_json(kind: ValueKind, j: &Json) -> Value {
        let num = |k: &str| j.get(k).and_then(Json::as_f64).unwrap_or(0.0);
        let arr = |i: usize| j.as_array().and_then(|a| a.get(i)).and_then(Json::as_f64);
        match kind {
            ValueKind::Bool => Value::Bool(j.as_bool().unwrap_or(false)),
            ValueKind::Int => Value::Int(j.as_i64().unwrap_or(j.as_f64().unwrap_or(0.0) as i64)),
            ValueKind::Float => Value::Float(j.as_f64().unwrap_or(0.0)),
            ValueKind::String => Value::String(j.as_str().unwrap_or_default().to_owned()),
            ValueKind::Vec2 => match arr(0) {
                Some(x) => Value::Vec2(Vec2::new(x, arr(1).unwrap_or(0.0))),
                None => Value::Vec2(Vec2::new(num("x"), num("y"))),
            },
            ValueKind::Vec3 => match arr(0) {
                Some(x) => Value::Vec3(Vec3::new(x, arr(1).unwrap_or(0.0), arr(2).unwrap_or(0.0))),
                None => Value::Vec3(Vec3::new(num("x"), num("y"), num("z"))),
            },
            ValueKind::Color => {
                if let Some(a) = j.as_array() {
                    let v: Vec<u8> = a.iter().map(|x| x.as_u64().unwrap_or(255).min(255) as u8).collect();
                    Value::Color(Color::from_slice(&v))
                } else if let Some(s) = j.as_str() {
                    Value::Color(parse_hex(s).unwrap_or(Color::WHITE))
                } else {
                    Value::Color(Color::WHITE)
                }
            }
            ValueKind::Enum => Value::Enum(j.as_i64().unwrap_or(0)),
            ValueKind::Asset => Value::Asset(j.as_str().map(str::to_owned)),
            ValueKind::Node => Value::Node(None),
            ValueKind::Array => Value::Array(Vec::new()),
            ValueKind::Object => Value::zero(ValueKind::Object),
        }
    }

    /// Loose JSON view, used by data-driven conditions (`visible_if`) and message arguments.
    pub fn to_json(&self) -> Json {
        match self {
            Value::Null => Json::Null,
            Value::Bool(b) => Json::Bool(*b),
            Value::Int(i) | Value::Enum(i) => Json::from(*i),
            Value::Float(f) => Json::from(*f),
            Value::String(s) => Json::from(s.clone()),
            Value::Vec2(v) => serde_json::json!([v.x, v.y]),
            Value::Vec3(v) => serde_json::json!([v.x, v.y, v.z]),
            Value::Color(c) => serde_json::json!([c.r, c.g, c.b, c.a]),
            Value::Asset(a) => a.clone().map(Json::from).unwrap_or(Json::Null),
            Value::Node(n) => n.map(|n| Json::from(n.0)).unwrap_or(Json::Null),
            Value::Array(a) => Json::Array(a.iter().map(Value::to_json).collect()),
            Value::Object { fields, .. } => Json::Object(fields.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) | Value::Enum(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<Color> {
        match self {
            Value::Color(c) => Some(*c),
            _ => None,
        }
    }

    pub fn as_vec2(&self) -> Option<Vec2> {
        match self {
            Value::Vec2(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim_start_matches('#');
    let h = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some(Color::rgba(h(0)?, h(2)?, h(4)?, 255)),
        8 => Some(Color::rgba(h(0)?, h(2)?, h(4)?, h(6)?)),
        _ => None,
    }
}

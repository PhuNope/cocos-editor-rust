//! Typed semantic-index v3 contract. No filesystem, compiler or UI dependencies.
use serde::{Deserialize,Serialize};
use super::signals::{serializable_event as ev,callable_catalog::{CallableCatalog,Wire as CallableWire}};
use std::collections::{BTreeMap, BTreeSet};

pub const METADATA_VERSION: u32 = 3;
pub const TYPESCRIPT_VERSION: &str = "5.8.3";
const MAX_CLASSES: usize = 10_000;
const MAX_FIELDS: usize = 4_096;
const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize,Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClassCategory { Plain, Scriptable, Component, Node, Asset }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize,Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExternalKind { Asset, Scriptable, Node, Component }

#[derive(Clone, Debug, PartialEq, Deserialize,Serialize)]
#[serde(untagged)]
pub enum LiteralKey { String(String), Number(f64) }

/// The same recursive vocabulary is used for values and collection keys.
/// Validation enforces the narrower key grammar at each position.
#[derive(Clone, Debug, PartialEq, Deserialize,Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum SemanticSchema {
    Boolean { #[serde(default)] nullable: bool },
    Number { #[serde(default)] nullable: bool },
    String { #[serde(default)] nullable: bool },
    Array { element: Box<SemanticSchema>, #[serde(default)] nullable: bool },
    ManagedReference {
        #[serde(default)] class_id: Option<String>,
        #[serde(default)] interface_id: Option<String>,
        #[serde(default)] nullable: bool,
    },
    ExternalReference {
        reference_kind: ExternalKind,
        class_id: String,
        #[serde(default)] nullable: bool,
    },
    Object { class_id: String, #[serde(default)] nullable: bool },
    Record {
        key: Box<SemanticSchema>,
        value: Box<SemanticSchema>,
        partial: bool,
        #[serde(default)] nullable: bool,
    },
    Map {
        key: Box<SemanticSchema>,
        value: Box<SemanticSchema>,
        #[serde(default)] nullable: bool,
    },
    LiteralKeys { values: Vec<LiteralKey> },
    Event { declaration:ev::Declaration, #[serde(default)] nullable:bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceConstraint<'a> { Class(&'a str), Interface(&'a str) }

impl SemanticSchema {
    pub fn constraint(&self) -> Option<ReferenceConstraint<'_>> {
        match self {
            Self::ManagedReference { class_id: Some(id), interface_id: None, .. } =>
                Some(ReferenceConstraint::Class(id)),
            Self::ManagedReference { class_id: None, interface_id: Some(id), .. } =>
                Some(ReferenceConstraint::Interface(id)),
            _ => None,
        }
    }
    fn nullable(&self) -> bool {
        match self {
            Self::Boolean { nullable } | Self::Number { nullable } | Self::String { nullable }
            | Self::Array { nullable, .. } | Self::ManagedReference { nullable, .. }
            | Self::ExternalReference { nullable, .. } | Self::Object { nullable, .. }
            | Self::Record { nullable, .. } | Self::Map { nullable, .. } | Self::Event { nullable,.. } => *nullable,
            Self::LiteralKeys { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticField {
    pub name: String,
    pub schema: SemanticSchema,
}

#[derive(Clone, Debug, PartialEq, Deserialize,Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticClass {
    pub class_id: String,
    pub name: Option<String>,
    pub file: String,
    #[serde(rename = "abstract")]
    pub is_abstract: bool,
    pub category: ClassCategory,
    pub serializable: bool,
    pub managed_eligible: bool,
    pub base_class_ids: Vec<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<SemanticField>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticInterface {
    pub id: String,
    pub key: String,
    pub name: String,
}

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct EventOverlay {pub file:String,pub source_sha256:String,pub source:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRegistrySource {pub file:String,pub source:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventArtifacts {pub catalog:CallableWire,pub overlays:Vec<EventOverlay>,pub registry:EventRegistrySource}
/// Unvalidated wire DTO. Consumers should use SemanticIndex::try_from instead.
#[derive(Clone, Debug, Deserialize,Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticDocument {
    pub version: u32,
    pub typescript: String,
    #[serde(default)]
    pub binding_ready: bool,
    #[serde(deserialize_with="managed_document::unique_map")]
    pub ids: BTreeMap<String, String>,
    pub interfaces: Vec<SemanticInterface>,
    pub classes: Vec<SemanticClass>,
    pub warnings: Vec<String>,
    #[serde(default)] pub event_artifacts:Option<EventArtifacts>,
}

#[derive(Clone, Debug)]
pub struct SemanticIndex {
    binding_ready: bool,
    classes: BTreeMap<String, SemanticClass>,
    interfaces: BTreeMap<String, SemanticInterface>,
    warnings: Vec<String>,
    event_artifacts:Option<EventArtifacts>,
    event_catalog:Option<CallableCatalog>,
}

fn error(path: &str, message: &str) -> String { format!("{path}: {message}") }
fn safe_name(s: &str) -> bool {
    !s.is_empty() && s.encode_utf16().count()<=managed_document::MAX_KEY_UNITS && !s.chars().any(char::is_control)
        && !matches!(s, "__proto__" | "constructor" | "prototype")
}
fn valid_file(s: &str) -> bool {
    !s.is_empty() && !s.contains(['\\', ':']) && !s.chars().any(char::is_control)
        && s.split('/').all(|p| !matches!(p, "" | "." | ".."))
}
fn valid_interface_id(s: &str) -> bool {
    let Some(uuid) = s.strip_prefix("if_") else { return false };
    uuid.len() == 36 && uuid.bytes().enumerate().all(|(i, b)| {
        if matches!(i, 8 | 13 | 18 | 23) { b == b'-' }
        else { b.is_ascii_digit() || (b'a'..=b'f').contains(&b) }
    })
}
fn unique(values: &[String]) -> bool {
    values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Position { Value, RecordKey, MapKey }

impl TryFrom<SemanticDocument> for SemanticIndex {
    type Error = String;
    fn try_from(doc: SemanticDocument) -> Result<Self, Self::Error> {
        if doc.version != METADATA_VERSION || doc.typescript != TYPESCRIPT_VERSION {
            return Err(error("metadata", "unsupported version or TypeScript compiler"));
        }
        if doc.classes.len() > MAX_CLASSES||doc.ids.len()>MAX_CLASSES||doc.interfaces.len()>MAX_CLASSES||doc.classes.iter().map(|c|c.fields.len()).sum::<usize>()>100_000 || (doc.binding_ready && !doc.warnings.is_empty()) {
            return Err(error("metadata", "class quota exceeded or binding-ready warnings"));
        }
        let mut seen_ids = BTreeSet::new();
        for (key, id) in &doc.ids {
            if key.is_empty() || !valid_interface_id(id) || !seen_ids.insert(id) {
                return Err(error(key, "invalid or duplicate persistent interface ID"));
            }
        }
        let mut interfaces = BTreeMap::new();
        for item in doc.interfaces {
            let valid_key = item.key.rsplit_once('#').is_some_and(|(file, name)|
                valid_file(file) && name == item.name && !name.is_empty());
            if !valid_key || doc.ids.get(&item.key) != Some(&item.id) {
                return Err(error(&item.key, "interface does not match persistent ID mapping"));
            }
            let id = item.id.clone();
            if interfaces.insert(id.clone(), item).is_some() {
                return Err(error(&id, "duplicate interface"));
            }
        }
        let mut classes = BTreeMap::new();
        for class in doc.classes {
            let id = class.class_id.clone();
            if crate::domain::signals::retired_admission::retired_type(&id){return Err(error(&id,"EV8 retired callback class identity; migrate to SerializableEvent"));}
            if !safe_name(&id) || !valid_file(&class.file) || class.fields.len() > MAX_FIELDS
                || (class.serializable && class.category != ClassCategory::Plain)
                || (class.managed_eligible && (!class.serializable || class.is_abstract
                    || class.category != ClassCategory::Plain))
                || !unique(&class.base_class_ids) || !unique(&class.interfaces) {
                return Err(error(&id, "invalid class metadata"));
            }
            let mut fields = BTreeSet::new();
            for field in &class.fields {
                if !managed_document::safe_field(&field.name) || !fields.insert(&field.name) {
                    return Err(error(&id, "unsafe or duplicate field"));
                }
            }
            use super::signals::event_authoring as ev4;
            if let Some(expected)=ev4::builtin_declarations(&id){
                if class.file!=ev4::BUILTIN_SOURCE||class.category!=ClassCategory::Component||class.is_abstract
                    ||class.serializable||class.managed_eligible||class.fields.len()!=expected.len()
                    ||class.base_class_ids!=ev4::builtin_bases(&id)||!class.interfaces.is_empty()
                    ||class.fields.iter().any(|f|!matches!(&f.schema,SemanticSchema::Event{declaration,nullable:false} if expected.get(&f.name)==Some(declaration))){
                    return Err(error(&id,"Invalid audited EV4 native event schema"));
                }
            }else if class.file==ev4::BUILTIN_SOURCE {return Err(error(&id,"Unknown EV4 native host"));}
            if classes.insert(id.clone(), class).is_some() {
                return Err(error(&id, "duplicate class"));
            }
        }
        let event_catalog=if let Some(a)=&doc.event_artifacts{
            if !doc.binding_ready||a.registry.file!="temp/generated/event-callables.ts"||a.registry.source.is_empty()||a.registry.source.len()>8*1024*1024||a.overlays.len()>4096{return Err("Invalid EV3 generated artifacts".into())}
            let mut files=BTreeSet::new();
            for o in &a.overlays{
                if !valid_file(&o.file)||!o.file.starts_with("assets/")||!o.file.ends_with(".ts")||o.file.ends_with(".d.ts")||o.source.len()>8*1024*1024||!files.insert(&o.file)||o.source_sha256.len()!=64||!o.source_sha256.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("Invalid captured EV3 overlay".into())}
            }
            Some(CallableCatalog::new(a.catalog.clone())?)
        }else{None};
        let index = Self { binding_ready: doc.binding_ready, classes, interfaces, warnings: doc.warnings,event_artifacts:doc.event_artifacts,event_catalog };
        for class in index.classes.values() {
            // The producer emits transitive registered base IDs. Check closure
            // as well as self-links; this also rejects cyclic inheritance.
            let bases: BTreeSet<_> = class.base_class_ids.iter().collect();
            for id in &class.base_class_ids {
                let Some(base) = index.classes.get(id) else { return Err(error(&class.class_id,"unknown base class")); };
                if id == &class.class_id || base.base_class_ids.iter().any(|ancestor| !bases.contains(ancestor)) {
                    return Err(error(&class.class_id,"invalid transitive base class relation"));
                }
            }
            for id in &class.interfaces {
                if !index.interfaces.contains_key(id) { return Err(error(&class.class_id,"unknown interface")); }
            }
            for field in &class.fields {
                index.validate_schema(&field.schema, Position::Value, 0, &format!("{}.{}", class.class_id, field.name))?;
            }
        }
        Ok(index)
    }
}

impl SemanticIndex {
    pub fn event_artifacts(&self)->Option<&EventArtifacts>{self.event_artifacts.as_ref()}
    pub fn event_catalog(&self)->Option<&CallableCatalog>{self.event_catalog.as_ref()}
    pub fn binding_ready(&self) -> bool { self.binding_ready }
    pub fn warnings(&self) -> &[String] { &self.warnings }
    pub fn class(&self, id: &str) -> Option<&SemanticClass> { self.classes.get(id) }
    pub fn interface(&self, id: &str) -> Option<&SemanticInterface> { self.interfaces.get(id) }
    pub fn classes(&self) -> impl Iterator<Item = &SemanticClass> { self.classes.values() }
    /// EV6 content-only ABI projection. Authored source overlays and executable
    /// registry are intentionally absent; the base player already owns them.
    pub fn content_metadata(&self)->SemanticDocument{
        SemanticDocument{version:METADATA_VERSION,typescript:TYPESCRIPT_VERSION.into(),binding_ready:self.binding_ready,
            ids:self.interfaces.values().map(|i|(i.key.clone(),i.id.clone())).collect(),
            interfaces:self.interfaces.values().cloned().collect(),classes:self.classes.values().cloned().collect(),
            warnings:self.warnings.clone(),event_artifacts:None}
    }
    pub fn from_content_metadata(mut doc:SemanticDocument,catalog:CallableWire)->Result<Self,String>{
        if doc.event_artifacts.is_some(){return Err("EV6 capability data cannot contain executable artifacts".into())}
        // Reuse strict existing class/schema/catalog validation; discard this
        // non-executable validation sentinel before returning capability index.
        doc.event_artifacts=Some(EventArtifacts{catalog,overlays:vec![],registry:EventRegistrySource{
            file:"temp/generated/event-callables.ts".into(),source:"// EV6 capability-only validation".into()}});
        let mut index=Self::try_from(doc)?;index.event_artifacts=None;Ok(index)
    }

    /// Discovery candidates only. Actual constructors and target availability
    /// must still be verified by the runtime registration pipeline.
    pub fn managed_candidates(&self, constraint: ReferenceConstraint<'_>) -> Vec<&SemanticClass> {
        self.classes.values().filter(|c| c.managed_eligible && match constraint {
            ReferenceConstraint::Class(id) => c.class_id == id || c.base_class_ids.iter().any(|b| b == id),
            ReferenceConstraint::Interface(id) => c.interfaces.iter().any(|i| i == id),
        }).collect()
    }

    fn validate_schema(&self, schema: &SemanticSchema, position: Position, depth: usize, path: &str) -> Result<(), String> {
        use SemanticSchema::*;
        if depth > MAX_DEPTH || (position != Position::Value && schema.nullable()) {
            return Err(error(path, "schema too deep or nullable key"));
        }
        let allowed = match position {
            Position::Value => !matches!(schema, LiteralKeys { .. }),
            Position::RecordKey => matches!(schema, String { .. } | Number { .. } | LiteralKeys { .. }),
            Position::MapKey => matches!(schema, String { .. } | Number { .. } | Boolean { .. }
                | LiteralKeys { .. } | ManagedReference { .. } | ExternalReference { .. }),
        };
        if !allowed { return Err(error(path, "unsupported schema at this position")); }
        match schema {
            Event{declaration,..}=>{
                ev::Document{declaration:declaration.clone(),bindings:vec![]}.checked().map_err(|e|error(path,&e))?;
            },
            Array { element, .. } => self.validate_schema(element, Position::Value, depth+1, path)?,
            Record { key, value, .. } | Map { key, value, .. } => {
                let mode = if matches!(schema, Record { .. }) { Position::RecordKey } else { Position::MapKey };
                self.validate_schema(key, mode, depth+1, &format!("{path}.key"))?;
                self.validate_schema(value, Position::Value, depth+1, &format!("{path}.value"))?;
            }
            ManagedReference { .. } => match schema.constraint() {
                Some(ReferenceConstraint::Class(id)) => {
                    let Some(class) = self.class(id) else { return Err(error(path,"unknown managed class")); };
                    if !class.serializable || (self.binding_ready && !class.is_abstract && !class.managed_eligible) {
                        return Err(error(path,"invalid managed class constraint"));
                    }
                }
                Some(ReferenceConstraint::Interface(id)) if self.interface(id).is_some() => {}
                _ => return Err(error(path,"invalid managed reference constraint")),
            },
            Object { class_id, .. } => {
                let Some(class) = self.class(class_id) else { return Err(error(path,"unknown inline class")); };
                if !class.serializable || class.is_abstract || (self.binding_ready && !class.managed_eligible) {
                    return Err(error(path,"invalid inline class"));
                }
            }
            ExternalReference { reference_kind, class_id, .. } => {
                // Builtin IDs come from the compiler allowlist. The native
                // resolver still owns actual runtime class/scope validation.
                let expected = match reference_kind {
                    ExternalKind::Asset => ClassCategory::Asset,
                    ExternalKind::Scriptable => ClassCategory::Scriptable,
                    ExternalKind::Node => ClassCategory::Node,
                    ExternalKind::Component => ClassCategory::Component,
                };
                let valid = self.class(class_id).map(|c| c.category == expected).unwrap_or_else(|| {
                    match reference_kind {
                        ExternalKind::Asset => matches!(class_id.as_str(), "cc.Asset" | "cc.SpriteFrame" | "cc.Prefab" | "cc.Texture2D" | "cc.AudioClip" | "cc.Material"),
                        ExternalKind::Node => class_id == "cc.Node",
                        ExternalKind::Component => class_id == "cc.Component",
                        ExternalKind::Scriptable => false,
                    }
                });
                if !valid { return Err(error(path,"unknown or incompatible external class")); }
            }
            LiteralKeys { values } => {
                if values.is_empty() || values.len() > MAX_CLASSES { return Err(error(path,"invalid literal key count")); }
                let mut strings = BTreeSet::new();
                let mut numbers = BTreeSet::new();
                for value in values {
                    let valid = match value {
                        LiteralKey::String(s) => (position != Position::RecordKey || safe_name(s)) && strings.insert(s),
                        LiteralKey::Number(n) => position == Position::MapKey && n.is_finite()
                            && (n.fract() != 0.0 || n.abs() <= 9_007_199_254_740_991.0)
                            && numbers.insert(if *n == 0.0 { 0 } else { n.to_bits() }),
                    };
                    if !valid { return Err(error(path,"invalid or duplicate literal key")); }
                }
            }
            Boolean { .. } | Number { .. } | String { .. } => {}
        }
        Ok(())
    }
}

/// S2/S3 detached typed managed-document wire model.
pub mod managed_document;

pub mod managed_authoring;
pub mod managed_prefab;
pub mod managed_delta;
pub mod managed_variant;
pub mod managed_migration;

//! Inspect authored data and offer explicit, reversible, lossless schema repairs.
//! No setter, schema reload, or default lookup writes a migration implicitly.
use super::{
    commands::{Batch, Command, SetOptionalProperty},
    complex_properties::{curve_keys, element_schema, gradient_keys},
    inspector_properties::validate_value,
    EditorContext, Selection,
};
use crate::domain::{scriptable::ScriptableAsset, ComponentId, ComponentSchema, NodeId, PropertySchema, Value, ValueKind};
use std::collections::{BTreeMap, BTreeSet};

const MAX_VALUES: usize = 4096;
const MAX_DEPTH: usize = 16;
const MAX_TARGETS: usize = 128;
type Props = BTreeMap<String, Value>;

#[derive(Clone, Debug, PartialEq)]
pub enum MigrationRequest {
    Component { nodes: Vec<NodeId>, type_id: String, nth: usize },
    Scriptable { url: String },
}

#[derive(Clone, Debug, PartialEq)]
struct Target {
    label: String,
    node: Option<(NodeId, ComponentId)>,
    props: Props,
}

#[derive(Clone, Debug, PartialEq)]
struct Source {
    url: String,
    uuid: String,
    raw: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationRow {
    target: usize,
    owner: String,
    property: String,
    before: Option<Value>,
    replacement: Option<Value>,
    messages: Vec<String>,
}

impl MigrationRow {
    pub fn owner(&self) -> &str { &self.owner }
    pub fn property(&self) -> &str { &self.property }
    pub fn before(&self) -> Option<&Value> { self.before.as_ref() }
    pub fn replacement(&self) -> Option<&Value> { self.replacement.as_ref() }
    pub fn messages(&self) -> &[String] { &self.messages }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationPreview {
    request: MigrationRequest,
    selection: Selection,
    epoch: u64,
    history: u64,
    type_id: String,
    schemas: Vec<ComponentSchema>,
    targets: Vec<Target>,
    source: Option<Source>,
    rows: Vec<MigrationRow>,
}

fn kind(value: &Value) -> Option<ValueKind> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(_) => ValueKind::Bool,
        Value::Int(_) => ValueKind::Int,
        Value::Float(_) => ValueKind::Float,
        Value::String(_) => ValueKind::String,
        Value::Vec2(_) => ValueKind::Vec2,
        Value::Vec3(_) => ValueKind::Vec3,
        Value::Color(_) => ValueKind::Color,
        Value::Enum(_) => ValueKind::Enum,
        Value::Asset(_) => ValueKind::Asset,
        Value::Node(_) => ValueKind::Node,
        Value::Array(_) => ValueKind::Array,
        Value::Object { .. } => ValueKind::Object,
    })
}

pub fn kind_matches(p: &PropertySchema, value: &Value) -> bool {
    kind(value)==Some(p.kind) || matches!(value,Value::Null) && matches!(p.kind,ValueKind::Asset|ValueKind::Node|ValueKind::Object)
}

pub fn kind_label(value: &Value) -> &'static str { kind(value).map_or("null", ValueKind::as_str) }

fn can_repair(p: &PropertySchema) -> bool {
    // Conditional fields are deliberately not migrated even when visible. A
    // simultaneous change of the controlling field could invalidate the repair.
    !p.hidden && !p.readonly && p.visible_if.is_none()
}

fn exact_conversion(p: &PropertySchema, value: &Value) -> Option<Value> {
    match (p.kind, value) {
        (ValueKind::Float, Value::Int(i)) => {
            let f = *i as f64;
            // i128 comparison avoids saturating i64 casts at 2^63.
            ((f as i128) == i128::from(*i)).then_some(Value::Float(f))
        }
        (ValueKind::Int, Value::Float(f)) if f.is_finite() && f.fract() == 0.0
            && !(*f==0.0 && f.is_sign_negative()) && *f >= i64::MIN as f64 && *f < 9_223_372_036_854_775_808.0 =>
            (f.abs()<=9_007_199_254_740_991.0).then_some(Value::Int(*f as i64)),
        (ValueKind::Enum, Value::Int(i)) if i.unsigned_abs()<=9_007_199_254_740_991 && p.enum_list.iter().any(|e| e.value == *i) =>
            Some(Value::Enum(*i)),
        _ => None,
    }
}

// Do not rely on Value::from_json's coercing fallback for migration defaults.
fn explicit_default(ctx: &EditorContext, p: &PropertySchema) -> Option<Value> {
    let raw = p.default.as_ref()?;
    let value = match p.kind {
        ValueKind::Bool => Value::Bool(raw.as_bool()?),
        ValueKind::String => Value::String(raw.as_str()?.into()),
        ValueKind::Int => Value::Int(raw.as_i64().filter(|i|i.unsigned_abs()<=9_007_199_254_740_991)?),
        ValueKind::Enum if !p.enum_list.is_empty() => Value::Enum(raw.as_i64().filter(|i|i.unsigned_abs()<=9_007_199_254_740_991)?),
        ValueKind::Float => {
            let f = raw.as_f64()?;
            if let Some(i) = raw.as_i64() {
                if f as i128 != i128::from(i) { return None; }
            } else if let Some(i) = raw.as_u64() {
                if f as i128 != i128::from(i) { return None; }
            }
            Value::Float(f)
        }
        _ => return None,
    };
    validate_value(ctx, p, &value).ok()?;
    Some(value)
}

struct Check {
    messages: Vec<String>,
    budget: usize,
    blocked: bool,
}
impl Check {
    fn new() -> Self { Self { messages: vec![], budget: MAX_VALUES, blocked: false } }
    fn note(&mut self, path: &str, message: &str) {
        if self.messages.len() < 128 { self.messages.push(format!("{path}: {message}")); }
        else if self.messages.len()==128 { self.messages.push("Additional diagnostics omitted (report limit); no repair offered".into()); self.blocked=true; }
    }
    fn reject(&mut self, path: &str, message: &str) { self.note(path, message); self.blocked = true; }
    fn value(&mut self, ctx: &EditorContext, p: &PropertySchema, old: &Value, path: &str, depth: usize, editable: bool) -> Value {
        if self.budget == 0 || depth > MAX_DEPTH {
            self.reject(path, "inspection limit reached; value preserved");
            return old.clone();
        }
        self.budget -= 1;
        let editable = editable && can_repair(p);
        // Explicit null is already legal in the runtime export for these
        // reference/record fields. Never turn it into a materialized default.
        if matches!(old,Value::Null)&&kind_matches(p,old){return old.clone();}
        if !kind_matches(p,old) {
            let message = format!("stored {} but schema expects {}", kind_label(old), p.kind.as_str());
            if editable {
                if let Some(new) = exact_conversion(p, old).filter(|v| validate_value(ctx, p, v).is_ok()) {
                    self.note(path, &format!("{message}; explicit conversion {} → {}",serde_json::to_string(old).unwrap_or_default(),serde_json::to_string(&new).unwrap_or_default()));
                    return new;
                }
            }
            self.reject(path, &format!("{message}; retained (no safe automatic conversion)"));
            return old.clone();
        }
        match old {
            Value::Array(items) => {
                if items.len() > super::complex_properties::MAX_ELEMENTS {
                    self.reject(path, "array too large for bounded inspection"); return old.clone();
                }
                let ep = match element_schema(p) {
                    Ok(ep) => ep,
                    Err(e) => { self.reject(path, &e); return old.clone(); }
                };
                let next = Value::Array(items.iter().enumerate().map(|(i,v)|
                    self.value(ctx,&ep,v,&format!("{path}[{i}]"),depth+1,editable)).collect());
                let special = match p.ui.as_deref() {
                    Some("curve") => curve_keys(&next).map(|_| ()),
                    Some("gradient") => gradient_keys(&next,p.object_type.as_deref().unwrap_or("")).map(|_| ()),
                    _ => Ok(()),
                };
                if let Err(e) = special { self.reject(path, &e); }
                next
            }
            Value::Object { type_id, fields } => {
                if fields.len() > super::complex_properties::MAX_ELEMENTS {
                    self.reject(path, "record too large for bounded inspection"); return old.clone();
                }
                let Some(s) = p.object_type.as_ref().filter(|ty| *ty==type_id)
                    .and_then(|ty| ctx.schemas.get(ty)).filter(|s| s.serializable) else {
                    self.reject(path, "record type missing or incompatible; retained"); return old.clone();
                };
                let mut next = fields.clone();
                for (name, value) in fields {
                    let nested = format!("{path}.{name}");
                    if let Some(field) = s.property(name) {
                        next.insert(name.clone(), self.value(ctx,field,value,&nested,depth+1,editable));
                    } else {
                        self.note(&nested,"obsolete/unknown record field retained");
                    }
                }
                for field in &s.properties {
                    if !fields.contains_key(&field.name) {
                        self.note(&format!("{path}.{}",field.name),"absent record field; effective default not materialized");
                    }
                }
                Value::Object { type_id: type_id.clone(), fields: next }
            }
            Value::Node(Some(id)) => {
                let valid=ctx.scene.node(*id).is_some_and(|node|p.component_type.as_ref().is_none_or(|ty|node.components.iter().any(|c|
                    c.type_id==*ty||c.type_id.strip_prefix("cc.")==Some(ty.as_str())||ctx.schemas.get(&c.type_id).is_some_and(|s|
                        s.script_class.as_deref()==Some(ty.as_str())||s.implements.iter().any(|i|i==ty)))));
                if !valid { self.reject(path,"unresolved node or component reference"); }
                old.clone()
            }
            _ => {
                if matches!(old,Value::Int(i)|Value::Enum(i) if i.unsigned_abs()>9_007_199_254_740_991) {
                    self.reject(path,"integer exceeds JavaScript safe range");
                } else if let Err(e) = validate_value(ctx,p,old) { self.reject(path,&e); }
                old.clone()
            }
        }
    }
}

fn report(ctx: &EditorContext, schema: Option<&ComponentSchema>, target: &Target, index: usize) -> Vec<MigrationRow> {
    let mut rows = vec![];
    let mut push = |property: &str, before: Option<Value>, replacement: Option<Value>, messages: Vec<String>| {
        rows.push(MigrationRow { target:index, owner:target.label.clone(), property:property.into(), before, replacement, messages });
    };
    let Some(schema) = schema else {
        push("<schema>",None,None,vec!["Missing component/data schema. All authored fields retained.".into()]);
        return rows;
    };
    for (name, old) in &target.props {
        if schema.property(name).is_none() {
            push(name,Some(old.clone()),None,vec!["Obsolete/unknown field retained. No inferred rename or deletion.".into()]);
        }
    }
    for p in &schema.properties {
        match target.props.get(&p.name) {
            None => {
                let replacement = can_repair(p).then(||explicit_default(ctx,p)).flatten();
                push(&p.name,None,replacement,vec!["Absent authored field; effective default is not persisted unless explicitly applied.".into()]);
            }
            Some(old) => {
                let mut check=Check::new();
                let next=check.value(ctx,p,old,&p.name,0,true);
                if !check.messages.is_empty() {
                    let replacement=(!check.blocked && next!=*old).then_some(next);
                    push(&p.name,Some(old.clone()),replacement,check.messages);
                }
            }
        }
    }
    rows
}

fn patch_raw_value(raw:&mut serde_json::Value,old:&Value,next:&Value)->Result<(),String>{
    if old==next{return Ok(());}
    match (old,next){
        (Value::Array(a),Value::Array(b)) if a.len()==b.len()=>{
            let items=raw.get_mut("v").and_then(serde_json::Value::as_array_mut).ok_or("Array raw value mismatch")?;
            if items.len()!=a.len(){return Err("Array raw length changed".into());}
            for ((raw,old),next) in items.iter_mut().zip(a).zip(b){patch_raw_value(raw,old,next)?;}
        }
        (Value::Object{type_id:a,fields:old},Value::Object{type_id:b,fields:next}) if a==b=>{
            let fields=raw.get_mut("v").and_then(|v|v.get_mut("fields")).and_then(serde_json::Value::as_object_mut).ok_or("Record raw value mismatch")?;
            for (name,value) in next{
                let previous=old.get(name).ok_or("Unexpected nested field insertion")?;
                let item=fields.get_mut(name).ok_or("Missing raw record field")?;
                patch_raw_value(item,previous,value)?;
            }
        }
        _=>{
            let object=raw.as_object_mut().ok_or("Tagged value is not an object")?;
            let new=serde_json::to_value(next).map_err(|e|e.to_string())?;
            let tagged=new.as_object().ok_or("Invalid replacement tagged value")?;
            for key in ["t","v"]{
                if let Some(value)=tagged.get(key){object.insert(key.into(),value.clone());}
                else{object.remove(key);}
            }
        }
    }
    Ok(())
}

impl MigrationPreview {
    pub fn capture(ctx: &EditorContext, request: MigrationRequest) -> Result<Self,String> {
        if ctx.asset_identity_busy() { return Err("Schema diagnostics unavailable while busy".into()); }
        let (type_id, targets, source) = match &request {
            MigrationRequest::Component { nodes,type_id,nth } => {
                if nodes.is_empty() || nodes.len()>MAX_TARGETS || nodes.iter().collect::<BTreeSet<_>>().len()!=nodes.len() {
                    return Err("Invalid or excessive diagnostic selection".into());
                }
                let mut targets=vec![];
                for &id in nodes {
                    if id==ctx.scene.root && ctx.prefab_edit_url().is_none() { return Err("Scene root is protected".into()); }
                    let n=ctx.scene.node(id).filter(|_|ctx.editor_can_select(id)).ok_or("Node unavailable or protected")?;
                    let c=n.components.iter().filter(|c|c.type_id==*type_id).nth(*nth).ok_or("Component no longer common")?;
                    targets.push(Target{label:format!("{} · node {} / component {}",n.name,id.0,c.id.0),node:Some((id,c.id)),props:c.props.clone()});
                }
                (type_id.clone(),targets,None)
            }
            MigrationRequest::Scriptable { url } => {
                let scan=ctx.assets_repo().scan()?;
                let a=scan.iter().find(|a|a.url==*url && !a.is_dir && a.asset_type=="scriptable").ok_or("Data asset missing")?;
                if scan.iter().filter(|other|other.uuid==a.uuid).count()!=1 { return Err("Ambiguous data asset UUID".into()); }
                let raw=ctx.assets_repo().read_dependency_text(url,512*1024)?;
                let doc=ScriptableAsset::from_json(&raw)?;
                (doc.type_id,vec![Target{label:url.clone(),node:None,props:doc.props}],
                    Some(Source{url:url.clone(),uuid:a.uuid.clone(),raw}))
            }
        };
        let schema=ctx.schemas.get(&type_id).filter(|s| if source.is_some(){s.scriptable}else{!s.scriptable&&!s.serializable});
        if targets.iter().any(|t|t.props.len()>MAX_VALUES) || schema.is_some_and(|s|s.properties.len()>MAX_VALUES) { return Err("Too many authored fields for diagnostic report".into()); }
        let mut rows=Vec::new();
        for (index,target) in targets.iter().enumerate() {
            rows.extend(report(ctx,schema,target,index));
            if rows.len()>MAX_VALUES { return Err("Too many diagnostic rows; inspect fewer targets".into()); }
        }
        Ok(Self{request,selection:ctx.selection.current().clone(),epoch:ctx.scene_document_epoch(),history:ctx.history.version(),type_id,schemas:ctx.schemas.iter().cloned().collect(),targets,source,rows})
    }
    pub fn rows(&self) -> &[MigrationRow] { &self.rows }
    pub fn type_id(&self) -> &str { &self.type_id }

    pub fn apply(&self, ctx: &mut EditorContext, selected: &[usize]) -> Result<usize,String> {
        if selected.is_empty() { return Ok(0); }
        let fresh=Self::capture(ctx,self.request.clone())?;
        if fresh!=*self { return Err("Schema preview is stale; reopen diagnostics".into()); }
        if selected.iter().collect::<BTreeSet<_>>().len()!=selected.len() { return Err("Duplicate migration row".into()); }
        let changes=selected.iter().map(|&index|{
            let row=self.rows.get(index).ok_or("Unknown diagnostic row")?;
            let value=row.replacement.as_ref().ok_or("Selected diagnostic has no safe repair")?;
            Ok((row,value))
        }).collect::<Result<Vec<_>,String>>()?;
        if let Some(source)=&self.source {
            // Preserve all unrelated JSON envelope/opaque fields; exact raw
            // before bytes are retained by the checked text history command.
            let mut raw:serde_json::Value=serde_json::from_str(&source.raw).map_err(|e|e.to_string())?;
            let object=raw.as_object_mut().ok_or("Invalid data asset envelope")?;
            let props=object.entry("props").or_insert_with(||serde_json::json!({})).as_object_mut().ok_or("Invalid data properties")?;
            for (row,value) in changes {
                if let Some(old)=&row.before{
                    let raw=props.get_mut(&row.property).ok_or("Original raw field absent")?;
                    patch_raw_value(raw,old,value)?;
                }else{
                    props.insert(row.property.clone(),serde_json::to_value(value).map_err(|e|e.to_string())?);
                }
            }
            let after=serde_json::to_string_pretty(&raw).map_err(|e|e.to_string())?;
            if !ctx.save_renderer_asset(&source.url,&source.raw,after) { return Err("Data source changed; no migration applied".into()); }
        } else {
            let mut commands=Vec::<Box<dyn Command>>::new();
            for (row,value) in changes {
                let (node,component)=self.targets[row.target].node.ok_or("Component target absent")?;
                commands.push(Box::new(SetOptionalProperty::new(node,component,&row.property,Some(value.clone()))));
            }
            if !ctx.execute(Box::new(Batch::new("Migrate schema properties",commands))) {
                return Err("Schema migration rejected".into());
            }
        }
        Ok(selected.len())
    }
}

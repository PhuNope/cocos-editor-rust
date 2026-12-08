//! Inspector adapter: project the existing editable values into the shared
//! serialized field contract. Only mapped properties are checked here;
 //! graph/reference validation remains the authoritative build preflight.
use std::sync::OnceLock;
use serde_json::{Value as Json, json};
use crate::domain::{Component, ComponentSchema, NodeId, Scene, Value};
use crate::domain::physics::{CollisionMatrix,PhysicsBackendDescriptor,Support};

fn mapping() -> &'static Json {
    static MAPPING: OnceLock<Json> = OnceLock::new();
    MAPPING.get_or_init(||serde_json::from_str(include_str!("../../data/export/physics2d-mapping.json"))
        .expect("bundled physics mapping must be valid"))
}
pub fn component_warning(backend: &PhysicsBackendDescriptor, component: &Component,
    schema: Option<&ComponentSchema>) -> Option<String> {
    match backend.support(&component.type_id) {
        Support::Unknown => return None,
        Support::Unsupported => return Some(format!("{} does not support {}",backend.label,component.type_id)),
        Support::Supported => {}
    }
    let record=serialized_fields(component,schema)?;
    backend.validate(&record).err()
}

fn serialized_fields(component:&Component,schema:Option<&ComponentSchema>)->Option<Json>{
    let fields=mapping()["components"][&component.type_id].as_object()?;
    let mut record=json!({"__type__":component.type_id});
    let defaults=schema.map(ComponentSchema::default_props).unwrap_or_default();
    for (name,rule) in fields {
        let Some(value)=component.props.get(name).or_else(||defaults.get(name)) else {continue};
        let Some(target)=rule["target"].as_str() else {continue};
        let encoded=match (rule["kind"].as_str(),value) {
            (Some("component-ref"),_) => continue,
            (Some("vec2"),Value::Vec2(v)) => json!({"x":v.x,"y":v.y}),
            (Some("size"),Value::Vec2(v)) => json!({"width":v.x,"height":v.y}),
            _ => value.to_json(),
        };
        record[target]=encoded;
    }
    Some(record)
}

/// Read-only diagnostics against the actual authored Node graph. No native
/// resource allocation and no changes to references/undo history.
pub fn graph_warning(backend:&PhysicsBackendDescriptor,scene:&Scene,node:NodeId,
    component:&Component,schema:Option<&ComponentSchema>)->Option<String>{
    if backend.support(&component.type_id)!=Support::Supported{return None;}
    if backend.persistent_joints.contains(&component.type_id.as_str()){
        let find_body=|id:NodeId|->Result<&Component,String>{
            let n=scene.node(id).ok_or("connectedBody: target Node no longer exists")?;
            let mut bodies=n.components.iter().filter(|c|c.type_id=="cc.RigidBody2D");
            let body=bodies.next().ok_or("requires exactly one local RigidBody2D")?;
            if bodies.next().is_some(){return Err("requires exactly one local RigidBody2D".into());}
            Ok(body)
        };
        let result=(||{
            let local=find_body(node)?;
            let connected=match component.get("connectedBody"){
                None|Some(Value::Node(None))|Some(Value::Null)=>None,
                Some(Value::Node(Some(id)))=>Some(find_body(*id).map_err(|e|format!("connectedBody: {e}"))?),
                _=>return Err("connectedBody: invalid Node reference".into()),
            };
            let a=serialized_fields(local,None).ok_or("Missing RigidBody2D mapping")?;
            let b=connected.and_then(|c|serialized_fields(c,None));
            (backend.validate_endpoints)(&a,b.as_ref(),connected.is_some_and(|c|c.id==local.id))
        })();
        return result.err();
    }
    if !matches!(component.type_id.as_str(),"cc.BoxCollider2D"|"cc.CircleCollider2D"){return None;}
    let mut chain=Vec::new();
    let mut current=node;
    for _ in 0..scene.len(){
        if current==scene.root {
            chain.reverse();
            let scale=crate::domain::physics::planar_scale(&chain)?;
            return (backend.validate_projected_collider)(&serialized_fields(component,schema)?,scale).err();
        }
        let n=scene.node(current)?;
        chain.push((n.rotation,n.scale));
        current=n.parent?;
    }
    None
}

pub fn collision_warning(matrix:&CollisionMatrix,scene:&Scene,node:NodeId,
    component:&Component,schema:Option<&ComponentSchema>)->Option<String>{
    if !matches!(component.type_id.as_str(),"cc.RigidBody2D"|"cc.CircleCollider2D"|"cc.BoxCollider2D"){return None;}
    let record=serialized_fields(component,schema)?;
    if component.type_id=="cc.RigidBody2D"{return matrix.validate_body(&record).err();}
    let mut bodies=scene.node(node)?.components.iter().filter(|c|c.type_id=="cc.RigidBody2D");
    let body=bodies.next();
    if bodies.next().is_some(){return Some("collider has ambiguous local RigidBody2D".into());}
    let body=body.and_then(|c|serialized_fields(c,None));
    matrix.validate_collider(&record,body.as_ref()).err()
}

/// Stable UI drawer identifier, not a serialized component/property type.
pub const COLLISION_GROUP_DRAWER: &str = "physics-group-category";

/// Decorate a detached inspector schema; the registered schema and the
/// integer serialization/export contract remain unchanged. Explicit extension
/// drawers take precedence. Missing rows remain selectable for authoring,
/// with the existing authoritative preflight responsible for validation.
pub fn project_group_choices(schema: &mut ComponentSchema,
    names: &crate::domain::physics::CollisionGroupNames, matrix: Option<&CollisionMatrix>) {
    let collider = matches!(schema.id.as_str(), "cc.BoxCollider2D" | "cc.CircleCollider2D");
    if !collider && schema.id != "cc.RigidBody2D" { return; }
    let Some(property) = schema.properties.iter_mut().find(|p| p.name == "group") else { return; };
    if property.kind != crate::domain::ValueKind::Int || property.ui.is_some() { return; }
    property.ui = Some(COLLISION_GROUP_DRAWER.into());
    property.enum_list = (0..32).map(|bit| {
        let suffix = if collider && bit == 0 {
            " — inherit body group"
        } else if matrix.is_some_and(|m| m.row_mask(bit).is_none()) {
            " — undeclared"
        } else {
            ""
        };
        crate::domain::schema::EnumItem {
            name: format!("{} [bit {bit}]{suffix}", names.label(bit)),
            // Match JS bitwise category representation for newly selected bits.
            value: i64::from((1u32 << bit) as i32),
        }
    }).collect();
}

/// Label the authored group, not the effective runtime category. Default
/// collider group retains its existing inherit-from-body semantics.
pub fn authored_group_label(names: &crate::domain::physics::CollisionGroupNames,
    component: &Component, schema: Option<&ComponentSchema>) -> Option<String> {
    let collider = matches!(component.type_id.as_str(), "cc.BoxCollider2D" | "cc.CircleCollider2D");
    if !collider && component.type_id != "cc.RigidBody2D" { return None; }
    let record = serialized_fields(component, schema)?;
    let category = match record.get("_group") {
        None => 1,
        Some(value) => value.as_i64()?,
    };
    let bit = crate::domain::physics::collision_group_bit(category)?;
    let inheritance = if collider && bit == 0 { " (inherits body group when attached)" } else { "" };
    Some(format!("Authored group: {} [bit {bit}]{inheritance}", names.label(bit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ComponentId,Vec2};
    use crate::domain::physics::BOX2D_WEB;
    fn component(kind:&str, props:impl IntoIterator<Item=(&'static str,Value)>)->Component {
        Component{id:ComponentId(1),type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()}
    }
    #[test]
    fn group_choices_decorate_only_supported_integer_fields() {
        let mut names = crate::domain::physics::CollisionGroupNames::default();
        names.rename(31, Some("Environment")).unwrap();
        let matrix = CollisionMatrix::parse(&json!({"0":1,"31":0})).unwrap();
        let schema: ComponentSchema = serde_json::from_value(json!({
            "id":"cc.CircleCollider2D", "properties":[
                {"name":"group","kind":"int","default":1},
                {"name":"radius","kind":"float","default":20}
            ]
        })).unwrap();
        let mut projected = schema.clone();
        project_group_choices(&mut projected, &names, Some(&matrix));
        let prop = projected.property("group").unwrap();
        assert_eq!(prop.kind, crate::domain::ValueKind::Int);
        assert_eq!(prop.default_value(), Value::Int(1));
        assert_eq!(prop.ui.as_deref(), Some(COLLISION_GROUP_DRAWER));
        assert_eq!(prop.enum_list.len(), 32);
        assert_eq!(prop.enum_list[31].value, -2147483648);
        assert!(prop.enum_list[31].name.contains("Environment [bit 31]"));
        assert!(prop.enum_list[0].name.contains("inherit body group"));
        assert!(prop.enum_list[1].name.contains("undeclared"));
        assert!(!prop.enum_list[31].name.contains("undeclared"));
        assert_eq!(projected.property("radius"), schema.property("radius"));
        assert!(schema.property("group").unwrap().ui.is_none());

        let mut body = schema.clone();
        body.id = "cc.RigidBody2D".into();
        project_group_choices(&mut body, &names, None);
        assert!(!body.property("group").unwrap().enum_list[0].name.contains("inherit"));
        assert!(body.property("group").unwrap().enum_list.iter().all(|e| !e.name.contains("undeclared")));
        let mut custom = schema.clone();
        custom.id = "game.Custom".into();
        let original = custom.clone();
        project_group_choices(&mut custom, &names, Some(&matrix));
        assert_eq!(custom, original);
        let mut extension = schema.clone();
        extension.properties[0].ui = Some("custom:group".into());
        let original = extension.clone();
        project_group_choices(&mut extension, &names, Some(&matrix));
        assert_eq!(extension, original);
    }

    #[test]
    fn group_labels_are_authored_only_and_do_not_rewrite_categories() {
        let mut names = crate::domain::physics::CollisionGroupNames::default();
        names.rename(31, Some("Enemy")).unwrap();
        for value in [-2147483648i64, 2147483648] {
            let body = component("cc.RigidBody2D", [("group", Value::Int(value))]);
            assert_eq!(authored_group_label(&names, &body, None).as_deref(), Some("Authored group: Enemy [bit 31]"));
            assert_eq!(serialized_fields(&body, None).unwrap()["_group"], json!(value));
        }
        let collider = component("cc.CircleCollider2D", []);
        assert!(authored_group_label(&names, &collider, None).unwrap().contains("inherits body group"));
        assert!(authored_group_label(&names, &component("cc.RigidBody2D", [("group", Value::Int(3))]), None).is_none());
        assert!(authored_group_label(&names, &component("game.Custom", []), None).is_none());
    }

    #[test]
    fn descriptor_distinguishes_unknown_and_explicit_unsupported() {
        assert_eq!(BOX2D_WEB.support("cc.RigidBody2D"),Support::Supported);
        assert_eq!(BOX2D_WEB.support("cc.PolygonCollider2D"),Support::Unsupported);
        assert_eq!(BOX2D_WEB.support("game.CustomComponent"),Support::Unknown);
        assert!(component_warning(&BOX2D_WEB,&component("game.CustomComponent",[]),None).is_none());
        assert!(component_warning(&BOX2D_WEB,&component("cc.PolygonCollider2D",[]),None).unwrap().contains("does not support"));
    }
    #[test]
    fn inspector_and_serialized_fields_use_same_bounds() {
        for (component,record) in [
            (component("cc.RigidBody2D",[("type",Value::Enum(3))]),json!({"__type__":"cc.RigidBody2D","_type":3})),
            (component("cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(0.,1.)))]),json!({"__type__":"cc.BoxCollider2D","_size":{"width":0.,"height":1.}})),
            (component("cc.SpringJoint2D",[("frequency",Value::Float(1001.))]),json!({"__type__":"cc.SpringJoint2D","_frequency":1001.})),
        ] {
            assert_eq!(component_warning(&BOX2D_WEB,&component,None),BOX2D_WEB.validate(&record).err());
        }
    }

    #[test]
    fn graph_warning_tracks_reference_edits_and_body_type(){
        let mut scene=Scene::new("Test");
        let a=scene.create_node(scene.root,"A",None).unwrap();
        let b=scene.create_node(scene.root,"B",None).unwrap();
        scene.node_mut(a).unwrap().components.push(component("cc.RigidBody2D",[("type",Value::Enum(0))]));
        let mut other=component("cc.RigidBody2D",[("type",Value::Enum(2))]);
        other.id=ComponentId(2);
        scene.node_mut(b).unwrap().components.push(other);
        let mut joint=component("cc.SpringJoint2D",[("connectedBody",Value::Node(Some(b)))]);
        assert!(graph_warning(&BOX2D_WEB,&scene,a,&joint,None).is_none());
        scene.node_mut(b).unwrap().components[0].props.insert("type".into(),Value::Enum(1));
        assert!(graph_warning(&BOX2D_WEB,&scene,a,&joint,None).unwrap().contains("Dynamic"));
        joint.props.insert("connectedBody".into(),Value::Node(Some(a)));
        assert!(graph_warning(&BOX2D_WEB,&scene,a,&joint,None).unwrap().contains("own body"));
        scene.node_mut(b).unwrap().components.clear();
        joint.props.insert("connectedBody".into(),Value::Node(Some(b)));
        assert!(graph_warning(&BOX2D_WEB,&scene,a,&joint,None).unwrap().contains("connectedBody"));
    }
}

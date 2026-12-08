//! Inspector adapter: project the existing editable values into the shared
//! serialized field contract. Only mapped properties are checked here;
 //! graph/reference validation remains the authoritative build preflight.
use std::sync::OnceLock;
use serde_json::{Value as Json, json};
use crate::domain::{Component, ComponentSchema, Value};
use crate::domain::physics::{PhysicsBackendDescriptor,Support};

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
    backend.validate(&record).err()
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
}

//! Build-only preflight for the explicitly selected Box2D Web backend.
//! Bounds mirror the pinned Engine component adapters and host ABI.
//! Generic native serialization is deliberately independent of this policy.
use std::collections::BTreeMap;
use serde_json::Value;
use crate::infrastructure::scene_export::SceneExport;

const PTM: f64 = 32.0;
const MAX_MOTOR_SPEED_DEG: f64 = 1000.0 * 180.0 / std::f64::consts::PI;
const PERSISTENT_JOINTS: [&str; 7] = ["cc.SpringJoint2D", "cc.DistanceJoint2D", "cc.FixedJoint2D",
    "cc.HingeJoint2D", "cc.SliderJoint2D", "cc.WheelJoint2D", "cc.RelativeJoint2D"];

fn class(record: &Value) -> &str { record["__type__"].as_str().unwrap_or("") }
fn owner(record: &Value) -> Option<u64> { record["node"]["__id__"].as_u64() }
fn body_type(record: &Value) -> Result<i64, String> {
    match record.get("_type") {
        None => Ok(2), // Engine default Dynamic.
        Some(v) => match v.as_i64() {
            Some(n @ 0..=2) => Ok(n),
            _ => Err("type: selected Box2D backend does not support Animated or unknown body type".into()),
        },
    }
}
fn number(value: &Value, field: &str, min: f64, max: f64) -> Result<f64,String> {
    let n=value.as_f64().ok_or_else(||format!("{field}: expected finite number"))?;
    if !n.is_finite() || n<min || n>max {
        return Err(format!("{field}: expected value in [{min}, {max}], got {n}"));
    }
    Ok(n)
}
fn scalar(record: &Value, field: &str, min: f64, max: f64) -> Result<(),String> {
    if let Some(value)=record.get(field) { number(value,field,min,max)?; }
    Ok(())
}
fn vector(record: &Value, field: &str, axes: &[&str], min: f64, max: f64) -> Result<(),String> {
    if let Some(value)=record.get(field) {
        for axis in axes { number(&value[*axis],&format!("{field}.{axis}"),min,max)?; }
    }
    Ok(())
}
fn group(record: &Value) -> Result<(),String> {
    if let Some(value)=record.get("_group") {
        let n=value.as_i64().filter(|n|(-2147483648..=4294967295).contains(n))
            .ok_or("_group: expected signed or unsigned 32-bit category")? as u32;
        if !n.is_power_of_two() { return Err("_group: expected exactly one collision category bit".into()); }
    }
    Ok(())
}
fn validate_body(record: &Value) -> Result<(),String> {
    body_type(record)?;
    group(record)?;
    for key in ["_linearDamping","_angularDamping"] { scalar(record,key,0.0,1000.0)?; }
    scalar(record,"_gravityScale",-100.0,100.0)?;
    scalar(record,"_angularVelocity",-1000.0,1000.0)?;
    vector(record,"_linearVelocity",&["x","y"],-1000.0,1000.0)
}
fn validate_collider(record: &Value) -> Result<(),String> {
    group(record)?;
    scalar(record,"_density",0.0,10000.0)?;
    scalar(record,"_friction",0.0,10.0)?;
    scalar(record,"_restitution",0.0,1.0)?;
    // World scale is resolved by Engine at runtime. Only reject intrinsic
    // non-positive dimensions here; do not reject small unscaled geometry
    // that a valid scaled Node would project into the supported range.
    if class(record)=="cc.CircleCollider2D" {
        if let Some(v)=record.get("_radius") {
            if number(v,"_radius",0.0,f64::MAX)?<=0.0 {return Err("_radius: collider extent must be positive".into());}
        }
    } else if let Some(size)=record.get("_size") {
        for axis in ["width","height"] {
            if number(&size[axis],&format!("_size.{axis}"),0.0,f64::MAX)?<=0.0 {
                return Err(format!("_size.{axis}: collider extent must be positive"));
            }
        }
    }
    vector(record,"_offset",&["x","y"],-f64::MAX,f64::MAX)
}

struct BodyIndex<'a> {
    table: &'a [Value],
    by_node: BTreeMap<u64,Vec<usize>>,
}
impl<'a> BodyIndex<'a> {
    fn new(table: &'a [Value]) -> Self {
        let mut by_node=BTreeMap::<u64,Vec<usize>>::new();
        for (i,record) in table.iter().enumerate() {
            if class(record)=="cc.RigidBody2D" {
                if let Some(node)=owner(record) {by_node.entry(node).or_default().push(i);}
            }
        }
        Self{table,by_node}
    }
    fn validate_joint(&self, record: &Value) -> Result<(),String> {
        let local=owner(record).and_then(|node|self.by_node.get(&node))
            .filter(|indices|indices.len()==1).ok_or("requires exactly one local RigidBody2D")?[0];
        let a=body_type(&self.table[local])?;
        let b=match record.get("connectedBody") {
            None | Some(Value::Null) => 0, // implicit static world origin
            Some(value) => {
                let target=value["__id__"].as_u64().and_then(|id|usize::try_from(id).ok())
                    .ok_or("connectedBody: invalid component reference")?;
                if target==local {return Err("connectedBody cannot reference its own body".into());}
                let body=self.table.get(target).filter(|r|class(r)=="cc.RigidBody2D")
                    .ok_or("connectedBody: expected RigidBody2D component reference")?;
                body_type(body)?
            }
        };
        if a!=2 && b!=2 {return Err("joint requires at least one Dynamic RigidBody2D".into());}
        Ok(())
    }
}
fn limits(record: &Value, lower: &str, upper: &str, max: f64) -> Result<(),String> {
    let read=|key:&str| -> Result<f64,String> {
        record.get(key).map(|v|number(v,key,-max,max)).transpose().map(|n|n.unwrap_or(0.0))
    };
    let lo=read(lower)?;
    let hi=read(upper)?;
    if lo>hi {return Err(format!("invalid limit order ({lower}, {upper})"));}
    Ok(())
}
fn tuning(record: &Value) -> Result<(),String> {
    scalar(record,"_frequency",0.0,1000.0)?;
    scalar(record,"_dampingRatio",0.0,10.0)
}
fn motor(record: &Value, speed_max: f64, effort: &str) -> Result<(),String> {
    scalar(record,"_motorSpeed",-speed_max,speed_max)?;
    scalar(record,effort,0.0,1000000.0)
}
fn validate_joint(record: &Value, bodies: &BodyIndex<'_>) -> Result<(),String> {
    let kind=class(record);
    if PERSISTENT_JOINTS.contains(&kind) { bodies.validate_joint(record)?; }
    if matches!(kind,"cc.SpringJoint2D"|"cc.DistanceJoint2D"|"cc.FixedJoint2D"|"cc.HingeJoint2D"|"cc.SliderJoint2D"|"cc.WheelJoint2D") {
        for key in ["anchor","connectedAnchor"] { vector(record,key,&["x","y"],-100.0*PTM,100.0*PTM)?; }
    }
    match kind {
        "cc.DistanceJoint2D" => scalar(record,"_maxLength",0.01*PTM,1000.0*PTM),
        "cc.SpringJoint2D" => {scalar(record,"_distance",0.01*PTM,1000.0*PTM)?;tuning(record)}
        "cc.FixedJoint2D" => tuning(record),
        "cc.HingeJoint2D" => {limits(record,"_lowerAngle","_upperAngle",0.99*180.0)?;motor(record,MAX_MOTOR_SPEED_DEG,"_maxMotorTorque")}
        "cc.SliderJoint2D" => {limits(record,"_lowerLimit","_upperLimit",1000.0*PTM)?;motor(record,1000.0,"_maxMotorForce")}
        "cc.WheelJoint2D" => {tuning(record)?;motor(record,MAX_MOTOR_SPEED_DEG,"_maxMotorTorque")}
        "cc.RelativeJoint2D" => {
            scalar(record,"_maxForce",0.0,1000000.0)?;
            scalar(record,"_maxTorque",0.0,1000000.0)?;
            scalar(record,"_correctionFactor",0.0,1.0)?;
            if record["_autoCalcOffset"].as_bool()==Some(false) {
                vector(record,"_linearOffset",&["x","y"],-10000.0*PTM,10000.0*PTM)?;
            }
            Ok(())
        }
        "cc.MouseJoint2D" => {tuning(record)?;scalar(record,"_maxForce",0.0,1000000.0)}
        _ => Ok(()),
    }
}

pub(super) fn validate_box2d_web(asset: &SceneExport, label: &str) -> Result<(), String> {
    let bodies=BodyIndex::new(&asset.table);
    for (index,record) in asset.table.iter().enumerate() {
        let kind=class(record);
        let result=match kind {
            "cc.RigidBody2D" => validate_body(record),
            "cc.BoxCollider2D" | "cc.CircleCollider2D" => validate_collider(record),
            "cc.PolygonCollider2D" => Err("selected Box2D backend does not support PolygonCollider2D".into()),
            _ => validate_joint(record,&bodies),
        };
        result.map_err(|err|format!("{label}: component[{index}] {kind}: {err}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn all_persistent_joint_types_require_local_body_but_mouse_does_not() {
        for class in ["cc.SpringJoint2D", "cc.DistanceJoint2D", "cc.FixedJoint2D", "cc.HingeJoint2D",
            "cc.SliderJoint2D", "cc.WheelJoint2D", "cc.RelativeJoint2D"] {
            let mut asset = SceneExport { table: vec![json!({"__type__":class,"node":{"__id__":3}})], warnings: vec![] };
            assert!(validate_box2d_web(&asset,"Scene").unwrap_err().contains("local RigidBody2D"));
            asset.table.push(json!({"__type__":"cc.RigidBody2D","node":{"__id__":3}}));
            assert!(validate_box2d_web(&asset,"Scene").is_ok());
            asset.table[0]["connectedBody"]=json!({"__id__":1});
            assert!(validate_box2d_web(&asset,"Scene").unwrap_err().contains("own body"));
        }
        let mouse=SceneExport{table:vec![json!({"__type__":"cc.MouseJoint2D","node":{"__id__":3}})],warnings:vec![]};
        assert!(validate_box2d_web(&mouse,"Scene").is_ok());
    }

    #[test]
    fn selected_backend_rejects_reversed_or_out_of_range_limits() {
        for (class,lo,hi,max) in [("cc.HingeJoint2D","_lowerAngle","_upperAngle",178.2),
            ("cc.SliderJoint2D","_lowerLimit","_upperLimit",32000.0)] {
            let mut joint=json!({"__type__":class,"node":{"__id__":3},"_enableLimit":false});
            joint[lo]=json!(2.0);joint[hi]=json!(1.0);
            let mut asset=SceneExport{table:vec![joint,json!({"__type__":"cc.RigidBody2D","node":{"__id__":3}})],warnings:vec![]};
            assert!(validate_box2d_web(&asset,"Scene").unwrap_err().contains("limit order"));
            asset.table[0][lo]=json!(-max/2.0);asset.table[0][hi]=json!(max/2.0);
            assert!(validate_box2d_web(&asset,"Scene").is_ok());
            asset.table[0][hi]=json!(max+1.0);
            assert!(validate_box2d_web(&asset,"Scene").unwrap_err().contains(hi));
        }
    }

    fn asset(records: Vec<Value>) -> SceneExport { SceneExport{table:records,warnings:vec![]} }
    #[test]
    fn numeric_bounds_are_checked_without_changing_generic_serialization() {
        let cases=[
            (json!({"__type__":"cc.RigidBody2D","_gravityScale":101}),"_gravityScale"),
            (json!({"__type__":"cc.RigidBody2D","_linearDamping":-1}),"_linearDamping"),
            (json!({"__type__":"cc.RigidBody2D","_linearVelocity":{"x":1001,"y":0}}),"_linearVelocity.x"),
            (json!({"__type__":"cc.RigidBody2D","_group":3}),"_group"),
            (json!({"__type__":"cc.BoxCollider2D","_size":{"width":0,"height":1}}),"_size.width"),
            (json!({"__type__":"cc.CircleCollider2D","_radius":-1}),"_radius"),
            (json!({"__type__":"cc.CircleCollider2D","_friction":11}),"_friction"),
            (json!({"__type__":"cc.CircleCollider2D","_restitution":1.1}),"_restitution"),
            (json!({"__type__":"cc.CircleCollider2D","_density":10001}),"_density"),
            (json!({"__type__":"cc.PolygonCollider2D"}),"PolygonCollider2D"),
            (json!({"__type__":"cc.MouseJoint2D","_frequency":1001}),"_frequency"),
            (json!({"__type__":"cc.MouseJoint2D","_dampingRatio":11}),"_dampingRatio"),
            (json!({"__type__":"cc.MouseJoint2D","_maxForce":1000001}),"_maxForce"),
        ];
        for (record,field) in cases {
            let error=validate_box2d_web(&asset(vec![record]),"Prefab test").unwrap_err();
            assert!(error.contains("Prefab test: component[0]")&&error.contains(field),"{error}");
        }
        assert!(validate_box2d_web(&asset(vec![
            json!({"__type__":"cc.RigidBody2D","_group":-2147483648,"_gravityScale":-100,"_linearDamping":1000}),
            json!({"__type__":"cc.CircleCollider2D","_radius":0.001,"_density":0,"_friction":10,"_restitution":1})
        ]),"Scene").is_ok());
    }
    #[test]
    fn persistent_joint_requires_dynamic_endpoint_and_correct_reference_type() {
        let mut a=asset(vec![
            json!({"__type__":"cc.FixedJoint2D","node":{"__id__":3},"connectedBody":{"__id__":2}}),
            json!({"__type__":"cc.RigidBody2D","node":{"__id__":3},"_type":0}),
            json!({"__type__":"cc.RigidBody2D","node":{"__id__":4},"_type":1}),
        ]);
        assert!(validate_box2d_web(&a,"Scene").unwrap_err().contains("Dynamic"));
        a.table[2]["_type"]=json!(2);
        assert!(validate_box2d_web(&a,"Scene").is_ok());
        a.table[2]["__type__"]=json!("cc.Node");
        assert!(validate_box2d_web(&a,"Scene").unwrap_err().contains("component reference"));
        a.table[0]["connectedBody"]=Value::Null;
        assert!(validate_box2d_web(&a,"Scene").unwrap_err().contains("Dynamic"));
        a.table[1]["_type"]=json!(2);
        assert!(validate_box2d_web(&a,"Scene").is_ok());
    }
    #[test]
    fn joint_numeric_rules_match_pinned_adapter() {
        for (joint,field) in [
            (json!({"__type__":"cc.DistanceJoint2D","_maxLength":0}),"_maxLength"),
            (json!({"__type__":"cc.SpringJoint2D","_distance":32001}),"_distance"),
            (json!({"__type__":"cc.FixedJoint2D","_dampingRatio":-1}),"_dampingRatio"),
            (json!({"__type__":"cc.HingeJoint2D","_motorSpeed":60000}),"_motorSpeed"),
            (json!({"__type__":"cc.SliderJoint2D","_maxMotorForce":1000001}),"_maxMotorForce"),
            (json!({"__type__":"cc.WheelJoint2D","anchor":{"x":3201,"y":0}}),"anchor.x"),
            (json!({"__type__":"cc.RelativeJoint2D","_correctionFactor":1.1}),"_correctionFactor"),
            (json!({"__type__":"cc.RelativeJoint2D","_autoCalcOffset":false,"_linearOffset":{"x":320001,"y":0}}),"_linearOffset.x"),
        ] {
            let mut joint=joint;
            joint["node"]=json!({"__id__":3});
            let a=asset(vec![joint,json!({"__type__":"cc.RigidBody2D","node":{"__id__":3}})]);
            assert!(validate_box2d_web(&a,"Scene").unwrap_err().contains(field),"{field}");
        }
    }
}

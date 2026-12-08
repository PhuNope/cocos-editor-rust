//! Backend-neutral descriptor contract and the pinned Box2D Web implementation.
//! No filesystem, native runtime, GUI or package loading dependencies.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support { Supported, Unsupported, Unknown }

#[derive(Debug)]
pub struct PhysicsBackendDescriptor {
    pub id: &'static str,
    pub label: &'static str,
    pub supported: &'static [&'static str],
    pub unsupported: &'static [&'static str],
    pub validate_fields: fn(&Value) -> Result<(),String>,
    pub persistent_joints: &'static [&'static str],
    pub validate_endpoints: fn(&Value,Option<&Value>,bool) -> Result<(),String>,
    pub validate_projected_collider: fn(&Value,[f64;2]) -> Result<(),String>,
}
impl PhysicsBackendDescriptor {
    pub fn support(&self, component: &str) -> Support {
        if self.supported.contains(&component) { Support::Supported }
        else if self.unsupported.contains(&component) { Support::Unsupported }
        else { Support::Unknown }
    }
    pub fn validate(&self, record: &Value) -> Result<(),String> {
        match self.support(class(record)) {
            Support::Unsupported => Err(format!("selected {} backend does not support {}",self.label,class(record))),
            Support::Supported => (self.validate_fields)(record),
            Support::Unknown => Ok(()), // unknown is not a claim of support
        }
    }
}
pub static BOX2D_WEB: PhysicsBackendDescriptor = PhysicsBackendDescriptor {
    id:"cocos.box2d-v3-components",
    label:"Box2D Web",
    supported:&["cc.RigidBody2D","cc.BoxCollider2D","cc.CircleCollider2D","cc.SpringJoint2D",
        "cc.DistanceJoint2D","cc.FixedJoint2D","cc.HingeJoint2D","cc.SliderJoint2D",
        "cc.WheelJoint2D","cc.RelativeJoint2D","cc.MouseJoint2D"],
    unsupported:&["cc.PolygonCollider2D"],
    validate_fields:validate_box2d_fields,
    persistent_joints:&PERSISTENT_JOINTS,
    validate_endpoints:validate_box2d_endpoints,
    validate_projected_collider:validate_box2d_projection,
};
fn validate_box2d_fields(record: &Value) -> Result<(),String> {
    match class(record) {
        "cc.RigidBody2D" => validate_body(record),
        "cc.BoxCollider2D" | "cc.CircleCollider2D" => validate_collider(record),
        _ => validate_joint_fields(record),
    }
}

const PTM: f64 = 32.0;
const MAX_MOTOR_SPEED_DEG: f64 = 1000.0 * 180.0 / std::f64::consts::PI;
pub const PERSISTENT_JOINTS: [&str; 7] = ["cc.SpringJoint2D", "cc.DistanceJoint2D", "cc.FixedJoint2D",
    "cc.HingeJoint2D", "cc.SliderJoint2D", "cc.WheelJoint2D", "cc.RelativeJoint2D"];

pub fn class(record: &Value) -> &str { record["__type__"].as_str().unwrap_or("") }
pub fn body_type(record: &Value) -> Result<i64, String> {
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
fn validate_joint_fields(record: &Value) -> Result<(),String> {
    let kind=class(record);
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


/// Resolvers own object identity and reference lookup; the backend owns
/// restrictions on endpoint kinds. None is an implicit static world origin.
fn validate_box2d_endpoints(a:&Value,b:Option<&Value>,same_body:bool)->Result<(),String>{
    if same_body {return Err("connectedBody cannot reference its own body".into());}
    let a=body_type(a)?;
    let b=b.map(body_type).transpose()?.unwrap_or(0);
    if a!=2 && b!=2 {return Err("joint requires at least one Dynamic RigidBody2D".into());}
    Ok(())
}

/// Compose only known planar transforms using the same column lengths as
/// Engine Mat4.toSRT. Callers decide whether the authored parent is known.
pub fn planar_scale(transforms:&[(crate::domain::Vec3,crate::domain::Vec3)])->Option<[f64;2]> {
    use crate::domain::{Affine2,Vec2};
    let mut matrix=Affine2::IDENTITY;
    for (rotation,scale) in transforms {
        if rotation.x!=0.0 || rotation.y!=0.0 || !rotation.z.is_finite()
            || !scale.x.is_finite() || !scale.y.is_finite() {return None;}
        matrix=matrix.mul(&Affine2::from_trs(Vec2::new(0.0,0.0),rotation.z,Vec2::new(scale.x,scale.y)));
    }
    Some([matrix.a.hypot(matrix.b),matrix.c.hypot(matrix.d)])
}

/// Host rounds meters to float32 before range checks. Use projected
/// half-extents and absolute scale for offset, as the component adapter does.
fn validate_box2d_projection(record:&Value,scale:[f64;2])->Result<(),String>{
    let circle=match class(record) {
        "cc.CircleCollider2D"=>true,
        "cc.BoxCollider2D"=>false,
        _=>return Ok(()),
    };
    let [sx,sy]=scale.map(f64::abs);
    if !sx.is_finite()||!sy.is_finite()||sx<=0.0||sy<=0.0 {
        return Err("worldScale: collider requires positive finite absolute X/Y scale".into());
    }
    let read=|key:&str,axis:&str,default:f64| {
        record.get(key).and_then(|v|v.get(axis)).and_then(Value::as_f64).unwrap_or(default)
    };
    let (x,y)=if circle {
        let radius=record["_radius"].as_f64().unwrap_or(1.0)*sx;
        (radius,radius)
    }else{(read("_size","width",1.0)*sx/2.0,read("_size","height",1.0)*sy/2.0)};
    let center=[read("_offset","x",0.0)*sx,read("_offset","y",0.0)*sy];
    for (i,extent) in [x,y].into_iter().enumerate(){
        let half=(extent/PTM) as f32;
        let offset=(center[i]/PTM) as f32;
        if !(0.01_f32..=100.0).contains(&half) {
            return Err(format!("projected half extent {}: expected 0.01..100 meters",["X","Y"][i]));
        }
        if !offset.is_finite() || offset.abs()+half>100.0 {
            return Err(format!("projected offset + extent {}: exceeds 100 meters",["X","Y"][i]));
        }
    }
    Ok(())
}

#[cfg(test)]
mod projection_tests {
    use super::*;
    use crate::domain::Vec3;
    use serde_json::json;
    #[test]
    fn nested_planar_scale_uses_matrix_columns_not_componentwise_products(){
        let s=planar_scale(&[(Vec3::ZERO,Vec3::new(2.,3.,1.)),
            (Vec3::new(0.,0.,90.),Vec3::new(-4.,5.,1.))]).unwrap();
        assert!((s[0]-12.).abs()<1e-9);
        assert!((s[1]-10.).abs()<1e-9);
        assert!(planar_scale(&[(Vec3::new(30.,0.,0.),Vec3::ONE)]).is_none());
    }
    #[test]
    fn projected_extent_offset_and_mirror_follow_host_units(){
        let c=json!({"__type__":"cc.CircleCollider2D","_radius":0.16,"_offset":{"x":0,"y":0}});
        assert!(validate_box2d_projection(&c,[-2.,5.]).is_ok());
        assert!(validate_box2d_projection(&c,[1.,5.]).unwrap_err().contains("half extent"));
        assert!(validate_box2d_projection(&c,[2.,0.]).unwrap_err().contains("worldScale"));
        let b=json!({"__type__":"cc.BoxCollider2D","_size":{"width":64,"height":64},"_offset":{"x":3200,"y":0}});
        assert!(validate_box2d_projection(&b,[1.,1.]).unwrap_err().contains("offset + extent"));
    }
}

mod collision;
pub use collision::{CollisionMatrix,ConfiguredPhysicsBackend};

pub mod gizmos;

mod group_names;
pub use group_names::{CollisionGroupNames, collision_group_bit};

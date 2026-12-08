//! Build-only preflight for the explicitly selected Box2D Web backend.
//! Bounds mirror the pinned Engine component adapters and host ABI.
//! Generic native serialization is deliberately independent of this policy.
use std::collections::BTreeMap;
use serde_json::Value;
use crate::infrastructure::scene_export::SceneExport;

use crate::domain::{Vec3};
use crate::domain::physics::{BOX2D_WEB, CollisionMatrix, class, planar_scale};

fn owner(record: &Value) -> Option<u64> { record["node"]["__id__"].as_u64() }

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
        let a=&self.table[local];
        let mut same=false;
        let connected=match record.get("connectedBody") {
            None | Some(Value::Null) => None,
            Some(value) => {
                let target=value["__id__"].as_u64().and_then(|id|usize::try_from(id).ok())
                    .ok_or("connectedBody: invalid component reference")?;
                same=target==local;
                Some(self.table.get(target).filter(|r|class(r)=="cc.RigidBody2D")
                    .ok_or("connectedBody: expected RigidBody2D component reference")?)
            }
        };
        (BOX2D_WEB.validate_endpoints)(a,connected,same)

    }
}
/// A prefab's final world transform depends on its eventual parent.
/// Only project actual standalone Scene hierarchy; skip incomplete/3D
/// chains and let the Engine runtime enforce its final world geometry.
fn scene_scale(table:&[Value],record:&Value)->Option<[f64;2]>{
    if table.first().map(class)!=Some("cc.SceneAsset"){return None;}
    let mut id=usize::try_from(owner(record)?).ok()?;
    let mut chain=Vec::new();
    let read=|v:&Value|Some(Vec3::new(v["x"].as_f64()?,v["y"].as_f64()?,v["z"].as_f64()?));
    for _ in 0..table.len() {
        let node=table.get(id)?;
        if class(node)=="cc.Scene" {
            chain.reverse();
            return planar_scale(&chain);
        }
        if class(node)!="cc.Node"{return None;}
        chain.push((read(&node["_euler"])?,read(&node["_lscale"])?));
        id=usize::try_from(node["_parent"]["__id__"].as_u64()?).ok()?;
    }
    None // malformed cycle
}
#[cfg(test)]
fn validate_box2d_web(asset: &SceneExport, label: &str) -> Result<(), String> {
    validate_box2d_web_matrix(asset,label,None)
}
pub(super) fn validate_box2d_web_matrix(asset: &SceneExport, label: &str, matrix:Option<&CollisionMatrix>) -> Result<(), String> {
    let bodies=BodyIndex::new(&asset.table);
    for (index,record) in asset.table.iter().enumerate() {
        let kind=class(record);
        let result=(|| {
            if BOX2D_WEB.persistent_joints.contains(&kind) { bodies.validate_joint(record)?; }
            BOX2D_WEB.validate(record)?;
            if let Some(matrix)=matrix {
                if kind=="cc.RigidBody2D" {matrix.validate_body(record)?;}
                if matches!(kind,"cc.BoxCollider2D"|"cc.CircleCollider2D") {
                    let body=owner(record).and_then(|id|bodies.by_node.get(&id));
                    if body.is_some_and(|ids|ids.len()!=1) {return Err("collider has ambiguous local RigidBody2D".into());}
                    matrix.validate_collider(record,body.map(|ids|&asset.table[ids[0]]))?;
                }
            }
            if matches!(kind,"cc.BoxCollider2D"|"cc.CircleCollider2D") {
                if let Some(scale)=scene_scale(&asset.table,record) {
                    (BOX2D_WEB.validate_projected_collider)(record,scale)?;
                }
            }
            Ok::<(),String>(())
        })();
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

    #[test]
    fn current_scene_projection_checks_parent_scale_but_prefab_parent_is_unknown(){
        let mut a=asset(vec![
            json!({"__type__":"cc.SceneAsset"}),
            json!({"__type__":"cc.Scene"}),
            json!({"__type__":"cc.Node","_parent":{"__id__":1},"_euler":{"x":0,"y":0,"z":0},"_lscale":{"x":2,"y":1,"z":1}}),
            json!({"__type__":"cc.Node","_parent":{"__id__":2},"_euler":{"x":0,"y":0,"z":0},"_lscale":{"x":1,"y":1,"z":1}}),
            json!({"__type__":"cc.CircleCollider2D","node":{"__id__":3},"_radius":0.16})
        ]);
        assert!(validate_box2d_web(&a,"Scene").is_ok());
        a.table[2]["_lscale"]["x"]=json!(1);
        assert!(validate_box2d_web(&a,"Scene").unwrap_err().contains("projected half extent"));
        a.table[0]["__type__"]=json!("cc.Prefab");
        assert!(validate_box2d_web(&a,"Prefab").is_ok());
    }

    #[test]
    fn explicit_matrix_applies_to_serialized_scene_and_prefab(){
        let a=asset(vec![
            json!({"__type__":"cc.RigidBody2D","node":{"__id__":5},"_group":4}),
            json!({"__type__":"cc.CircleCollider2D","node":{"__id__":5},"_group":1})
        ]);
        let missing=CollisionMatrix::parse(&json!({"0":1})).unwrap();
        assert!(validate_box2d_web_matrix(&a,"Prefab",Some(&missing)).unwrap_err().contains("collisionMatrix[2]"));
        let matrix=CollisionMatrix::parse(&json!({"2":0})).unwrap();
        assert!(validate_box2d_web_matrix(&a,"Scene",Some(&matrix)).is_ok());
        assert!(validate_box2d_web(&a,"Scene").is_ok());
    }
}

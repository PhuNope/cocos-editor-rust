//! Target-specific preflight for the opt-in Box2D component backend.
//! Generic native serialization preserves all valid Cocos component values;
//! only this selected backend rejects its unsupported Animated body type.
use crate::infrastructure::scene_export::SceneExport;

pub(super) fn validate_box2d_web(asset: &SceneExport, label: &str) -> Result<(), String> {
    for (index, record) in asset.table.iter().enumerate() {
        let class = record["__type__"].as_str().unwrap_or("");
        if class == "cc.RigidBody2D" {
            if let Some(kind) = record.get("_type") {
                if !matches!(kind.as_i64(), Some(0..=2)) {
                    return Err(format!("{label}: component[{index}] {class}.type: selected Box2D backend does not support Animated or unknown body type"));
                }
            }
        }
        if matches!(class, "cc.SpringJoint2D" | "cc.DistanceJoint2D" | "cc.FixedJoint2D" |
            "cc.HingeJoint2D" | "cc.SliderJoint2D" | "cc.WheelJoint2D" | "cc.RelativeJoint2D") {
            let owner = record["node"]["__id__"].as_u64();
            let bodies: Vec<_> = asset.table.iter().enumerate().filter(|(_, body)|
                body["__type__"] == "cc.RigidBody2D" && owner.is_some() && body["node"]["__id__"].as_u64() == owner
            ).collect();
            if bodies.len() != 1 {
                return Err(format!("{label}: component[{index}] {class} requires exactly one local RigidBody2D"));
            }
            if record["connectedBody"]["__id__"].as_u64() == Some(bodies[0].0 as u64) {
                return Err(format!("{label}: component[{index}] {class}.connectedBody cannot reference its own body"));
            }
        }
        // The Mouse adapter chooses a body by point query during input;
        // it does not require a local body or a serialized drag target.
        let bounds = match class {
            "cc.HingeJoint2D" => Some(("_lowerAngle", "_upperAngle", 0.99 * 180.0)),
            "cc.SliderJoint2D" => Some(("_lowerLimit", "_upperLimit", 32000.0)),
            _ => None,
        };
        if let Some((lower_key, upper_key, max)) = bounds {
            let lower = record[lower_key].as_f64().unwrap_or(0.0);
            let upper = record[upper_key].as_f64().unwrap_or(0.0);
            // Native adapters validate the range even when enableLimit is false.
            if lower > upper || lower.abs() > max || upper.abs() > max {
                return Err(format!("{label}: component[{index}] {class}: invalid limit order or range ({lower_key}, {upper_key})"));
            }
        }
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
            assert!(validate_box2d_web(&asset,"Scene").unwrap_err().contains("limit order"));
        }
    }
}


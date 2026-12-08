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
        if class == "cc.SpringJoint2D" {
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
    }
    Ok(())
}

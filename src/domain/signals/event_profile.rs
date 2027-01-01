//! EV9 diagnostic snapshots are read-only, untrusted input; never execute a listener.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
const MAX_BYTES: usize = 256 * 1024;
const SAFE: u64 = 9_007_199_254_740_991;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    pub event_id: String,
    pub listener_id: String,
    pub called: u64,
    pub disabled: u64,
    pub unresolved: u64,
    pub failed: u64,
    pub arguments: u64,
    pub depth: u64,
    pub total_ms: f64,
    pub max_ms: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub version: u8,
    pub dropped: u64,
    pub rows: Vec<Row>,
}
fn id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.:@/-".contains(&b))
}
impl Snapshot {
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.len() > MAX_BYTES { return Err("Profile exceeds 256 KiB".into()); }
        let s: Self = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut seen = BTreeSet::new();
        if s.version != 1 || s.dropped > SAFE || s.rows.len() > 256 || !s.rows.iter().all(|r| {
            (id(&r.event_id) || r.event_id == "$runtime") &&
            (id(&r.listener_id) || r.listener_id == "$runtime" || r.listener_id == "$event") &&
            seen.insert((&r.event_id, &r.listener_id)) &&
            [r.called,r.disabled,r.unresolved,r.failed,r.arguments,r.depth].iter().all(|&n| n <= SAFE) &&
            r.total_ms.is_finite() && r.max_ms.is_finite() && r.total_ms >= r.max_ms &&
            r.total_ms <= SAFE as f64 && r.max_ms >= 0.
        }) { return Err("Invalid profile bounds, identity, version or timing".into()); }
        Ok(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_profile_and_rejections() {
        let raw = r#"{"version":1,"dropped":2,"rows":[{"eventId":"test","listenerId":"row","called":4,"disabled":0,"unresolved":0,"failed":1,"arguments":0,"depth":0,"totalMs":2.5,"maxMs":1.2}]}"#;
        let v = Snapshot::parse(raw).unwrap();
        assert_eq!(v.rows[0].called, 4);
        assert_eq!(Snapshot::parse(&serde_json::to_string(&v).unwrap()).unwrap(), v);
        for bad in [raw.replace("\"version\":1", "\"version\":2"),raw.replace("\"maxMs\":1.2", "\"maxMs\":3"),raw.replace("\"row\"", "\"bad id\""),raw.replace("\"called\":4", "\"called\":9007199254740992"),raw.replace("\"called\":4", "\"called\":4,\"payload\":true")] {
            assert!(Snapshot::parse(&bad).is_err());
        }
        let mut duplicate = v.clone(); duplicate.rows.push(v.rows[0].clone());
        assert!(Snapshot::parse(&serde_json::to_string(&duplicate).unwrap()).is_err());
        assert!(Snapshot::parse(&" ".repeat(MAX_BYTES+1)).is_err());
    }
}

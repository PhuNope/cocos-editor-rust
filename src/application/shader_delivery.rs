//! Deterministic shader delivery plan, independent of filesystem and UI.
//! Package demand is based on actual discovery consumers, not effect ownership.
use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use super::semantic_generation::valid_fingerprint;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageDelivery {
    pub id: String,
    pub phase: String,
    pub dependencies: Vec<String>,
    pub direct_groups: Vec<String>,
    pub required_groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeliveryPlan {
    pub packages: Vec<PackageDelivery>,
    pub boot_groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeliveryGroup {
    pub group_key: String,
    /// Relative bundle file name -> content-addressed object SHA-256.
    pub files: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderDeliveryManifest {
    pub version: u32,
    pub status: String,
    pub target: String,
    pub toolchain_sha256: String,
    pub source_index_sha256: String,
    pub discovery_sha256: String,
    pub build_qualified: bool,
    pub runtime_qualified: bool,
    pub plan: DeliveryPlan,
    pub groups: Vec<DeliveryGroup>,
    /// Includes the original aggregate index/discovery metadata.
    pub objects: BTreeMap<String, u64>,
    pub unique_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShaderDeliveryReport {
    pub out_dir: std::path::PathBuf,
    pub manifest_sha256: String,
    pub package_count: usize,
    pub boot_group_count: usize,
    pub group_count: usize,
    pub unique_object_count: usize,
    pub unique_bytes: u64,
}

fn token(v: &Value) -> Result<String, String> {
    let s = v.as_str().ok_or("Missing package identity")?;
    if s.is_empty() || s.len() > 128 || !s.bytes().all(|b|
        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':' | b'/')) {
        return Err("Invalid package identity".into());
    }
    Ok(s.to_owned())
}

fn tokens(v: &Value, max: usize) -> Result<BTreeSet<String>, String> {
    let values = v.as_array().filter(|a| a.len() <= max).ok_or("Invalid package list")?;
    let result = values.iter().map(token).collect::<Result<BTreeSet<_>, _>>()?;
    if result.len() != values.len() { return Err("Duplicate package identity".into()); }
    Ok(result)
}

fn visit(id: &str, graph: &BTreeMap<String, BTreeSet<String>>,
    active: &mut BTreeSet<String>, done: &mut BTreeSet<String>) -> Result<(), String> {
    if done.contains(id) { return Ok(()); }
    if !active.insert(id.into()) { return Err("Package dependency cycle".into()); }
    for dep in graph.get(id).ok_or("Unknown package dependency")? {
        visit(dep, graph, active, done)?;
    }
    active.remove(id);
    done.insert(id.into());
    Ok(())
}

fn closure(graph: &BTreeMap<String, BTreeSet<String>>, roots: &BTreeSet<String>) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    let mut stack: Vec<_> = roots.iter().cloned().collect();
    while let Some(id) = stack.pop() {
        if result.insert(id.clone()) {
            stack.extend(graph[&id].iter().cloned());
        }
    }
    result
}

/// Input is discovery from a receipt-verified aggregate. Check the graph
/// independently; package names remain opaque IDs and never become paths.
pub fn plan_delivery(discovery: &Value) -> Result<DeliveryPlan, String> {
    let request = &discovery["request"];
    let packages = request["packages"].as_array().filter(|p| p.len() <= 512)
        .ok_or("Invalid delivery package count")?;
    let mut graph = BTreeMap::new();
    for package in packages {
        if graph.insert(token(&package["id"])?, tokens(&package["dependencies"], 128)?).is_some() {
            return Err("Duplicate delivery package".into());
        }
    }
    let mut done = BTreeSet::new();
    for id in graph.keys() { visit(id, &graph, &mut BTreeSet::new(), &mut done)?; }
    let boot = tokens(&request["boot"], 512)?;
    let demand = tokens(&request["onDemand"], 512)?;
    let roots = boot.union(&demand).cloned().collect::<BTreeSet<_>>();
    if roots.iter().any(|id| !graph.contains_key(id)) { return Err("Unknown delivery root".into()); }
    let eager = closure(&graph, &boot);
    let selected = closure(&graph, &roots);
    let mut direct: BTreeMap<String, BTreeSet<String>> =
        selected.iter().map(|id| (id.clone(), BTreeSet::new())).collect();
    let mut group_keys = BTreeSet::new();
    let mut uses = 0usize;
    let groups = discovery["groups"].as_array().filter(|g| !g.is_empty() && g.len() <= 256)
        .ok_or("Invalid delivery group count")?;
    for group in groups {
        let key = group["key"].as_str().filter(|s| valid_fingerprint(s)).ok_or("Invalid delivery group key")?;
        if !group_keys.insert(key) { return Err("Duplicate delivery group".into()); }
        let owner = token(&group["owner"])?;
        let consumers = group["consumers"].as_array().filter(|c| !c.is_empty()).ok_or("Missing delivery consumers")?;
        for consumer in consumers {
            uses += 1;
            if uses > 8192 { return Err("Delivery consumer budget exceeded".into()); }
            let id = token(&consumer["package"])?;
            let entry = direct.get_mut(&id).ok_or("Consumer package is not selected")?;
            if !closure(&graph, &BTreeSet::from([id])).contains(&owner) {
                return Err("Consumer cannot reach effect owner".into());
            }
            entry.insert(key.to_owned());
        }
    }
    let mut result = Vec::new();
    let mut boot_groups = BTreeSet::new();
    for id in selected {
        let required = closure(&graph, &BTreeSet::from([id.clone()])).iter()
            .flat_map(|dep| direct[dep].iter().cloned()).collect::<BTreeSet<_>>();
        if eager.contains(&id) { boot_groups.extend(required.iter().cloned()); }
        result.push(PackageDelivery {
            phase: if eager.contains(&id) { "boot" } else { "on-demand" }.into(),
            dependencies: graph[&id].iter().cloned().collect(),
            direct_groups: direct[&id].iter().cloned().collect(),
            required_groups: required.into_iter().collect(),
            id,
        });
    }
    Ok(DeliveryPlan { packages: result, boot_groups: boot_groups.into_iter().collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture() -> Value {
        json!({"request":{"boot":["core"],"onDemand":["dlc"],"packages":[
            {"id":"dlc","dependencies":["shared"]},{"id":"core","dependencies":["shared"]},
            {"id":"shared","dependencies":[]},{"id":"unused","dependencies":[]}]},
            "groups":[{"key":"a".repeat(64),"owner":"shared","consumers":[{"package":"core"},{"package":"dlc"}]},
            {"key":"b".repeat(64),"owner":"shared","consumers":[{"package":"dlc"}]},
            {"key":"c".repeat(64),"owner":"shared","consumers":[{"package":"shared"}]}]})
    }
    #[test]
    fn package_demand_does_not_promote_dlc_only_shader_to_boot() {
        let plan = plan_delivery(&fixture()).unwrap();
        assert_eq!(plan.boot_groups, vec!["a".repeat(64), "c".repeat(64)]);
        let dlc = plan.packages.iter().find(|p| p.id == "dlc").unwrap();
        assert_eq!(dlc.phase, "on-demand");
        assert_eq!(dlc.required_groups, vec!["a".repeat(64), "b".repeat(64), "c".repeat(64)]);
        assert_eq!(plan.packages.len(), 3);
        let mut reordered = fixture();
        reordered["request"]["packages"].as_array_mut().unwrap().reverse();
        reordered["groups"].as_array_mut().unwrap().reverse();
        assert_eq!(plan_delivery(&reordered).unwrap(), plan);
    }
    #[test]
    fn rejects_invalid_graph_and_consumer_reachability() {
        let mut v = fixture();
        v["request"]["packages"][2]["dependencies"] = json!(["dlc"]);
        assert!(plan_delivery(&v).is_err());
        let mut v = fixture();
        v["groups"][0]["owner"] = json!("unused");
        assert!(plan_delivery(&v).is_err());
        let mut v = fixture();
        v["groups"][0]["consumers"][0]["package"] = json!("unused");
        assert!(plan_delivery(&v).is_err());
    }
}

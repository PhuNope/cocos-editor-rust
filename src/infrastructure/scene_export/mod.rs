//! Native Cocos 3.8 dynamic object table. Never mutates the editor scene.
mod graph;
pub mod prefab;
mod values;
pub mod managed;
pub mod registry;

use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use crate::domain::{Scene, Vec3};
use graph::Graph;
use registry::{ExportResolver, FieldRule};
use values::Encoder;

const MAPPING: &str = include_str!("../../../data/export/cocos38-mapping.json");
const PHYSICS_MAPPING: &str = include_str!("../../../data/export/physics2d-mapping.json");
const GLOBALS: &str = include_str!("../../../data/export/cocos38-scene-globals.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub path: String,
    pub message: String,
}
impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}
impl std::error::Error for Diagnostic {}
pub(super) fn error(path: impl Into<String>, message: impl Into<String>) -> Diagnostic {
    Diagnostic { path: path.into(), message: message.into() }
}

#[derive(Debug)]
pub struct SceneExport {
    pub table: Vec<Json>,
    pub warnings: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Mapping {
    version: u32,
    components: BTreeMap<String, BTreeMap<String, FieldRule>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkPolicy {
    #[default]
    Reject,
    Flatten,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AssetKind { Scene, Prefab }

pub fn export_scene(scene: &Scene, namespace: &str, resolver: &dyn ExportResolver) -> Result<SceneExport, Diagnostic> {
    export_scene_with_policy(scene, namespace, resolver, LinkPolicy::Reject)
}

pub fn export_scene_with_policy(scene: &Scene, namespace: &str, resolver: &dyn ExportResolver, links: LinkPolicy) -> Result<SceneExport, Diagnostic> {
    export_graph(scene, namespace, resolver, AssetKind::Scene, links)
}

fn export_graph(scene: &Scene, namespace: &str, resolver: &dyn ExportResolver, kind: AssetKind, links: LinkPolicy) -> Result<SceneExport, Diagnostic> {
    if resolver.semantic().is_none(){crate::domain::semantic::managed_authoring::reject_scene(scene).map_err(|e|error("scene.managed_graph",e))?;}
    if !scene.runtime_ui.is_empty(){return Err(error("scene.runtime_ui","Managed runtime UI metadata requires supported V2 playback; native export not qualified"));}
    if !scene.animation.is_empty(){return Err(error("scene.animation","Timeline requires managed V2 animation playback; native export is not qualified"));}
    let mut mapping: Mapping = serde_json::from_str(MAPPING).map_err(|e| error("mapping", e.to_string()))?;
    let physics: Mapping = serde_json::from_str(PHYSICS_MAPPING).map_err(|e| error("physics mapping", e.to_string()))?;
    if mapping.version != 1 || physics.version != 1 { return Err(error("mapping", "unsupported mapping version")); }
    for (class, fields) in physics.components {
        if mapping.components.insert(class, fields).is_some() { return Err(error("mapping", "duplicate built-in mapping")); }
    }
    let graph = Graph::allocate(scene)?;
    let mut table = vec![Json::Null; graph.count];
    let mut warnings = Vec::new();
    let root = scene.node(scene.root).ok_or_else(|| error("scene.root", "missing root"))?;
    if kind == AssetKind::Scene && (!root.active || root.position != Vec3::ZERO || root.rotation != Vec3::ZERO || root.scale != Vec3::ONE
        || !root.components.is_empty() || root.prefab.is_some()) {
        return Err(error("scene.root", "synthetic root must be active, identity TRS, and have no components/prefab link"));
    }
    table[0] = match kind {
        AssetKind::Scene => json!({"__type__":"cc.SceneAsset","_name":scene.name,"_objFlags":0,"_native":"","scene":reference(1)}),
        AssetKind::Prefab => json!({"__type__":"cc.Prefab","_name":scene.name,"_objFlags":0,"_native":"","data":reference(1),
            "optimizationPolicy":0,"asyncLoadAssets":false,"persistent":false}),
    };
    let globals_index = table.len();
    for id in &graph.order {
        let node = scene.node(*id).ok_or_else(|| error("scene", "missing node after allocation"))?;
        let path = format!("node[{}]", id.0);
        if let Some(link) = &node.prefab {
            if links == LinkPolicy::Reject { return Err(error(&path, "prefab instance links require explicit flattening")); }
            if link.root { warnings.push(error(&path, format!("flattened prefab instance {} (snapshot; native inheritance not retained)", link.asset))); }
        }
        if !node.tag.is_empty() { warnings.push(error(&path, format!("editor tag '{}' has no native mapping", node.tag))); }
        let children: Vec<_> = node.children.iter().map(|id| reference(graph.nodes[id])).collect();
        let components: Vec<_> = node.components.iter().map(|c| reference(graph.components[&c.id])).collect();
        let index = graph.nodes[id];
        if kind == AssetKind::Scene && *id == scene.root {
            table[index] = json!({"__type__":"cc.Scene","_name":scene.name,"_objFlags":0,"_parent":null,
                "_children":children,"_active":true,"_components":[],"_prefab":null,"autoReleaseAssets":false,
                "_globals":reference(globals_index),"_id":crate::domain::asset::runtime_scene_node_uuid(namespace,*id)});
            continue;
        }
        let layer = u32::try_from(node.layer).map_err(|_| error(&path,"layer must be a u32 mask"))?;
        let prefab_info = if kind == AssetKind::Prefab {
            let info = table.len();
            table.push(json!({"__type__":"cc.PrefabInfo","root":reference(1),"asset":reference(0),
                "fileId":stable_id(namespace,"prefab-node",id.0)}));
            reference(info)
        } else { Json::Null };
        table[index] = json!({"__type__":"cc.Node","_name":node.name,"_objFlags":0,
            "_parent":node.parent.map(|p|reference(graph.nodes[&p])),"_children":children,"_active":node.active,
            "_components":components,"_prefab":prefab_info,"_lpos":vec3(node.position,&path)?,
            "_lrot":quaternion(node.rotation,&path)?,"_lscale":vec3(node.scale,&path)?,
            "_euler":vec3(node.rotation,&path)?,"_layer":layer,"_id":if kind == AssetKind::Prefab { String::new() } else { crate::domain::asset::runtime_scene_node_uuid(namespace,*id) }});
        for component in &node.components {
            let cpath = format!("{path}.component[{}:{}]", component.id.0, component.type_id);
            let managed=component.props.contains_key(crate::domain::semantic::managed_authoring::SLOT);
            let builtin_event=managed&&crate::domain::signals::event_authoring::builtin_host(&component.type_id);
            let (class_id, fields) = if builtin_event{
                (component.type_id.clone(),Some(mapping.components.get(&component.type_id).ok_or_else(||error(&cpath,"Unsupported EV4 native component mapping"))?))
            } else if managed {
                (managed::runtime_class(resolver,&component.type_id),None)
            } else if let Some(fields) = mapping.components.get(&component.type_id) {
                (component.type_id.clone(), Some(fields))
            } else if component.type_id.starts_with("cc.") {
                return Err(error(&cpath, "unsupported built-in component"));
            } else {
                let class = resolver.class(&component.type_id).ok_or_else(|| error(&cpath,"unregistered script class; configure runtime class ID and field map"))?;
                (class.class_id.clone(), Some(&class.fields))
            };
            if class_id.trim().is_empty() { return Err(error(&cpath,"empty runtime class ID")); }
            let component_info = if kind == AssetKind::Prefab {
                let info = table.len();
                table.push(json!({"__type__":"cc.CompPrefabInfo","fileId":stable_id(namespace,"prefab-component",component.id.0)}));
                reference(info)
            } else { Json::Null };
            let mut record = json!({"__type__":class_id,"_name":"","_objFlags":0,"node":reference(index),
                "_enabled":component.enabled,"__prefab":component_info,"_id":if kind == AssetKind::Prefab { String::new() } else { stable_id(namespace,"component",component.id.0) }});
            let encoder = Encoder { scene, graph: &graph, resolver };
            // S4 graph is authoritative; legacy props are editor recovery
            // data and are never also applied by native deserialization.
            let props=if builtin_event{
                    use crate::domain::signals;
                    let mut ordinary=component.props.clone();
                    ordinary.remove(crate::domain::semantic::managed_authoring::SLOT);
                    if !signals::decode(ordinary.get(signals::PROPERTY)).map_err(|e|error(&cpath,e))?.is_empty(){
                        return Err(error(&cpath,"EV4 typed events require explicit EV7 migration of legacy Button Signals"));
                    }
                    let mut result=encoder.fields(&ordinary,fields.expect("audited native mapping"),&cpath)?;
                    for (key,value) in managed::fields(&component.props,&component.type_id,crate::domain::semantic::managed_document::OwnerScope::Scene,Some(component.id),None,Some((scene,&graph)),resolver,&cpath)?{
                        if result.insert(key,value).is_some(){return Err(error(&cpath,"EV4 native field collision"));}
                    }
                    result
                }else if managed{managed::fields(&component.props,&component.type_id,crate::domain::semantic::managed_document::OwnerScope::Scene,Some(component.id),None,Some((scene,&graph)),resolver,&cpath)?}
                else{encoder.fields(&component.props,fields.expect("ordinary mapping"),&cpath)?};
            let obj = record.as_object_mut().expect("component record");
            for (key,value) in props {
                if obj.contains_key(&key) { return Err(error(&cpath,format!("field mapping overwrites reserved key {key}"))); }
                obj.insert(key,value);
            }
            for field in ["cameraComponent","spriteFrame"] {
                if matches!(component.type_id.as_str(),"cc.Canvas"|"cc.Sprite")
                    && matches!(component.props.get(field), Some(crate::domain::Value::Node(None)|crate::domain::Value::Asset(None)|crate::domain::Value::Null)) {
                    warnings.push(error(format!("{cpath}.{field}"),"null runtime reference; component may not render"));
                }
            }
            table[graph.components[&component.id]] = record;
        }
    }
    if kind == AssetKind::Scene {
        let mut globals: Vec<Json> = serde_json::from_str(GLOBALS).map_err(|e| error("globals",e.to_string()))?;
        for item in &mut globals { offset_refs(item, globals_index)?; }
        table.extend(globals);
    }
    Ok(SceneExport { table, warnings })
}

fn reference(index: usize) -> Json { json!({"__id__":index}) }
fn stable_id(namespace: &str, kind: &str, id: u64) -> String {
    crate::domain::asset::uuid_for_url(&format!("{namespace}#{kind}:{id}"))
}
fn finite(n: f64, path: &str) -> Result<f64, Diagnostic> {
    if n.is_finite() { Ok(n) } else { Err(error(path,"non-finite number")) }
}
fn vec3(v: Vec3, path: &str) -> Result<Json, Diagnostic> {
    Ok(json!({"__type__":"cc.Vec3","x":finite(v.x,path)?,"y":finite(v.y,path)?,"z":finite(v.z,path)?}))
}
fn quaternion(v: Vec3, path: &str) -> Result<Json, Diagnostic> {
    let (sx,cx) = (finite(v.x,path)?.to_radians()*0.5).sin_cos();
    let (sy,cy) = (finite(v.y,path)?.to_radians()*0.5).sin_cos();
    let (sz,cz) = (finite(v.z,path)?.to_radians()*0.5).sin_cos();
    Ok(json!({"__type__":"cc.Quat","x":sx*cy*cz+cx*sy*sz,"y":cx*sy*cz+sx*cy*sz,
        "z":cx*cy*sz-sx*sy*cz,"w":cx*cy*cz-sx*sy*sz}))
}
fn offset_refs(value: &mut Json, offset: usize) -> Result<(), Diagnostic> {
    match value {
        Json::Object(obj) => {
            if let Some(id) = obj.get_mut("__id__") {
                let i = id.as_u64().ok_or_else(||error("globals","invalid template reference"))?;
                *id = json!(i + offset as u64);
            }
            for value in obj.values_mut() { offset_refs(value,offset)?; }
        }
        Json::Array(items) => for item in items { offset_refs(item,offset)?; },
        _ => {}
    }
    Ok(())
}

//! Bound project data only. No project shader code or file paths enter the game.
use super::{
    game_render_objects,
    scene_export::{SceneExport, registry::ProjectRegistry},
    shader_catalog::resolve_file,
    web_compilation::read_plain,
};
use crate::domain::{
    NodeId, Scene, Value,
    asset::{AssetInfo, uuid_for_url},
};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) const TYPE: &str = "cc.MeshRenderer";
const DEFAULT: i64 = 1 << 30;
const MESH_LIMIT: u64 = 512 * 1024;
const MATERIAL_LIMIT: u64 = 4096;

#[derive(Clone, PartialEq)]
pub(super) struct Selection {
    owner: NodeId,
    child: usize,
    mesh: String,
    material: String,
}

pub(super) fn selection(scene: &Scene) -> Result<Vec<Selection>, String> {
    let mut selected = Vec::new();
    for node in scene.nodes().filter(|n| n.component(TYPE).is_some()) {
        if selected.len() == 64 {
            return Err("Camera V2 supports up to 64 static mesh owners".into());
        }
        selected.push(select_owner(scene, node)?);
    }
    selected.sort_by_key(|s| s.child);
    Ok(selected)
}

fn select_owner(scene: &Scene, node: &crate::domain::Node) -> Result<Selection, String> {
    let renderer = node.component(TYPE).ok_or("Missing mesh")?;
    let visibility = scene
        .nodes()
        .find_map(|n| n.component("cc.Camera"))
        .and_then(|c| c.get("visibility"));
    if node.parent != Some(scene.root)
        || node.components.len() != 1
        || !node.active
        || !renderer.enabled
        || node.layer != DEFAULT
        || !matches!(visibility,Some(Value::Int(v)) if v & DEFAULT != 0)
        || !matches!(
            renderer.get("shadowCastingMode"),
            None | Some(Value::Enum(0))
        )
        || renderer
            .props
            .keys()
            .any(|k| !matches!(k.as_str(), "mesh" | "materials" | "shadowCastingMode"))
    {
        return Err("Camera V2 requires an active DEFAULT root child per renderer with only MeshRenderer, visible and shadows off".into());
    }
    let child = scene
        .node(scene.root)
        .and_then(|n| n.children.iter().position(|&id| id == node.id))
        .ok_or("Detached mesh owner")?;
    let Some(Value::Asset(Some(mesh))) = renderer.get("mesh") else {
        return Err("Assign a .mesh asset".into());
    };
    let Some(Value::Array(slots)) = renderer.get("materials") else {
        return Err("Missing mesh Material".into());
    };
    let [Value::Asset(Some(material))] = slots.as_slice() else {
        return Err("Assign exactly one mesh Material".into());
    };
    if mesh.is_empty() || material.is_empty() || material == mesh {
        return Err("Invalid mesh references".into());
    }
    Ok(Selection {
        owner: node.id,
        child,
        mesh: mesh.clone(),
        material: material.clone(),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mesh {
    positions: Vec<f32>,
    indices: Vec<u16>,
    colors: Vec<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Material {
    tint: [u8; 3],
}

#[derive(Clone)]
pub(super) struct Source {
    root: PathBuf,
    selection: Vec<Selection>,
    meshes: BTreeMap<String, String>,
    materials: BTreeMap<String, String>,
}

impl Source {
    pub(super) fn resolve(
        scene: &Scene,
        root: &Path,
        assets: &[AssetInfo],
    ) -> Result<Option<Self>, String> {
        let selection = selection(scene)?;
        if selection.is_empty() {
            return Ok(None);
        };
        let lookup =
            |id: &str, kind: &str, extension: &str, limit: u64| -> Result<String, String> {
                let mut matches = assets.iter().filter(|a| a.uuid == id);
                let entry = matches.next().ok_or("Missing mesh dependency")?;
                if matches.next().is_some()
                    || entry.is_dir
                    || entry.editor_only
                    || entry.asset_type != kind
                    || entry.size > limit
                    || uuid_for_url(&entry.url) != id
                    || !entry.url.to_ascii_lowercase().ends_with(extension)
                {
                    return Err(format!(
                        "Expected one runtime {extension} asset within budget"
                    ));
                }
                Ok(entry
                    .url
                    .strip_prefix("db://assets/")
                    .ok_or("Invalid mesh URL")?
                    .into())
            };
        let mut meshes = BTreeMap::new();
        let mut materials = BTreeMap::new();
        for item in &selection {
            if !meshes.contains_key(&item.mesh) {
                meshes.insert(
                    item.mesh.clone(),
                    lookup(&item.mesh, "model", ".mesh", MESH_LIMIT)?,
                );
            }
            if !materials.contains_key(&item.material) {
                materials.insert(
                    item.material.clone(),
                    lookup(&item.material, "material", ".mtl", MATERIAL_LIMIT)?,
                );
            }
            if meshes.len() > 16 || materials.len() > 16 {
                return Err("Camera V2 supports 16 distinct meshes and 16 materials".into());
            }
        }
        Ok(Some(Self {
            root: root.join("assets"),
            meshes,
            materials,
            selection,
        }))
    }

    fn geometry(&self, id: &str, path: &str) -> Result<serde_json::Value, String> {
        let mesh: Mesh =
            serde_json::from_slice(&read_plain(&resolve_file(&self.root, path)?, MESH_LIMIT)?)
                .map_err(|e| format!("Invalid triangle mesh: {e}"))?;
        let count = mesh.positions.len();
        if !(9..=4096 * 3).contains(&count)
            || count % 3 != 0
            || mesh.colors.len() != count
            || mesh
                .positions
                .iter()
                .any(|p| !p.is_finite() || p.abs() > 10000.)
            || !(3..=8192 * 3).contains(&mesh.indices.len())
            || mesh.indices.len() % 3 != 0
            || mesh.indices.iter().any(|&i| usize::from(i) >= count / 3)
        {
            return Err("Invalid triangle mesh bounds, colors or indices".into());
        }
        Ok(
            json!({"uuid":id,"positions":mesh.positions,"indices":mesh.indices,"colors":mesh.colors}),
        )
    }

    fn packet(&self) -> Result<(&'static str, serde_json::Value), String> {
        let mut meshes = Vec::new();
        let mut materials = Vec::new();
        for (id, path) in &self.meshes {
            meshes.push(self.geometry(id, path)?);
        }
        for (id, path) in &self.materials {
            let material: Material = serde_json::from_slice(&read_plain(
                &resolve_file(&self.root, path)?,
                MATERIAL_LIMIT,
            )?)
            .map_err(|e| format!("Invalid mesh Material: {e}"))?;
            materials.push(json!({"uuid":id,"tint":material.tint}));
        }
        if let [only] = self.selection.as_slice() {
            return Ok((
                "meshV1",
                json!({"child":only.child,"mesh":meshes[0],"material":materials[0]}),
            ));
        }
        let bindings = self
            .selection
            .iter()
            .map(|item| json!({"child":item.child,"mesh":item.mesh,"material":item.material}))
            .collect::<Vec<_>>();
        Ok((
            "meshV2",
            json!({"bindings":bindings,"meshes":meshes,"materials":materials}),
        ))
    }
}

pub(super) fn export(
    scene: &Scene,
    namespace: &str,
    registry: &ProjectRegistry,
    source: Option<&Source>,
) -> Result<SceneExport, String> {
    match (selection(scene)?, source) {
        (items, None) if items.is_empty() => {
            game_render_objects::export(scene, namespace, registry)
        }
        (items, Some(source)) if items == source.selection => {
            let mut native = scene.clone();
            for binding in items {
                native
                    .node_mut(binding.owner)
                    .ok_or("Missing mesh owner")?
                    .components
                    .retain(|c| c.type_id != TYPE);
            }
            let mut result = game_render_objects::export(&native, namespace, registry)?;
            let (key, packet) = source.packet()?;
            result.table[0][key] = packet;
            Ok(result)
        }
        _ => Err("Missing or stale mesh snapshot".into()),
    }
}

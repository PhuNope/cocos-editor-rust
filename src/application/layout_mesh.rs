//! Asset-bound indexed mesh geometry for the native selection plan.
//! The asset repository provides bounded bytes; no filesystem access here.
use std::collections::BTreeMap;
use crate::domain::{NodeId, Value, asset::AssetInfo, static_mesh::{MESH_LIMIT,StaticMesh,MeshBounds}};
use super::EditorContext;

struct MeshInput {
    info: AssetInfo,
    modified: Option<u64>,
    bytes: Vec<u8>,
    geometry: StaticMesh,
}

pub(super) struct MeshLayoutSources {
    inputs: BTreeMap<String,MeshInput>,
    offsets: BTreeMap<NodeId,MeshBounds>,
}

fn resolve<'a>(ctx: &'a EditorContext, id: &str) -> Result<&'a AssetInfo,String> {
    let mut matches=ctx.assets.iter().filter(|asset| asset.uuid==id);
    let asset=matches.next().ok_or("Assigned mesh asset is missing")?;
    if matches.next().is_some() || asset.is_dir || asset.editor_only || asset.asset_type!="model"
        || asset.size>MESH_LIMIT || ctx.assets_repo().identity_for_url(&asset.url)?!=id
        || !asset.url.starts_with("db://assets/") || !asset.url.to_ascii_lowercase().ends_with(".mesh")
    {
        return Err("Expected one runtime .mesh asset within budget".into());
    }
    Ok(asset)
}

impl MeshLayoutSources {
    pub(super) fn capture(ctx: &EditorContext, selected: &[NodeId]) -> Result<Self,String> {
        let mut inputs=BTreeMap::<String,MeshInput>::new();
        let mut offsets=BTreeMap::new();
        for &id in selected {
            let node=ctx.scene.node(id).ok_or("Missing mesh owner")?;
            let Some(Value::Asset(Some(uuid)))=node.component("cc.MeshRenderer").and_then(|c|c.get("mesh")) else {
                return Err(format!("Assign a mesh asset to {}",node.name));
            };
            if !inputs.contains_key(uuid) {
                if inputs.len()==16 { return Err("Layout supports at most 16 distinct mesh assets".into()); }
                let info=resolve(ctx,uuid)?.clone();
                let modified=ctx.assets_repo().modified(&info.url);
                let bytes=ctx.assets_repo().read_mesh_bytes(&info.url)?;
                let geometry=StaticMesh::parse(&bytes)?;
                inputs.insert(uuid.clone(),MeshInput {info,modified,bytes,geometry});
            }
            let bounds=inputs[uuid].geometry.xy_bounds(node.scale,node.rotation)?;
            // Both relative and translated bounds must be representable.
            bounds.translated(node.position)?;
            offsets.insert(id,bounds);
        }
        Ok(Self {inputs,offsets})
    }

    pub(super) fn offset(&self, id: NodeId) -> MeshBounds { self.offsets[&id] }

    pub(super) fn is_current(&self, ctx: &EditorContext) -> bool {
        self.inputs.iter().all(|(uuid,input)| resolve(ctx,uuid).is_ok_and(|info| info==&input.info)
            &&ctx.assets_repo().modified(&input.info.url)==input.modified)
    }

    pub(super) fn verify_bytes(&self, ctx: &EditorContext) -> Result<(),String> {
        for input in self.inputs.values() {
            if ctx.assets_repo().read_mesh_bytes(&input.info.url)? != input.bytes {
                return Err("Mesh geometry changed after preview; preview again".into());
            }
        }
        Ok(())
    }
}

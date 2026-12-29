//! Native import preflight and export for committed WebGL2 viewer layout v1.
//! No file I/O, no automatic save, and no runtime-to-editor name fallback.

use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};

use crate::domain::{NodeId, Scene, Vec3, static_mesh::MeshBounds};
use super::layout_mesh::MeshLayoutSources;
use crate::domain::asset::runtime_scene_node_uuid;
use super::{EditorContext, commands::{Batch, Command, NodeField, SetNodeField}};

pub const MAX_LAYOUT_BYTES: usize = 1024 * 1024;
const MAX_OWNERS: usize = 64;
const DEFAULT_LAYER: i64 = 1 << 30;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    uuid: String,
    name: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Position {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Owner {
    uuid: String,
    name: String,
    position: Position,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    format: String,
    version: u32,
    space: String,
    scene: Identity,
    nodes: Vec<Owner>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutChange {
    pub node: NodeId,
    pub name: String,
    pub before: Vec3,
    pub after: Vec3,
}

/// Read-only preview, bound to the exact authored scene state and history
/// generation. A scene switch, another command or playback invalidates it.
pub struct LayoutImportPlan {
    scene_url: String,
    snapshot: Scene,
    history_version: u64,
    owner_count: usize,
    changes: Vec<LayoutChange>,
    invalidated: bool,
}

fn editor_ready(ctx: &EditorContext) -> bool {
    !ctx.playing && !ctx.runtime_reserved() && !ctx.build_busy()
        && !ctx.packages_busy() && ctx.prefab_edit_url().is_none()
}

fn expected_owners(scene: &Scene, namespace: &str) -> Result<BTreeMap<String, NodeId>, String> {
    let root = scene.node(scene.root).ok_or("Scene root is missing")?;
    if !root.active || root.parent.is_some() || root.position != Vec3::ZERO
        || root.rotation != Vec3::ZERO || root.scale != Vec3::ONE
        || !root.components.is_empty() || root.prefab.is_some()
    {
        return Err("Layout requires an active identity scene root".into());
    }
    let mut result = BTreeMap::new();
    let mut child_ids = BTreeSet::new();
    for &id in &root.children {
        if !child_ids.insert(id) || scene.node(id).is_none() {
            return Err("Scene root children are invalid".into());
        }
    }
    // Scope v1 to the same static, direct root mesh-owner model as the
    // qualified viewer. Leaves avoid implicitly moving unrelated children.
    for node in scene.nodes() {
        let Some(renderer) = node.component("cc.MeshRenderer") else { continue };
        if node.parent != Some(scene.root) || !child_ids.contains(&node.id)
            || !node.active || !renderer.enabled || node.components.len() != 1
            || node.layer != DEFAULT_LAYER || node.prefab.is_some() || !node.children.is_empty()
        {
            return Err(format!("Unsupported mesh owner: {}", node.name));
        }
        if result.len() == MAX_OWNERS {
            return Err("Too many mesh owners".into());
        }
        let uuid = runtime_scene_node_uuid(namespace, node.id);
        if result.insert(uuid, node.id).is_some() {
            return Err("Duplicate runtime UUID".into());
        }
    }
    if result.is_empty() {
        return Err("No eligible mesh owners in the open scene".into());
    }
    Ok(result)
}

/// Serialize the current authored scene, never the pending import preview.
/// No command, history change, selection change or scene save is performed.
pub fn export_layout(ctx: &EditorContext) -> Result<String, String> {
    if !editor_ready(ctx) {
        return Err("Stop preview/build and exit Prefab Edit before exporting".into());
    }
    let namespace = ctx.scene_url.as_deref().ok_or("Open a saved scene first")?;
    if !namespace.starts_with("db://assets/") || !namespace.ends_with(".scene") {
        return Err("Open a saved project scene first".into());
    }
    let scene = &ctx.scene;
    let expected = expected_owners(scene, namespace)?;
    if scene.name.trim().is_empty() {
        return Err("Missing layout scene name".into());
    }
    // Keep array ordering stable by authored node ID, even when UUID order differs.
    let mut owners: Vec<_> = expected.into_iter().collect();
    owners.sort_by_key(|(_, id)| *id);
    let mut nodes = Vec::with_capacity(owners.len());
    for (uuid, id) in owners {
        let node = scene.node(id).ok_or("Missing mesh owner")?;
        if node.name.trim().is_empty() {
            return Err("Missing mesh owner name".into());
        }
        let Vec3 { x, y, z } = node.position;
        if !valid_position(x, y, z) {
            return Err(format!("Layout position is not a finite Float32-range number: {}", node.name));
        }
        nodes.push(Owner { uuid, name: node.name.clone(), position: Position { x, y, z } });
    }
    let doc = Layout {
        format: "cocos-rust-layout".into(), version: 1, space: "world".into(),
        scene: Identity { uuid: runtime_scene_node_uuid(namespace, scene.root), name: scene.name.clone() },
        nodes,
    };
    let mut json = serde_json::to_string_pretty(&doc).map_err(|e| format!("Cannot serialize layout: {e}"))?;
    json.push('\n');
    if json.len() > MAX_LAYOUT_BYTES {
        return Err("Layout exceeds 1 MiB".into());
    }
    Ok(json)
}

fn valid_position(x: f64, y: f64, z: f64) -> bool {
    [x, y, z].into_iter().all(|n| n.is_finite() && (n as f32).is_finite())
}

impl LayoutImportPlan {
    pub fn prepare(ctx: &EditorContext, json: &str) -> Result<Self, String> {
        if !editor_ready(ctx) {
            return Err("Stop preview/build and exit Prefab Edit before importing".into());
        }
        let namespace = ctx.scene_url.as_deref().ok_or("Open a saved scene first")?;
        if !namespace.starts_with("db://assets/") || !namespace.ends_with(".scene") {
            return Err("Open a saved project scene first".into());
        }
        if json.len() > MAX_LAYOUT_BYTES {
            return Err("Layout exceeds 1 MiB".into());
        }
        let doc: Layout = serde_json::from_str(json).map_err(|e| format!("Invalid layout JSON: {e}"))?;
        if doc.format != "cocos-rust-layout" || doc.version != 1 || doc.space != "world" {
            return Err("Unsupported format, version or coordinate space".into());
        }
        let scene = &ctx.scene;
        if doc.scene.uuid != runtime_scene_node_uuid(namespace, scene.root)
            || doc.scene.name != scene.name
        {
            return Err("Layout scene UUID/name does not match the open scene URL".into());
        }
        let expected = expected_owners(scene, namespace)?;
        if doc.nodes.len() != expected.len() {
            return Err("Layout must contain every mesh owner exactly once".into());
        }
        let mut seen = BTreeSet::new();
        let mut changes = Vec::new();
        for owner in doc.nodes {
            let id = *expected.get(&owner.uuid).ok_or("Unknown mesh owner UUID")?;
            if !seen.insert(id) {
                return Err("Duplicate mesh owner UUID".into());
            }
            let node = scene.node(id).ok_or("Missing mesh owner")?;
            if node.name != owner.name {
                return Err(format!("Mesh owner name mismatch: {}", node.name));
            }
            let p = owner.position;
            if !valid_position(p.x, p.y, p.z) {
                return Err("Layout position is not a finite Float32-range number".into());
            }
            if p.z != node.position.z {
                return Err("Viewer layout v1 cannot change Z".into());
            }
            let after = Vec3::new(p.x, p.y, p.z);
            if node.position != after {
                changes.push(LayoutChange { node: id, name: node.name.clone(), before: node.position, after });
            }
        }
        if changes.iter().any(|change|ctx.editor_subtree_locked(change.node)){return Err("Unlock layout owners before importing".into());}
        changes.sort_by_key(|change| change.node);
        Ok(Self {
            scene_url: namespace.to_owned(), snapshot: scene.clone(),
            history_version: ctx.history.version(), owner_count: expected.len(), changes, invalidated: false,
        })
    }

    pub fn owner_count(&self) -> usize { self.owner_count }
    pub fn changes(&self) -> &[LayoutChange] { &self.changes }
    pub(crate) fn invalidate(&mut self) { self.invalidated = true; }
    pub fn is_current(&self, ctx: &EditorContext) -> bool {
        !self.invalidated && editor_ready(ctx) && ctx.scene_url.as_deref() == Some(self.scene_url.as_str())
            && ctx.history.version() == self.history_version && ctx.scene == self.snapshot
            && self.changes.iter().all(|change|!ctx.editor_subtree_locked(change.node))
    }

    /// Apply exactly one existing native Batch command. Invalid/stale/no-op
    /// imports never execute a command and therefore keep the redo branch.
    pub fn apply(self, ctx: &mut EditorContext) -> Result<usize, String> {
        self.apply_named(ctx, "Import viewer layout")
    }

    fn apply_named(self, ctx: &mut EditorContext, label: &str) -> Result<usize, String> {
        if !self.is_current(ctx) {
            return Err("Scene or editor state changed; preview the layout again".into());
        }
        let count = self.changes.len();
        if count == 0 { return Ok(0); }
        let items: Vec<Box<dyn Command>> = self.changes.into_iter()
            .map(|c| Box::new(SetNodeField::new(c.node, NodeField::Position(c.after))) as Box<dyn Command>)
            .collect();
        if !ctx.execute(Box::new(Batch::new(label, items))) {
            return Err("Could not apply layout command".into());
        }
        Ok(count)
    }
}

/// Pivot-based native XY tools; intentionally not mesh edge/bounds editing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionLayoutAnchor {
    Start,
    #[default]
    Center,
    End,
}

impl SelectionLayoutAnchor {
    pub const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];
    pub fn label(self) -> &'static str {
        match self { Self::Start => "Start", Self::Center => "Center", Self::End => "End" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectionLayoutOperation {
    AlignX, AlignY, DistributeX, DistributeY,
    GapX { gap: f64, anchor: SelectionLayoutAnchor },
    GapY { gap: f64, anchor: SelectionLayoutAnchor },
    BoundsX { anchor: SelectionLayoutAnchor },
    BoundsY { anchor: SelectionLayoutAnchor },
    EdgeGapX { gap: f64, anchor: SelectionLayoutAnchor },
    EdgeGapY { gap: f64, anchor: SelectionLayoutAnchor },
    DistributeEdgesX, DistributeEdgesY,
    GroupCenterX { target: f64 },
    GroupCenterY { target: f64 },
}

impl SelectionLayoutOperation {
    pub const ALL: [Self; 4] = [Self::AlignX, Self::AlignY, Self::DistributeX, Self::DistributeY];

    pub fn label(self) -> &'static str {
        match self {
            Self::AlignX => "Align X",
            Self::AlignY => "Align Y",
            Self::DistributeX => "Distribute X",
            Self::DistributeY => "Distribute Y",
            Self::GapX { .. } => "Gap X",
            Self::GapY { .. } => "Gap Y",
            Self::BoundsX { .. } => "Bounds X",
            Self::BoundsY { .. } => "Bounds Y",
            Self::EdgeGapX { .. } => "Edge Gap X",
            Self::EdgeGapY { .. } => "Edge Gap Y",
            Self::DistributeEdgesX => "Distribute Edges X",
            Self::DistributeEdgesY => "Distribute Edges Y",
            Self::GroupCenterX { .. } => "Group Center X",
            Self::GroupCenterY { .. } => "Group Center Y",
        }
    }

    pub fn minimum(self) -> usize {
        if self.distribute() || self.distribute_edges() { 3 } else { 2 }
    }

    fn distribute(self) -> bool { matches!(self, Self::DistributeX | Self::DistributeY) }
    fn distribute_edges(self) -> bool { matches!(self, Self::DistributeEdgesX | Self::DistributeEdgesY) }
    fn gap(self) -> Option<(f64, SelectionLayoutAnchor)> {
        match self { Self::GapX {gap, anchor} | Self::GapY {gap, anchor} => Some((gap, anchor)), _ => None }
    }
    fn edge_gap(self) -> Option<(f64, SelectionLayoutAnchor)> {
        match self { Self::EdgeGapX {gap, anchor} | Self::EdgeGapY {gap, anchor} => Some((gap, anchor)), _ => None }
    }
    fn group_center(self) -> Option<f64> {
        match self { Self::GroupCenterX { target } | Self::GroupCenterY { target } => Some(target), _ => None }
    }
    fn bounds_anchor(self) -> Option<SelectionLayoutAnchor> {
        match self { Self::BoundsX { anchor } | Self::BoundsY { anchor } => Some(anchor), _ => None }
    }
    fn bound_coordinate(self, bounds: MeshBounds, anchor: SelectionLayoutAnchor) -> f64 {
        let (min,max)=if self.x_axis() {(bounds.min.x,bounds.max.x)} else {(bounds.min.y,bounds.max.y)};
        match anchor { SelectionLayoutAnchor::Start=>min, SelectionLayoutAnchor::Center=>min+(max-min)*0.5, SelectionLayoutAnchor::End=>max }
    }
    fn x_axis(self) -> bool { matches!(self, Self::AlignX | Self::DistributeX | Self::GapX { .. } | Self::BoundsX { .. } | Self::EdgeGapX { .. } | Self::DistributeEdgesX | Self::GroupCenterX { .. }) }
    fn coordinate(self, p: Vec3) -> f64 { if self.x_axis() { p.x } else { p.y } }
    fn with_coordinate(self, mut p: Vec3, coordinate: f64) -> Vec3 {
        if self.x_axis() { p.x = coordinate; } else { p.y = coordinate; }
        p
    }
}

/// Uses the same native snapshot and single Batch path as viewer layout
/// import, but is bound in addition to the exact ordered selection.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshBoundsChange {
    pub node: NodeId,
    pub before: MeshBounds,
    pub after: MeshBounds,
}

pub struct SelectionLayoutPlan {
    inner: LayoutImportPlan,
    selected: Vec<NodeId>,
    operation: SelectionLayoutOperation,
    mesh_sources: Option<MeshLayoutSources>,
    bounds: Vec<MeshBoundsChange>,
}

impl SelectionLayoutPlan {
    pub fn available(ctx: &EditorContext) -> bool {
        editor_ready(ctx) && !ctx.layout_import_preview().is_some_and(|plan| plan.is_current(ctx))
    }

    pub fn prepare(ctx: &EditorContext, operation: SelectionLayoutOperation) -> Result<Self, String> {
        if !Self::available(ctx) {
            return Err("Stop preview/build, exit Prefab Edit and close any active viewer layout preview".into());
        }
        let namespace = ctx.scene_url.as_deref().ok_or("Open a saved scene first")?;
        if !namespace.starts_with("db://assets/") || !namespace.ends_with(".scene") {
            return Err("Open a saved project scene first".into());
        }
        let gap = operation.gap();
        let edge_gap = operation.edge_gap();
        if gap.or(edge_gap).is_some_and(|(gap, _)| gap < 0. || !gap.is_finite() || !(gap as f32).is_finite()) {
            return Err("Gap must be a finite non-negative Float32-range value".into());
        }
        let group_center = operation.group_center();
        if group_center.is_some_and(|target| !target.is_finite() || !(target as f32).is_finite()) {
            return Err("Group center must be a finite Float32-range world coordinate".into());
        }
        let selected = ctx.selection.nodes().to_vec();
        if selected.iter().any(|id|!ctx.editor_can_select(*id)||ctx.editor_subtree_locked(*id)){return Err("Selection contains protected or filtered nodes".into());}
        let ids: BTreeSet<_> = selected.iter().copied().collect();
        if selected.len() < operation.minimum() || selected.len() > MAX_OWNERS || ids.len() != selected.len() {
            return Err(format!("Select at least {} distinct mesh owners (maximum {MAX_OWNERS})", operation.minimum()));
        }
        let scene = &ctx.scene;
        let eligible: BTreeSet<_> = expected_owners(scene, namespace)?.into_values().collect();
        if !ids.is_subset(&eligible) {
            return Err("Selection must contain only eligible direct-root static mesh owners".into());
        }
        let mut owners = Vec::with_capacity(selected.len());
        for &id in &selected {
            let node = scene.node(id).ok_or("Missing selected owner")?;
            let p = node.position;
            if !valid_position(p.x, p.y, p.z) {
                return Err(format!("Invalid pivot for {}", node.name));
            }
            owners.push((id, p));
        }
        let mesh_sources = if operation.bounds_anchor().is_some() || edge_gap.is_some() || operation.distribute_edges() || group_center.is_some() {
            Some(MeshLayoutSources::capture(ctx, &selected)?)
        } else { None };
        let mut bounds = Vec::new();
        let mut changes = Vec::new();
        if operation.distribute() || gap.is_some() {
            owners.sort_by(|(a, ap), (b, bp)| {
                // Positions were validated; numeric ties (including -0/+0)
                // sort deterministically by authored NodeId.
                operation.coordinate(*ap).partial_cmp(&operation.coordinate(*bp)).unwrap().then(a.cmp(b))
            });
        }
        // Edge spacing has its own deterministic world-min ordering; an
        // asymmetric mesh or rotated pivot must not reorder by pivot.
        let edge_coordinates = if edge_gap.is_some() || operation.distribute_edges() {
            let sources = mesh_sources.as_ref().expect("edge gap captures geometry");
            let mut edges = Vec::with_capacity(owners.len());
            for &(id, position) in &owners {
                let local = sources.offset(id);
                let before = local.translated(position)?;
                edges.push((id, position, operation.bound_coordinate(before, SelectionLayoutAnchor::Start),
                    operation.bound_coordinate(before, SelectionLayoutAnchor::End),
                    operation.bound_coordinate(local, SelectionLayoutAnchor::End)
                        - operation.bound_coordinate(local, SelectionLayoutAnchor::Start)));
            }
            edges.sort_by(|a,b| a.2.partial_cmp(&b.2).unwrap().then(a.0.cmp(&b.0)));
            let min = edges[0].2;
            let max = edges.iter().map(|e| e.3).fold(f64::NEG_INFINITY, f64::max);
            let sizes = edges.iter().map(|e| e.4).sum::<f64>();
            // Automatic distribution keeps the original aggregate span,
            // including overlapping input; reject if the meshes cannot fit.
            let (gap, anchor) = if let Some(explicit) = edge_gap { explicit } else {
                let free = max-min-sizes;
                if free < -f64::EPSILON * (max-min).max(sizes).max(1.) * edges.len() as f64 {
                    return Err("Insufficient space for non-overlapping mesh edge distribution".into());
                }
                (free.max(0.)/(edges.len()-1) as f64, SelectionLayoutAnchor::Start)
            };
            let span = sizes + gap * (edges.len()-1) as f64;
            let mut cursor = match anchor {
                SelectionLayoutAnchor::Start => min,
                SelectionLayoutAnchor::Center => min + (max-min-span)*0.5,
                SelectionLayoutAnchor::End => max,
            };
            let mut coordinates = std::collections::BTreeMap::new();
            if anchor == SelectionLayoutAnchor::End {
                for &(id, position, _, old_max, size) in edges.iter().rev() {
                    coordinates.insert(id, operation.coordinate(position) + (cursor-old_max));
                    cursor -= size + gap;
                }
            } else {
                for (index,&(id, position, old_min, old_max, size)) in edges.iter().enumerate() {
                    // In automatic mode preserve the exact last outer edge
                    // (even when roundoff accumulates across the middle).
                    let delta=if operation.distribute_edges() && index==edges.len()-1 {
                        max-old_max
                    } else { cursor-old_min };
                    coordinates.insert(id, operation.coordinate(position) + delta);
                    cursor += size + gap;
                }
            }
            owners = edges.into_iter().map(|(id, position, ..)| (id, position)).collect();
            Some(coordinates)
        } else { None };
        // The group center is the midpoint of the union of indexed bounds,
        // not the average of pivots or the first selection's center.
        let group_translation = if let Some(target) = group_center {
            let sources = mesh_sources.as_ref().expect("group center captures geometry");
            let (mut min,mut max)=(f64::INFINITY,f64::NEG_INFINITY);
            for &(id,position) in &owners {
                let world=sources.offset(id).translated(position)?;
                min=min.min(operation.bound_coordinate(world,SelectionLayoutAnchor::Start));
                max=max.max(operation.bound_coordinate(world,SelectionLayoutAnchor::End));
            }
            Some((target-(min+(max-min)*0.5),min,max,target))
        } else { None };
        let first = operation.coordinate(owners[0].1);
        let last = operation.coordinate(owners[owners.len() - 1].1);
        let end = owners.len() - 1;
        let target_bound=if let (Some(sources),Some(anchor))=(&mesh_sources,operation.bounds_anchor()) {
            Some(operation.bound_coordinate(sources.offset(owners[0].0),anchor)+first)
        } else {None};
        for (index, (id, before)) in owners.into_iter().enumerate() {
            let coordinate = if let Some(coordinates) = &edge_coordinates {
                coordinates[&id]
            } else if let Some((delta,..))=group_translation {
                operation.coordinate(before)+delta
            } else if let (Some(sources),Some(anchor),Some(target))=(&mesh_sources,operation.bounds_anchor(),target_bound) {
                if index==0 {first} else {target-operation.bound_coordinate(sources.offset(id),anchor)}
            } else if let Some((gap, anchor)) = gap {
                // Relative coordinates keep Start/End exactly fixed and the
                // midpoint symmetric. Arithmetic stays in f64 until validated.
                match anchor {
                    SelectionLayoutAnchor::Start => first + gap * index as f64,
                    SelectionLayoutAnchor::Center => first + (last - first) * 0.5 + gap * (index as f64 - end as f64 * 0.5),
                    SelectionLayoutAnchor::End => last - gap * (end - index) as f64,
                }
            } else if operation.distribute() {
                if index == 0 || index == end { continue; } // exact fixed endpoints
                first + (last - first) * index as f64 / end as f64
            } else { first };
            let after = operation.with_coordinate(before, coordinate);
            if !valid_position(after.x, after.y, after.z) {
                return Err("Proposed pivot exceeds finite Float32 range".into());
            }
            if let Some(sources)=&mesh_sources {
                let offset=sources.offset(id);
                bounds.push(MeshBoundsChange {node:id,before:offset.translated(before)?,after:offset.translated(after)?});
            }
            if before != after {
                changes.push(LayoutChange { node: id, name: scene.node(id).unwrap().name.clone(), before, after });
            }
        }
        if let Some((_,old_min,old_max,target))=group_translation {
            let (new_min,new_max)=bounds.iter().fold((f64::INFINITY,f64::NEG_INFINITY),|(lo,hi),b|
                (lo.min(operation.bound_coordinate(b.after,SelectionLayoutAnchor::Start)),
                 hi.max(operation.bound_coordinate(b.after,SelectionLayoutAnchor::End))));
            // Extremely large coordinates can round a whole group to one
            // point even in f64. Reject rather than silently distort it.
            let tolerance=(old_max-old_min).max(1.)*1e-9;
            if ((new_max-new_min)-(old_max-old_min)).abs()>tolerance
                || (new_min+(new_max-new_min)*0.5-target).abs()>tolerance {
                return Err("Group translation cannot preserve bounds at this coordinate".into());
            }
        }
        changes.sort_by_key(|change| change.node);
        let inner = LayoutImportPlan {
            scene_url: namespace.into(), snapshot: scene.clone(),
            history_version: ctx.history.version(), owner_count: selected.len(),
            changes, invalidated: false,
        };
        Ok(Self { inner, selected, operation, mesh_sources, bounds })
    }

    pub fn operation(&self) -> SelectionLayoutOperation { self.operation }
    pub fn changes(&self) -> &[LayoutChange] { self.inner.changes() }
    pub fn bounds(&self) -> &[MeshBoundsChange] { &self.bounds }

    pub fn is_current(&self, ctx: &EditorContext) -> bool {
        Self::available(ctx) && ctx.selection.nodes() == self.selected.as_slice() && self.inner.is_current(ctx)
            && self.mesh_sources.as_ref().is_none_or(|sources| sources.is_current(ctx))
    }

    pub fn apply(self, ctx: &mut EditorContext) -> Result<usize, String> {
        if !self.is_current(ctx) {
            return Err("Selection or scene changed; preview again".into());
        }
        if let Some(sources) = &self.mesh_sources { sources.verify_bytes(ctx)?; }
        let label = if self.mesh_sources.is_some() { self.operation.label().to_owned() }
            else { format!("{} pivots", self.operation.label()) };
        self.inner.apply_named(ctx, &label)
    }
}

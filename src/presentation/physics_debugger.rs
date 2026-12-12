//! Read-only presentation projection shared by the debugger window and
//! scene overlay. No egui, process launch, socket I/O or scene mutation.
use crate::{
    application::physics_debug_session::{DebugLine, DebugLineRole, DebugPoint},
    infrastructure::{physics_debug_worker::{DebugWorkerSnapshot, DebugWorkerStatus, PreviewSettingsProvenance, SettingsDrift},
        physics_debug_preview_assets::AuthoredPreviewMode},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum DebugLayer {
    BodyOrigins,
    Colliders,
    Sensors,
    Aabb,
    Joints,
}

impl DebugLayer {
    pub const ALL: [Self; 5] = [
        Self::BodyOrigins, Self::Colliders, Self::Sensors, Self::Aabb, Self::Joints,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BodyOrigins => "Body origins",
            Self::Colliders => "Colliders",
            Self::Sensors => "Sensors",
            Self::Aabb => "AABB",
            Self::Joints => "Joints",
        }
    }

    pub fn from_role(role: DebugLineRole) -> Self {
        match role {
            DebugLineRole::StaticOrigin | DebugLineRole::DynamicOrigin | DebugLineRole::KinematicOrigin => Self::BodyOrigins,
            DebugLineRole::ColliderOutline => Self::Colliders,
            DebugLineRole::SensorOutline => Self::Sensors,
            DebugLineRole::GeometryAabb => Self::Aabb,
            DebugLineRole::JointLink => Self::Joints,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugLayerSettings {
    visible: [bool; 5],
}

impl Default for DebugLayerSettings {
    fn default() -> Self { Self { visible: [true; 5] } }
}

impl DebugLayerSettings {
    pub fn is_visible(&self, layer: DebugLayer) -> bool { self.visible[layer as usize] }
    pub fn set_visible(&mut self, layer: DebugLayer, visible: bool) {
        self.visible[layer as usize] = visible;
    }
    pub fn set_all(&mut self, visible: bool) { self.visible.fill(visible); }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebugFrameStats {
    counts: [usize; 5],
}

impl DebugFrameStats {
    pub fn count(&self, layer: DebugLayer) -> usize { self.counts[layer as usize] }
    pub fn total(&self) -> usize { self.counts.iter().sum() }
    pub fn visible(&self, settings: &DebugLayerSettings) -> usize {
        DebugLayer::ALL.into_iter().filter(|&layer| settings.is_visible(layer))
            .map(|layer| self.count(layer)).sum()
    }
}

/// Bounds in game units; projection, padding and zero-size handling are
/// the viewport's responsibility. None means no visible geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DebugBounds {
    pub min: DebugPoint,
    pub max: DebugPoint,
}

/// Read-only projection of the verified staged inputs. Keep the immutable
/// Arc detached from the worker; no project settings read or solver claim.
pub struct PreviewSettingsView {
    proof: std::sync::Arc<PreviewSettingsProvenance>,
    drift: Option<SettingsDrift>,
}

impl PreviewSettingsView {
    pub(crate) fn new(proof: std::sync::Arc<PreviewSettingsProvenance>, drift: Option<SettingsDrift>) -> Self {
        Self { proof, drift }
    }
    pub fn drift(&self) -> Option<SettingsDrift> { self.drift }
    pub fn proof(&self) -> &PreviewSettingsProvenance { &self.proof }
    pub fn mode_label(&self) -> &'static str {
        match self.proof.mode() {
            AuthoredPreviewMode::Finite => "Finite",
            AuthoredPreviewMode::Continuous => "Continuous",
            AuthoredPreviewMode::Playback => "Playback",
        }
    }
    pub fn backend(&self) -> Option<&str> {
        self.proof.physics().get("backend2D")?.as_str()
    }
    pub fn solver_setting(&self, key: &str) -> Option<u64> {
        self.proof.physics().get("box2DWasm")?.get(key)?.as_u64()
    }
    pub fn collision_matrix(&self) -> Option<&serde_json::Value> {
        self.proof.physics().get("collisionMatrix")
    }
}

#[derive(Default)]
pub struct PhysicsDebuggerViewModel {
    settings: DebugLayerSettings,
    snapshot: Option<DebugWorkerSnapshot>,
    stats: DebugFrameStats,
}

impl PhysicsDebuggerViewModel {
    /// Accept only the latest trusted worker snapshot. A missed try_lock
    /// clears the projection rather than risking stale geometry on stop or
    /// session switch. None does not imply the worker has disconnected.
    pub fn update(&mut self, snapshot: Option<DebugWorkerSnapshot>) {
        self.snapshot = snapshot;
        self.stats = DebugFrameStats::default();
        if let Some(snapshot) = self.active_frame() {
            let mut stats = DebugFrameStats::default();
            for line in snapshot.lines.iter() {
                stats.counts[DebugLayer::from_role(line.role) as usize] += 1;
            }
            self.stats = stats;
        }
    }

    /// Call immediately when stopping or replacing the selected worker.
    /// Display preferences survive session changes.
    pub fn clear(&mut self) { self.update(None); }

    pub fn status(&self) -> Option<&DebugWorkerStatus> {
        self.snapshot.as_ref().map(|snapshot| &snapshot.status)
    }

    fn active_frame(&self) -> Option<&DebugWorkerSnapshot> {
        self.snapshot.as_ref().filter(|snapshot|
            snapshot.status == DebugWorkerStatus::Connected && snapshot.sequence.is_some())
    }

    pub fn sequence(&self) -> Option<u32> { self.active_frame().and_then(|frame| frame.sequence) }
    pub fn settings(&self) -> &DebugLayerSettings { &self.settings }
    pub fn settings_mut(&mut self) -> &mut DebugLayerSettings { &mut self.settings }
    pub fn stats(&self) -> DebugFrameStats { self.stats }
    pub fn visible_count(&self) -> usize { self.stats.visible(&self.settings) }

    /// Borrow the immutable Arc's lines without allocating a filtered Vec.
    /// The caller can render the same projection in multiple viewports.
    pub fn visible_lines(&self) -> impl Iterator<Item = &DebugLine> + '_ {
        self.active_frame().into_iter().flat_map(|frame| frame.lines.iter())
            .filter(|line| self.settings.is_visible(DebugLayer::from_role(line.role)))
    }

    pub fn visible_bounds(&self) -> Option<DebugBounds> {
        let mut points = self.visible_lines().flat_map(|line| [line.from, line.to]);
        let first = points.next()?;
        let mut bounds = DebugBounds { min: first, max: first };
        for point in points {
            bounds.min.x = bounds.min.x.min(point.x);
            bounds.min.y = bounds.min.y.min(point.y);
            bounds.max.x = bounds.max.x.max(point.x);
            bounds.max.y = bounds.max.y.max(point.y);
        }
        Some(bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::physics_debug_worker::DebugWorkerFailure;
    use std::sync::Arc;

    fn line(role: DebugLineRole, n: f64) -> DebugLine {
        DebugLine { role, from: DebugPoint { x: n, y: -n }, to: DebugPoint { x: n + 1., y: 0. } }
    }
    fn frame(status: DebugWorkerStatus, sequence: Option<u32>, lines: Vec<DebugLine>) -> DebugWorkerSnapshot {
        DebugWorkerSnapshot { status, sequence, lines: Arc::from(lines) }
    }
    fn roles() -> Vec<DebugLine> {
        use DebugLineRole::*;
        [StaticOrigin, DynamicOrigin, KinematicOrigin, ColliderOutline, SensorOutline, GeometryAabb, JointLink]
            .into_iter().enumerate().map(|(i, role)| line(role, i as f64)).collect()
    }

    #[test]
    fn every_role_maps_to_one_layer_and_filter_borrows_original_geometry() {
        let mut vm = PhysicsDebuggerViewModel::default();
        let snapshot = frame(DebugWorkerStatus::Connected, Some(4), roles());
        vm.update(Some(snapshot.clone()));
        assert_eq!(vm.sequence(), Some(4));
        assert_eq!(vm.stats().total(), 7);
        assert_eq!(vm.stats().count(DebugLayer::BodyOrigins), 3);
        for layer in [DebugLayer::Colliders, DebugLayer::Sensors, DebugLayer::Aabb, DebugLayer::Joints] {
            assert_eq!(vm.stats().count(layer), 1);
        }
        assert_eq!(vm.visible_count(), 7);
        assert!(std::ptr::eq(vm.visible_lines().next().unwrap(), &snapshot.lines[0]));
        vm.settings_mut().set_visible(DebugLayer::BodyOrigins, false);
        assert_eq!(vm.visible_count(), 4);
        assert_eq!(vm.visible_lines().count(), 4);
        assert_eq!(vm.stats().total(), 7);
        vm.settings_mut().set_all(false);
        assert_eq!(vm.visible_count(), 0);
        assert_eq!(vm.visible_bounds(), None);
    }

    #[test]
    fn bounds_use_both_endpoints_and_only_visible_layers() {
        let mut vm = PhysicsDebuggerViewModel::default();
        vm.update(Some(frame(DebugWorkerStatus::Connected, Some(1), roles())));
        assert_eq!(vm.visible_bounds(), Some(DebugBounds {
            min: DebugPoint { x: 0., y: -6. }, max: DebugPoint { x: 7., y: 0. },
        }));
        vm.settings_mut().set_all(false);
        vm.settings_mut().set_visible(DebugLayer::Sensors, true);
        assert_eq!(vm.visible_bounds(), Some(DebugBounds {
            min: DebugPoint { x: 4., y: -4. }, max: DebugPoint { x: 5., y: 0. },
        }));
    }

    #[test]
    fn clear_frame_unavailable_and_terminal_statuses_never_render_stale_lines() {
        let mut vm = PhysicsDebuggerViewModel::default();
        vm.settings_mut().set_visible(DebugLayer::Joints, false);
        vm.update(Some(frame(DebugWorkerStatus::Connected, Some(1), roles())));
        vm.update(Some(frame(DebugWorkerStatus::Connected, Some(2), vec![])));
        assert_eq!(vm.status(), Some(&DebugWorkerStatus::Connected));
        assert_eq!(vm.sequence(), Some(2));
        assert_eq!(vm.stats().total(), 0);
        for status in [DebugWorkerStatus::Starting, DebugWorkerStatus::AwaitingPeer,
            DebugWorkerStatus::Stopping, DebugWorkerStatus::Stopped, DebugWorkerStatus::Disconnected,
            DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserClosed)] {
            vm.update(Some(frame(status.clone(), Some(3), roles())));
            assert_eq!(vm.status(), Some(&status));
            assert_eq!(vm.sequence(), None);
            assert_eq!(vm.visible_count(), 0);
            assert_eq!(vm.visible_bounds(), None);
        }
        vm.update(Some(frame(DebugWorkerStatus::Connected, None, roles())));
        assert_eq!(vm.visible_lines().count(), 0);
        vm.update(Some(frame(DebugWorkerStatus::Connected, Some(4), roles())));
        vm.update(None);
        assert_eq!(vm.status(), None);
        assert_eq!(vm.stats().total(), 0);
        vm.update(Some(frame(DebugWorkerStatus::Connected, Some(1), roles())));
        assert_eq!(vm.sequence(), Some(1)); // fresh session, no cross-session sequence comparison
        assert_eq!(vm.visible_count(), 6);
        vm.clear();
        assert!(!vm.settings().is_visible(DebugLayer::Joints));
        assert_eq!(vm.visible_lines().count(), 0);
    }
}

//! App-owned debug session and registered presentation panel.
//! A trusted caller may attach an already-started worker explicitly.
//! Opening the panel never launches a process or accepts a command/path.
 //! Explicit start is owned by the composition-root toolbar.
use std::{cell::RefCell, rc::Rc};
use egui::Ui;
use crate::{
    extension::{
        api::{Panel, PanelEnv},
        model::{DockHint, MenuItem},
        registry::{EditorExtension, ExtensionHost, ExtensionInfo},
    },
    application::{EditorContext, build::BuildSnapshot, physics_debug_playback::PlaybackCommand,
        runtime_scene_identity::{AuthoredSceneIdentity, RuntimeSceneAssociation, SceneOverlayAccess}},
    infrastructure::{physics_debug_worker::{DebugWorkerFailure, DebugWorkerSnapshot, DebugWorkerStatus,
        PhysicsDebugWorker, PlaybackRequestError, PlaybackWorkerView, BrowserDebugShutdownOutcome}, physics_debug_preview_launch::TrustedCompiledPreview},
    presentation::{
        panels::physics_debugger::{PhysicsDebuggerWindow, draw_preview_settings},
        physics_debugger::{PhysicsDebuggerViewModel, PreviewSettingsView},
    },
};

pub const PANEL_ID: &str = "physics-debugger";
pub type SharedPhysicsDebugger = Rc<RefCell<PhysicsDebugSessionOwner>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStartError { Busy, Closing, Screenshot, BuildActive, PlayActive, PackageActive, EngineActive, WorkerSpawn(std::io::ErrorKind) }

#[derive(Default)]
pub struct PhysicsDebugSessionOwner {
    worker: Option<PhysicsDebugWorker>,
    model: PhysicsDebuggerViewModel,
    stopping: bool,
    // Presentation intent only, not proof of an admitted capability.
    playback_requested: bool,
    association: RuntimeSceneAssociation,
    // Last successfully joined worker only.
    shutdown_outcome: Option<BrowserDebugShutdownOutcome>,
}

impl PhysicsDebugSessionOwner {
    /// Never replace a worker that is still owned, including during stop.
    /// Return the incoming worker to its caller on rejection.
    pub fn attach(&mut self, worker: PhysicsDebugWorker) -> Result<(), PhysicsDebugWorker> {
        if self.worker.is_some() { return Err(worker); }
        self.model.clear();
        self.shutdown_outcome = None;
        self.stopping = false;
        self.playback_requested = false;
        self.association = RuntimeSceneAssociation::External;
        self.worker = Some(worker);
        Ok(())
    }

    /// Check ownership before creating the thread or touching the filesystem.
    pub fn start_trusted_preview(&mut self, request: TrustedCompiledPreview) -> Result<(), PreviewStartError> {
        if self.busy() { return Err(PreviewStartError::Busy); }
        let worker = PhysicsDebugWorker::start_trusted_preview(request)
            .map_err(|e| PreviewStartError::WorkerSpawn(e.kind()))?;
        self.model.clear();
        self.shutdown_outcome = None;
        self.stopping = false;
        self.playback_requested = false;
        self.association = RuntimeSceneAssociation::CompiledFixture;
        self.worker = Some(worker);
        Ok(())
    }

    /// Only this owned, typed launch may create a pending association.
    /// Retain the exact submitted graph, not the mutable current scene.
    pub(crate) fn start_trusted_authored_preview(&mut self, request: TrustedCompiledPreview,
        snapshot: BuildSnapshot) -> Result<(), PreviewStartError>
    {
        if self.busy() { return Err(PreviewStartError::Busy); }
        let identity = AuthoredSceneIdentity::from_build(&snapshot);
        let worker = PhysicsDebugWorker::start_trusted_authored_preview(request, snapshot)
            .map_err(|e| PreviewStartError::WorkerSpawn(e.kind()))?;
        self.model.clear();
        self.shutdown_outcome = None;
        self.stopping = false;
        self.playback_requested = false;
        self.association = RuntimeSceneAssociation::PendingAuthoredSnapshot(Box::new(identity));
        self.worker = Some(worker);
        Ok(())
    }

    pub(crate) fn start_build_authored_preview(&mut self,
        request: crate::infrastructure::physics_debug_preview_build::TrustedAuthoredPreviewBuild,
        project: std::path::PathBuf, snapshot: BuildSnapshot) -> Result<(), PreviewStartError>
    {
        if self.busy() { return Err(PreviewStartError::Busy); }
        let identity = AuthoredSceneIdentity::from_build(&snapshot);
        let playback_requested = request.simulation() ==
            crate::infrastructure::physics_debug_preview_assets::AuthoredPreviewMode::Playback;
        let worker = PhysicsDebugWorker::start_build_authored_preview(request, project, snapshot)
            .map_err(|e| PreviewStartError::WorkerSpawn(e.kind()))?;
        self.model.clear();
        self.shutdown_outcome = None;
        self.stopping = false;
        self.playback_requested = playback_requested;
        self.association = RuntimeSceneAssociation::PendingAuthoredSnapshot(Box::new(identity));
        self.worker = Some(worker);
        Ok(())
    }

    pub fn busy(&self) -> bool { self.worker.is_some() }
    pub fn model(&self) -> &PhysicsDebuggerViewModel { &self.model }
    pub fn stopping(&self) -> bool { self.stopping }

    pub fn shutdown_outcome(&self) -> Option<BrowserDebugShutdownOutcome> {
        if self.busy() { None } else { self.shutdown_outcome }
    }

    pub fn shutdown_label(&self) -> Option<&'static str> {
        if self.busy() { return None; }
        shutdown_label(self.model.status()?, self.shutdown_outcome())
    }

    /// Keep the control layout visible during startup, temporary misses
    /// and cleanup. Only playback_view/request_playback grant admission.
    pub fn playback_requested(&self) -> bool { self.busy() && self.playback_requested }

    pub fn scene_access(&self, ctx: &EditorContext) -> SceneOverlayAccess {
        self.association.access(&ctx.profile.project.name, ctx.scene_url.as_deref(),
            (ctx.profile.project.design_width, ctx.profile.project.design_height),
            &ctx.scene, ctx.prefab_edit_url().is_some())
    }

    /// Controls apply only to a currently matching authored snapshot with
    /// observed connected geometry. A pending or external association is
    /// never eligible, even if a worker happens to expose a control view.
    fn playback_allowed(&self, ctx: &EditorContext) -> bool {
        self.playback_requested() && !self.stopping && self.model.sequence().is_some()
            && self.scene_access(ctx) == SceneOverlayAccess::MatchingSnapshot
            && ctx.physics_preview_reserved()
    }

    /// No cached optimistic playback state. A missed try_lock, Stop, or
    /// revoked worker capability suppresses controls for this UI tick.
    pub fn playback_view(&self, ctx: &EditorContext) -> Option<PlaybackWorkerView> {
        if !self.playback_allowed(ctx) { return None; }
        self.worker.as_ref()?.try_playback_view()
    }

    /// Only the currently matching owned scene may project verified staged
    /// settings. A missing/contended worker view is not a settings match.
    pub fn settings_view(&self, ctx: &EditorContext) -> Option<PreviewSettingsView> {
        if self.stopping || !ctx.physics_preview_reserved() || self.model.sequence().is_none()
            || self.scene_access(ctx) != SceneOverlayAccess::MatchingSnapshot {
            return None;
        }
        let worker = self.worker.as_ref()?;
        let proof = worker.try_settings_provenance()?;
        let drift = worker.try_settings_drift();
        // Recheck before returning the detached view.
        worker.try_settings_provenance()?;
        Some(PreviewSettingsView::new(proof, drift))
    }

    /// Recheck association at the click boundary. Worker owns transition,
    /// single-slot and deadline policy; success only means queued.
    pub fn request_playback(&self, ctx: &EditorContext, command: PlaybackCommand)
        -> Result<(), PlaybackRequestError>
    {
        if !self.playback_allowed(ctx) { return Err(PlaybackRequestError::Unavailable); }
        self.worker.as_ref().ok_or(PlaybackRequestError::Unavailable)?.request_playback(command)
    }

    #[cfg(test)]
    pub(crate) fn test_set_association(&mut self, association: RuntimeSceneAssociation) {
        self.association = association;
    }

    #[cfg(test)]
    pub(crate) fn test_model_mut(&mut self) -> &mut PhysicsDebuggerViewModel { &mut self.model }

    pub fn request_stop(&mut self) {
        if let Some(worker) = &self.worker {
            worker.request_stop();
            self.stopping = true;
            self.association = RuntimeSceneAssociation::Inactive;
            self.model.clear();
        }
    }

    /// UI tick, even when the panel is closed. Join only when already
    /// finished. A terminal snapshot remains available after the join.
    pub fn poll(&mut self) -> bool {
        let Some(worker) = &self.worker else { return false; };
        if !self.stopping {
            self.model.update(worker.try_snapshot());
            // The dedicated authored worker can only publish Connected
            // after export/receipt/immutable-byte validation and authenticated
            // frame acceptance. No raw attach or fixture creates Pending.
            if self.model.sequence().is_some()
                && matches!(self.association, RuntimeSceneAssociation::PendingAuthoredSnapshot(_))
            {
                if let RuntimeSceneAssociation::PendingAuthoredSnapshot(identity) =
                    std::mem::take(&mut self.association)
                {
                    self.association = RuntimeSceneAssociation::AuthoredSnapshot(identity);
                }
            }
            if self.model.status().is_some_and(DebugWorkerStatus::terminal) {
                self.association = RuntimeSceneAssociation::Inactive;
            }
        }
        if worker.is_finished() {
            // A finished thread cannot be writing to the mailbox anymore.
            let final_snapshot = worker.try_snapshot().filter(|s| s.status.terminal());
            let outcome = worker.try_shutdown_outcome();
            let worker = self.worker.take().expect("Owned finished worker");
            let joined = worker.stop_and_join();
            self.shutdown_outcome = if joined.is_ok() && final_snapshot.is_some() { outcome } else { None };
            // Do not retain Connected geometry on an unexpected join or
            // terminal mailbox failure.
            self.model.update(if joined.is_ok() && final_snapshot.is_some() {
                final_snapshot
            } else {
                Some(DebugWorkerSnapshot { status: DebugWorkerStatus::Failed(DebugWorkerFailure::Panicked),
                    sequence: None, lines: std::sync::Arc::from([]) })
            });
            self.association = RuntimeSceneAssociation::Inactive;
            self.playback_requested = false;
            self.stopping = false;
        }
        self.busy()
    }
}

// Failed terminal status takes precedence over any fallback result.
fn shutdown_label(status: &DebugWorkerStatus, outcome: Option<BrowserDebugShutdownOutcome>) -> Option<&'static str> {
    use BrowserDebugShutdownOutcome::*;
    match status {
        DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserStop(_)) => Some("Physics shutdown failed"),
        DebugWorkerStatus::Failed(_) => Some("Physics preview failed"),
        DebugWorkerStatus::Stopped | DebugWorkerStatus::Disconnected => Some(match outcome {
            Some(CooperativeConfirmed) => "Physics cleanup confirmed",
            Some(ImmediateStopped) => "Physics stopped (immediate)",
            Some(HostExited) => "Physics host exited",
            Some(Unmanaged) | None => "Physics ended (cleanup unconfirmed)",
        }),
        _ => None,
    }
}

pub struct PhysicsDebuggerExtension {
    pub session: SharedPhysicsDebugger,
}

impl EditorExtension for PhysicsDebuggerExtension {
    fn info(&self) -> ExtensionInfo {
        ExtensionInfo {
            name: "physics-debugger".into(),
            title: "Physics Debugger".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            author: "built-in".into(),
            description: "Read-only runtime physics debug view".into(),
            origin: "compiled in".into(),
            builtin: true,
            ..Default::default()
        }
    }

    fn activate(&self, host: &mut ExtensionHost) {
        let session = self.session.clone();
        host.register_panel(PANEL_ID, "Physics Debugger", DockHint::Float,
            Rc::new(move || Box::new(PhysicsDebuggerPanel {
                session: session.clone(), window: PhysicsDebuggerWindow::default(),
            })));
        host.add_menu(MenuItem {
            path: "Window".into(), label: "Physics Debugger".into(),
            message: "open-panel".into(), args: serde_json::json!({"panel": PANEL_ID}),
            order: 85, separator: false, owner: String::new(),
        });
    }
}

struct PhysicsDebuggerPanel {
    session: SharedPhysicsDebugger,
    window: PhysicsDebuggerWindow,
}

impl Panel for PhysicsDebuggerPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        let mut session = self.session.borrow_mut();
        ui.label("Read-only runtime geometry. Opening or closing this panel does not start or stop a runtime.");
        ui.weak(session.association.label());
        if session.busy() {
            if ui.add_enabled(!session.stopping(), egui::Button::new("Stop debug session")).clicked() { session.request_stop(); }
            if session.stopping() { ui.weak("Stopping runtime..."); }
        } else {
            ui.weak("No active debug worker. Use Physics Preview in the toolbar when configured. Production Play Mode is not connected yet.");
        }
        if let Some(label) = session.shutdown_label() { ui.label(label); }
        let settings = session.settings_view(env.ctx);
        draw_preview_settings(ui, settings.as_ref());
        self.window.ui(ui, &mut session.model);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{process::Command, thread, time::{Duration, Instant}};

    #[test]
    fn shutdown_label_does_not_promote_missing_or_failed_confirmation() {
        use BrowserDebugShutdownOutcome::*;
        let stopped = DebugWorkerStatus::Stopped;
        assert_eq!(shutdown_label(&stopped, Some(CooperativeConfirmed)), Some("Physics cleanup confirmed"));
        assert_eq!(shutdown_label(&stopped, Some(ImmediateStopped)), Some("Physics stopped (immediate)"));
        assert_eq!(shutdown_label(&stopped, Some(HostExited)), Some("Physics host exited"));
        assert_eq!(shutdown_label(&stopped, None), Some("Physics ended (cleanup unconfirmed)"));
        assert_eq!(shutdown_label(&stopped, Some(Unmanaged)), Some("Physics ended (cleanup unconfirmed)"));
        assert_eq!(shutdown_label(&DebugWorkerStatus::Stopping, Some(CooperativeConfirmed)), None);
        assert_eq!(shutdown_label(&DebugWorkerStatus::Failed(DebugWorkerFailure::Panicked),
            Some(CooperativeConfirmed)), Some("Physics preview failed"));
        assert_eq!(shutdown_label(&DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserStop(
            crate::infrastructure::physics_debug_browser_launcher::BrowserDebugStopError::Deadline)),
            Some(ImmediateStopped)), Some("Physics shutdown failed"));
    }

    #[test]
    fn accepted_replacement_resets_last_joined_outcome() {
        let mut owner = PhysicsDebugSessionOwner::default();
        owner.shutdown_outcome = Some(BrowserDebugShutdownOutcome::CooperativeConfirmed);
        owner.model.update(Some(DebugWorkerSnapshot { status: DebugWorkerStatus::Stopped,
            sequence: None, lines: std::sync::Arc::from([]) }));
        assert_eq!(owner.shutdown_label(), Some("Physics cleanup confirmed"));
        assert!(owner.attach(PhysicsDebugWorker::start(Command::new("")).unwrap()).is_ok());
        assert_eq!(owner.shutdown_outcome, None);
        assert_eq!(owner.shutdown_label(), None);
        owner.worker.take().unwrap().stop_and_join().unwrap();
    }

    #[test]
    fn trusted_preview_rejects_busy_owner_before_starting_another_worker() {
        use crate::infrastructure::physics_debug_preview_launch::PreviewBrowserMode;
        let mut owner = PhysicsDebugSessionOwner::default();
        assert!(owner.attach(PhysicsDebugWorker::start(Command::new("")).unwrap()).is_ok());
        let path = std::env::temp_dir().canonicalize().unwrap();
        let request = TrustedCompiledPreview::new(path.clone(), path.clone(), path.clone(), path,
            PreviewBrowserMode::Headless).unwrap();
        assert_eq!(owner.start_trusted_preview(request), Err(PreviewStartError::Busy));
        let worker = owner.worker.take().unwrap();
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn failed_authored_launch_never_promotes_pending_association() {
        use crate::infrastructure::{physics_debug_authored_binding::test_snapshot,
            physics_debug_preview_launch::PreviewBrowserMode};
        let path = std::env::temp_dir().canonicalize().unwrap();
        let request = TrustedCompiledPreview::new(path.join("missing-node"), path.clone(), path.clone(),
            path, PreviewBrowserMode::Headless).unwrap();
        let mut owner = PhysicsDebugSessionOwner::default();
        owner.start_trusted_authored_preview(request, test_snapshot()).unwrap();
        assert!(matches!(owner.association, RuntimeSceneAssociation::PendingAuthoredSnapshot(_)));
        assert_eq!(owner.model().sequence(), None);
        let deadline = Instant::now() + Duration::from_secs(5);
        while owner.poll() {
            assert!(!matches!(owner.association, RuntimeSceneAssociation::AuthoredSnapshot(_)));
            assert_eq!(owner.model().visible_count(), 0);
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(owner.association, RuntimeSceneAssociation::Inactive));
        assert!(matches!(owner.model().status(), Some(DebugWorkerStatus::Failed(_))));
        assert_eq!(owner.model().visible_count(), 0);
    }

    #[test]
    fn unattached_owner_is_idle_and_stop_is_noop() {
        let mut owner = PhysicsDebugSessionOwner::default();
        assert!(!owner.busy());
        owner.request_stop();
        assert!(!owner.poll());
        assert_eq!(owner.model.status(), None);
    }

    #[test]
    fn stop_clears_connected_geometry_immediately_and_never_republishes_it() {
        let mut owner = PhysicsDebugSessionOwner::default();
        let worker = crate::infrastructure::physics_debug_worker::single_frame_browser_worker_fixture();
        assert!(owner.attach(worker).is_ok());
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(owner.poll(), "Worker ended before connected geometry");
            if owner.model().sequence() == Some(1) { break; }
            assert!(Instant::now() < deadline, "Waiting for real HTTP fixture");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(owner.model().visible_count(), 3);
        assert!(matches!(owner.association, RuntimeSceneAssociation::External));
        owner.request_stop();
        assert!(matches!(owner.association, RuntimeSceneAssociation::Inactive));
        assert!(owner.stopping());
        assert_eq!(owner.model().visible_count(), 0);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let busy = owner.poll();
            assert_eq!(owner.model().visible_count(), 0);
            assert_eq!(owner.model().sequence(), None);
            if !busy { break; }
            assert!(owner.stopping() && Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!owner.stopping());
        assert_eq!(owner.model().status(), Some(&DebugWorkerStatus::Stopped));
    }

    #[test]
    fn owner_rejects_replacement_until_finished_and_retains_terminal_snapshot() {
        let mut owner = PhysicsDebugSessionOwner::default();
        let worker = PhysicsDebugWorker::start(Command::new("")).unwrap();
        assert!(owner.attach(worker).is_ok());
        let other = PhysicsDebugWorker::start(Command::new("")).unwrap();
        let rejected = match owner.attach(other) {
            Ok(()) => panic!("Replaced an owned worker"),
            Err(worker) => worker,
        };
        rejected.stop_and_join().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while owner.poll() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(owner.model.status(), Some(DebugWorkerStatus::Failed(_))));
        assert_eq!(owner.model.visible_count(), 0);
        assert!(!owner.poll());
        assert!(matches!(owner.model.status(), Some(DebugWorkerStatus::Failed(_))));
    }
}

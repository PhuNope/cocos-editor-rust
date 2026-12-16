//! Owner boundary for the trusted Game adapter. The normal Play commands
//! still target visual / browser preview and cannot provide a worker.
use super::{EditorApp, RuntimeReservation};
use crate::{
    application::{
        build::BuildSnapshot,
        managed_game_lifecycle::{
            GameFailure, GameSessionError, GameSessionId, GameShutdownOutcome, GameTerminal,
        },
    },
    infrastructure::managed_game_worker::{GameWorkerContext, WorkerStartError},
    presentation::physics_debug_session_owner::PreviewStartError,
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GameStartError {
    Conflict(PreviewStartError),
    PrefabEdit,
    Quarantined,
    Worker(WorkerStartError),
}

impl EditorApp {
    /// Only trusted crate code can supply the adapter. Capture the authored
    /// scene once, after checking conflicts and before spawning the worker.
    pub(crate) fn start_managed_game(
        &mut self,
        run: impl FnOnce(BuildSnapshot, GameWorkerContext) -> Result<GameShutdownOutcome, GameFailure>
            + Send + 'static,
    ) -> Result<GameSessionId, GameStartError> {
        if self.game.quarantine().is_some() {
            return Err(GameStartError::Quarantined);
        }
        self.check_runtime_admission().map_err(GameStartError::Conflict)?;
        if self.ctx.prefab_edit_url().is_some() {
            return Err(GameStartError::PrefabEdit);
        }
        let snapshot = self.ctx.capture_build_snapshot();
        let id = self.game.start(move |worker| run(snapshot, worker))
            .map_err(GameStartError::Worker)?;
        self.ctx.set_runtime_reservation(Some(RuntimeReservation::Game));
        Ok(id)
    }

    pub(crate) fn stop_managed_game(&mut self, id: GameSessionId) -> Result<bool, GameSessionError> {
        self.game.request_stop(id)
    }

    /// Return whether another frame is needed, independently of the
    /// admission lock. An uncertain cleanup has no worker left to poll.
    pub(super) fn poll_managed_game(&mut self) -> bool {
        if let Some(terminal) = self.game.poll() {
            let quarantine = self.game.quarantine();
            self.ctx.set_runtime_reservation(quarantine.map(|_| RuntimeReservation::GameQuarantined));
            match (quarantine, terminal) {
                (Some(q), _) => self.ctx.console.error(format!(
                    "Game {} cleanup unconfirmed ({:?}). Runtime operations are blocked",
                    q.session.get(), q.reason
                )),
                (None, GameTerminal::Failed(reason)) => {
                    self.ctx.console.error(format!("Game failed: {reason:?}"));
                }
                (None, GameTerminal::Stopped(outcome)) => {
                    self.ctx.console.info(format!("Game stopped: {outcome:?}"));
                }
            }
        }
        self.game.session().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{application::managed_game_lifecycle::GameRuntimePhase, presentation::app::LaunchOptions};
    use std::{
        fs, path::PathBuf,
        sync::{atomic::{AtomicU64, Ordering}, mpsc},
        thread, time::{Duration, Instant},
    };

    const WAIT: Duration = Duration::from_secs(8);
    struct Root(PathBuf);
    impl Drop for Root {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    fn editor() -> (Root, egui::Context, EditorApp) {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = Root(std::env::temp_dir().join(format!(
            "cocos-app-game-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        let app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None });
        (root, gui, app)
    }

    fn join(app: &mut EditorApp) {
        let deadline = Instant::now() + WAIT;
        while app.poll_managed_game() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn assert_blocked(app: &mut EditorApp) {
        assert!(!app.poll_physics_debug_session());
        assert!(!app.ctx.physics_preview_reserved());
        assert!(app.ctx.runtime_reserved());
        assert_eq!(app.check_runtime_admission(), Err(PreviewStartError::Busy));
        for target in ["editor", "browser"] {
            app.ctx.post("preview", serde_json::json!({ "target": target }));
        }
        app.ctx.post("build", serde_json::Value::Null);
        app.router.pump(&mut app.ctx);
        assert!(!app.ctx.playing && !app.ctx.build_busy());
        let options = app.ctx.build_options.clone();
        assert!(app.ctx.build(&options).is_none());
        app.ctx.start_package_action(crate::application::packages::PackageAction::Initialize);
        assert!(!app.ctx.packages_busy());
    }

    #[test]
    fn managed_game_reserves_snapshot_until_join_and_rejects_stale_stop() {
        let (_root, _gui, mut app) = editor();
        assert_eq!(app.start_managed_game(|_, _| unreachable!()),
            Err(GameStartError::Conflict(PreviewStartError::Screenshot)));
        app.screenshot = None;
        app.ctx.toggle_editor_preview();
        assert_eq!(app.start_managed_game(|_, _| unreachable!()),
            Err(GameStartError::Conflict(PreviewStartError::PlayActive)));
        app.ctx.stop_editor_preview();
        let old = app.start_managed_game(|_, _| Err(GameFailure::Build)).unwrap();
        join(&mut app);
        assert!(!app.ctx.runtime_reserved());

        let (ready, entered) = mpsc::channel();
        let (release, hold) = mpsc::channel();
        app.ctx.scene.name = "Captured".into();
        let current = app.start_managed_game(move |snapshot, worker| {
            ready.send(()).unwrap();
            hold.recv_timeout(WAIT).unwrap();
            assert_eq!(snapshot.scene.name, "Captured");
            assert!(worker.cancelled() && worker.build_control().is_cancelled());
            Ok(GameShutdownOutcome::CancelledBeforeLaunch)
        }).unwrap();
        entered.recv_timeout(WAIT).unwrap();
        app.ctx.scene.name = "Edited".into();
        assert_ne!(old, current);
        assert_eq!(app.stop_managed_game(old), Err(GameSessionError::StaleSession));
        assert_eq!(app.game.phase(), Some(GameRuntimePhase::Building));
        assert_blocked(&mut app);
        assert_eq!(app.stop_managed_game(current), Ok(true));
        assert_eq!(app.stop_managed_game(current), Ok(false));
        assert!(app.poll_managed_game());
        assert_blocked(&mut app);
        release.send(()).unwrap();
        join(&mut app);
        assert_eq!(app.game.last_terminal(), Some((current,
            GameTerminal::Stopped(GameShutdownOutcome::CancelledBeforeLaunch))));
        assert_eq!(app.ctx.scene.name, "Edited");
        app.ctx.toggle_editor_preview();
        assert!(app.ctx.playing);
    }

    #[test]
    fn managed_game_quarantine_blocks_reuse_without_polling_forever() {
        let (_root, _gui, mut app) = editor();
        app.screenshot = None;
        app.start_managed_game(|_, _| Err(GameFailure::Cleanup)).unwrap();
        join(&mut app);
        assert_blocked(&mut app);
        assert_eq!(app.start_managed_game(|_, _| unreachable!()), Err(GameStartError::Quarantined));
        assert!(!app.poll_managed_game());
        assert!(app.ctx.runtime_reserved());
        assert!(app.ctx.console.entries().iter().any(|e| e.text.contains("cleanup unconfirmed")));
    }

    fn close_frame(gui: &egui::Context, app: &mut EditorApp, request: bool) -> (bool, bool) {
        let mut input = egui::RawInput::default();
        if request {
            input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        }
        let mut output = gui.run_ui(input, |ui| app.draw(ui));
        // The headless harness has no renderer to consume the font atlas.
        output.textures_delta.clear();
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        (commands.iter().any(|c| matches!(c, egui::ViewportCommand::CancelClose)),
         commands.iter().any(|c| matches!(c, egui::ViewportCommand::Close)))
    }

    #[cfg(any(target_os = "linux", windows))]
    mod editor_camera;

    #[test]
    fn idle_close_does_not_launch_queued_preview() {
        let (_root, gui, mut app) = editor();
        app.screenshot = None;
        app.ctx.post("preview", serde_json::json!({"target":"editor"}));
        assert_eq!(close_frame(&gui, &mut app, true), (false, false));
        assert!(!app.ctx.playing);
        assert!(std::iter::from_fn(|| app.ctx.next_message()).any(|m| m.name == "preview"));
    }

    #[test]
    fn managed_game_close_veto_polls_until_join_without_dispatching_preview() {
        let (_root, gui, mut app) = editor();
        app.screenshot = None;
        let (ready, entered) = mpsc::channel();
        let (release, hold) = mpsc::channel();
        app.start_managed_game(move |_, worker| {
            ready.send(()).unwrap();
            hold.recv_timeout(WAIT).unwrap();
            assert!(worker.cancelled());
            Ok(GameShutdownOutcome::CancelledBeforeLaunch)
        }).unwrap();
        entered.recv_timeout(WAIT).unwrap();
        app.ctx.post("preview", serde_json::json!({"target":"editor"}));
        for _ in 0..2 {
            assert_eq!(close_frame(&gui, &mut app, true), (true, false));
            assert_eq!(app.game.phase(), Some(GameRuntimePhase::Stopping));
            assert!(app.ctx.runtime_reserved());
            assert_eq!(app.start_managed_game(|_, _| unreachable!()),
                Err(GameStartError::Conflict(PreviewStartError::Closing)));
        }
        release.send(()).unwrap();
        let deadline = Instant::now() + WAIT;
        while !close_frame(&gui, &mut app, false).1 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        assert!(!app.ctx.runtime_reserved() && !app.ctx.playing);
        assert!(app.game.session().is_none());
        assert!(std::iter::from_fn(|| app.ctx.next_message()).any(|m| m.name == "preview"));
        assert_eq!(app.check_runtime_admission(), Err(PreviewStartError::Closing));
    }
}

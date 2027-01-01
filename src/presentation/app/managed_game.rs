//! The Camera V2 button is a local, explicit launch. Messages and persisted
//! visual preview preferences cannot provide a worker or select host tools.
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
    pub(super) fn camera_control(&mut self, ui: &mut egui::Ui) {
        use crate::application::managed_game_lifecycle::GameRuntimePhase;
        if let Some(id) = self.game.session() {
            let stopping = self.game.phase() == Some(GameRuntimePhase::Stopping);
            let stop = ui.add_enabled(!stopping, egui::Button::new(
                if self.ctx.material_preview.is_some(){if stopping{"Stopping Material Preview…"}else{"Stop Material Preview (F8)"}}else if self.ctx.scene3d.is_some(){if stopping{"Stopping Scene 3D…"}else{"Stop Scene 3D"}}else if self.ctx.debug_source.is_some(){if stopping{"Stopping Game…"}else{"Stop Game (F8)"}}else if stopping { "Stopping Camera…" } else { "Stop Camera" }));
            #[cfg(test)]
            ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique("camera-stop"), stop.rect));
            if stop.clicked() {
                if let Err(error) = self.stop_managed_game(id) {
                    self.ctx.console.error(format!("Camera stop failed: {error:?}"));
                }
            }
            return;
        }
        if self.game.quarantine().is_some() {
            ui.label("Camera cleanup unconfirmed");
            return;
        }
        #[cfg(any(windows, target_os = "linux"))]
        {
            let available = self.check_runtime_admission().is_ok() && self.ctx.prefab_edit_url().is_none();
            let play = ui.add_enabled(available, egui::Button::new("Play Camera V2"))
                .on_hover_text("Run one Camera in Chromium and stream the rendered canvas to Game")
                .on_disabled_hover_text("Exit prefab editing and finish other previews or jobs first");
            #[cfg(test)]
            ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique("camera-play"), play.rect));
            if play.clicked() {
                if let Err(message) = self.play_camera(ui.ctx().clone()) {
                    self.ctx.console.error(format!("Camera V2: {message}"));
                    self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("console".into()));
                }
            }
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn play_camera(&mut self, gui: egui::Context) -> Result<(), String> {
        if let Some(intent)=&self.ctx.build_options.feature_profile_snapshot{return Err(intent.reject());}
        use crate::infrastructure::game_runtime_stage::TrustedGameStage;
        let snapshot = self.ctx.capture_build_snapshot();
        let stage = TrustedGameStage::editor_tools(&snapshot, &self.project_root, &self.ctx.assets)
            .map_err(|why| format!("{why}. Try runtime-camera.scene or runtime-sprite.scene in the sample project"))?;
        self.start_with_snapshot(snapshot, move |snapshot, mut worker| {
            worker.on_frame(move || gui.request_repaint());
            stage.run_editor_camera(snapshot, worker)
        })
            .map_err(|error| format!("Cannot start Camera: {error:?}"))?;
        self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("game".into()));
        Ok(())
    }

    #[cfg(any(windows,target_os="linux"))]
    fn play_managed_debug(&mut self,gui:egui::Context,project:bool)->Result<(),String>{
        if let Some(intent)=&self.ctx.build_options.feature_profile_snapshot{return Err(intent.reject());}
        use crate::{application::game_debug::DebugSource,infrastructure::game_runtime_stage::TrustedGameStage};
        self.check_runtime_admission().map_err(|e|format!("Game unavailable: {e:?}"))?;
        let (snapshot,may_apply)=self.ctx.game_snapshot(project)?;
        let source=DebugSource::capture(&snapshot,&self.ctx,may_apply);
        let assets=self.ctx.assets_repo().scan()?;
        let stage=TrustedGameStage::editor_tools(&snapshot,&self.project_root,&assets)?;
        self.start_with_snapshot(snapshot,move|snapshot,mut worker|{
            worker.on_frame(move||gui.request_repaint());stage.run_debug_game(snapshot,worker)
        }).map_err(|e|format!("Game launch: {e:?}"))?;
        self.ctx.debug_source=Some(source);
        self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("game".into()));
        self.sync_camera_view();Ok(())
    }

    #[cfg(any(windows,target_os="linux"))]
    fn play_material_preview(&mut self,gui:egui::Context,req:crate::application::material_preview::Request)->Result<GameSessionId,String>{
        use crate::{application::material_preview,infrastructure::game_runtime_stage::TrustedGameStage};
        self.check_runtime_admission().map_err(|e|format!("Material preview unavailable: {e:?}"))?;
        let snapshot=material_preview::prepare(&self.ctx,&req)?;
        let assets=self.ctx.assets_repo().scan()?;
        let stage=TrustedGameStage::editor_tools(&snapshot,&self.project_root,&assets)?;
        let name=format!("{} · Pass {}",req.url,req.pass);
        let id=self.start_with_snapshot(snapshot,move|snapshot,mut worker|{
            worker.on_frame(move||gui.request_repaint());stage.run_material_preview(snapshot,worker)
        }).map_err(|e|format!("Material preview start: {e:?}"))?;
        self.ctx.material_preview=Some(name);self.sync_camera_view();
        self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("game".into()));
        Ok(id)
    }

    /// Local Scene 3D panel request; use the existing owned host but never
    /// expose the snapshot camera through Game View or its input channel.
    #[cfg(any(windows,target_os="linux"))]
    fn play_scene3d(&mut self,gui:egui::Context,projection:crate::application::scene3d::Projection,stamp:crate::application::scene3d::Stamp)->Result<GameSessionId,String>{
        use crate::{application::scene3d::{self,ViewSession},infrastructure::game_runtime_stage::TrustedGameStage};
        self.check_runtime_admission().map_err(|e|format!("Scene 3D unavailable: {e:?}"))?;
        if !stamp.is_current(&self.ctx){return Err("Scene 3D request belongs to an old document or edit".into())}
        let (snapshot,capture)=scene3d::prepare(&self.ctx,projection)?;
        let assets=self.ctx.assets_repo().scan()?;
        let stage=TrustedGameStage::editor_tools(&snapshot,&self.project_root,&assets)?;
        if !capture.current(&self.ctx){return Err("Scene changed before preview admission".into())}
        let id=self.start_with_snapshot(snapshot,move |snapshot,mut worker|{
            worker.on_frame(move ||gui.request_repaint());
            stage.run_scene_camera(snapshot,worker)
        }).map_err(|e|format!("Scene 3D start failed: {e:?}"))?;
        let navigation=capture.initial;self.ctx.scene3d=Some(ViewSession{session:id,capture,phase:crate::application::managed_game_lifecycle::GameRuntimePhase::Building,frame:None,stale:false,navigation,revision:0,input:None,preview:None,restart:None});
        self.ctx.scene3d_status=None;self.sync_camera_view();
        self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("scene-3d".into()));
        Ok(id)
    }

    pub(super) fn process_scene3d_requests(&mut self,gui:&egui::Context){
        use crate::application::UiRequest;
        let mut keep=vec![];
        for r in std::mem::take(&mut self.ctx.ui_requests){
            match r{
                UiRequest::StopGameDebug=>{
                    if (self.ctx.debug_source.is_some()||self.ctx.material_preview.is_some())&&let Some(id)=self.game.session(){let _=self.stop_managed_game(id);}
                }
                UiRequest::PreviewMaterial(req)=>{
                    #[cfg(any(windows,target_os="linux"))]
                    let result=self.play_material_preview(gui.clone(),req).map(|_|());
                    #[cfg(not(any(windows,target_os="linux")))]
                    let result:Result<(),String>=Err("Material Preview requires a supported host".into());
                    if let Err(e)=result{self.ctx.console.warn(e);self.ctx.ui_requests.push(UiRequest::OpenPanel("console".into()));}
                }
                UiRequest::PlayGameDebug(project)=>{
                    #[cfg(any(windows,target_os="linux"))]
                    let result=self.play_managed_debug(gui.clone(),project);
                    #[cfg(not(any(windows,target_os="linux")))]
                    let result:Result<(),String>=Err("Managed Game Debug requires a supported host".into());
                    if let Err(e)=result{self.ctx.console.warn(e);self.ctx.ui_requests.push(UiRequest::OpenPanel("console".into()));}
                }
                UiRequest::RestartScene3d(_,_) if !self.workbench.is_open("scene-3d")=>{},
                UiRequest::StartScene3d(projection,stamp)|UiRequest::RestartScene3d(projection,stamp)=>{
                    #[cfg(any(windows,target_os="linux"))]
                    let result=self.play_scene3d(gui.clone(),projection,stamp).map(|_|());
                    #[cfg(not(any(windows,target_os="linux")))]
                    let result:Result<(),String>=Err("Scene 3D preview is not supported on this editor host".into());
                    if let Err(e)=result{self.ctx.scene3d_status=Some(e.clone());self.ctx.console.warn(e);}
                }
                UiRequest::StopScene3d(id)=>{
                    if self.ctx.scene3d.as_ref().is_some_and(|s|s.session==id){
                        self.ctx.scene3d.as_mut().unwrap().restart=None;
                        if let Err(e)=self.stop_managed_game(id){self.ctx.console.warn(format!("Scene 3D Stop: {e:?}"));}
                    }
                }
                other=>keep.push(other),
            }
        }
        // New requests made by the launch (OpenPanel) must survive this pump.
        keep.append(&mut self.ctx.ui_requests);self.ctx.ui_requests=keep;
    }

    #[cfg(test)]
    pub(super) fn start_managed_game(
        &mut self,
        run: impl FnOnce(BuildSnapshot, GameWorkerContext) -> Result<GameShutdownOutcome, GameFailure>
            + Send + 'static,
    ) -> Result<GameSessionId, GameStartError> {
        self.start_with_snapshot(self.ctx.capture_build_snapshot(), run)
    }

    /// Only trusted crate code can supply the adapter. Capture the authored
    /// scene once before spawning the worker.
    fn start_with_snapshot(
        &mut self, snapshot: BuildSnapshot,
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
        let id = self.game.start(move |worker| run(snapshot, worker))
            .map_err(GameStartError::Worker)?;
        self.ctx.set_runtime_reservation(Some(RuntimeReservation::Game));
        self.sync_camera_view();
        Ok(id)
    }

    fn sync_camera_view(&mut self) {
        let scene_current=self.ctx.scene3d.as_ref().is_some_and(|s|s.capture.current(&self.ctx));
        if let Some(s)=&mut self.ctx.scene3d{
            s.phase=self.game.phase().unwrap_or(crate::application::managed_game_lifecycle::GameRuntimePhase::Stopping);
            let current=scene_current&&!s.stale&&self.game.session()==Some(s.session);
            s.frame=if current{self.game.ready_frame()}else{None};
            s.input=if current{self.game.ready_input()}else{None};
            self.ctx.game_phase=None;self.ctx.camera_frame=None;self.ctx.camera_input=None;self.ctx.game_debug=None;
        }else{
            self.ctx.game_phase = self.game.phase();
            self.ctx.camera_frame = self.game.ready_frame();
            self.ctx.camera_input = if self.ctx.material_preview.is_some(){None}else{self.game.ready_input()};
            self.ctx.game_debug=if self.ctx.debug_source.is_some(){self.game.ready_debug()}else{None};
        }
        if self.ctx.camera_frame.is_none() {
            self.ctx.camera_captured = false;
            self.ctx.camera_pilot = false;
        }
    }

    pub(crate) fn stop_managed_game(&mut self, id: GameSessionId) -> Result<bool, GameSessionError> {
        let first = self.game.request_stop(id)?;
        self.sync_camera_view();
        Ok(first)
    }

    /// Return whether another frame is needed, independently of the
    /// admission lock. An uncertain cleanup has no worker left to poll.
    pub(super) fn poll_managed_game(&mut self) -> bool {
        // Bind frame admission to exact source activation, history and
        // editor visibility. A stale snapshot is never painted into a new doc.
        let stale=self.ctx.scene3d.as_ref().filter(|s|!s.stale&&!s.capture.current(&self.ctx)).map(|s|s.session);
        if let Some(id)=stale{
            if let Some(s)=&mut self.ctx.scene3d{s.stale=true;s.frame=None;}
            self.ctx.scene3d_status=Some(if self.ctx.scene3d.as_ref().is_some_and(|s|s.restart.is_some()){"Mesh placed; rebuilding Scene 3D after confirmed Stop…"}else{"Scene changed; preview stopped. Start again to refresh."}.into());
            let _=self.stop_managed_game(id);
        }
        if let Some(terminal) = self.game.poll() {
            self.ctx.game_debug=None;self.ctx.debug_source=None;self.ctx.material_preview=None;
            let restart=self.ctx.scene3d.take().and_then(|s|{
                if !s.stale{self.ctx.scene3d_status=Some(format!("Scene 3D: {terminal:?}"));}
                s.restart
            });
            let quarantine = self.game.quarantine();
            self.ctx.set_runtime_reservation(quarantine.map(|_| RuntimeReservation::GameQuarantined));
            if quarantine.is_some() || matches!(&terminal, GameTerminal::Failed(_)) {
                self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("console".into()));
            }
            if quarantine.is_none()&&matches!(&terminal,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))
                &&self.workbench.is_open("scene-3d")&&let Some((projection,stamp))=restart&&stamp.is_current(&self.ctx){
                self.ctx.ui_requests.push(crate::application::UiRequest::RestartScene3d(projection,stamp));
            }
            match (quarantine, terminal) {
                (Some(q), _) => self.ctx.console.error(format!(
                    "Game {} cleanup unconfirmed ({:?}). Runtime operations are blocked",
                    q.session.get(), q.reason
                )),
                (None, GameTerminal::Failed(GameFailure::RendererAsset)) => self.ctx.console.error(
                    "Camera V2: cannot use the selected Renderer Asset. Check its file, feature settings and Material/Sprite dependencies."),
                (None, GameTerminal::Failed(reason)) => {
                    self.ctx.console.error(format!("Game failed: {reason:?}"));
                }
                (None, GameTerminal::Stopped(outcome)) => {
                    self.ctx.console.info(format!("Game stopped: {outcome:?}"));
                }
            }
        }
        self.sync_camera_view();
        crate::application::scene3d_edit::finish_live(&mut self.ctx);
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
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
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

use super::*;
use crate::{
    application::commands::{NodeField, SetNodeField},
    domain::Vec3,
    infrastructure::{
        game_runtime_stage::{TrustedGameStage, generic_camera_snapshot},
        scene_export::{export_scene, registry::ProjectRegistry},
    },
};
use sha2::{Digest, Sha256};

enum Shutdown { Stop, CloseWindow }

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_stop() {
    verify(Shutdown::Stop);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_window_close() {
    verify(Shutdown::CloseWindow);
}

fn scene_digest(app: &EditorApp) -> String {
    let scene = export_scene(&app.ctx.scene, app.ctx.scene_url.as_deref().unwrap(),
        &ProjectRegistry::default()).unwrap();
    assert!(scene.warnings.is_empty());
    format!("{:x}", Sha256::digest(serde_json::to_vec_pretty(&scene.table).unwrap()))
}

fn verify(shutdown: Shutdown) {
    let (_root, gui, mut app) = editor();
    let authored = generic_camera_snapshot();
    app.screenshot = None;
    app.ctx.scene = authored.scene;
    app.ctx.scene_url = authored.scene_url;
    app.ctx.profile.project.design_width = authored.design.0;
    app.ctx.profile.project.design_height = authored.design.1;
    app.ctx.history.clear();
    app.ctx.selection.clear();
    let expected = scene_digest(&app);
    let stage = TrustedGameStage::from_host_environment().unwrap();
    let id = app.start_managed_game(move |snapshot, worker| stage.run_editor_camera(snapshot, worker)).unwrap();
    assert_eq!(app.game.phase(), Some(GameRuntimePhase::Building));
    assert!(app.game.ready_artifact().is_none());

    let camera = app.ctx.scene.nodes().find(|n| n.component("cc.Camera").is_some()).unwrap().id;
    app.ctx.execute(Box::new(SetNodeField::new(camera, NodeField::Position(Vec3::new(17., 9., 115.)))));
    let edited = scene_digest(&app);
    assert_ne!(expected, edited);
    let history = app.ctx.history.labels();
    assert!(app.ctx.history.is_dirty());

    let deadline = Instant::now() + Duration::from_secs(390);
    while app.game.phase() != Some(GameRuntimePhase::Running) {
        assert!(Instant::now() < deadline, "EditorApp Camera readiness deadline");
        assert!(app.poll_managed_game(), "Game ended before Running: {:?}", app.game.last_terminal());
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.game.session(), Some(id));
    assert_eq!(app.game.ready_artifact().unwrap().scene_sha256(), expected);
    assert_blocked(&mut app);

    let deadline = Instant::now() + Duration::from_secs(20);
    match shutdown {
        Shutdown::Stop => {
            assert_eq!(app.stop_managed_game(id), Ok(true));
            assert!(app.ctx.runtime_reserved() && app.game.ready_artifact().is_none());
            while app.poll_managed_game() {
                assert!(Instant::now() < deadline, "EditorApp Stop deadline");
                thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(app.check_runtime_admission(), Ok(()));
        }
        Shutdown::CloseWindow => {
            app.ctx.post("preview", serde_json::json!({"target":"editor"}));
            assert_eq!(close_frame(&gui, &mut app, true), (true, false));
            assert!(app.game.ready_artifact().is_none());
            while !close_frame(&gui, &mut app, false).1 {
                assert!(Instant::now() < deadline, "EditorApp close deadline");
                thread::sleep(Duration::from_millis(20));
            }
            assert!(std::iter::from_fn(|| app.ctx.next_message()).any(|m| m.name == "preview"));
            assert_eq!(app.check_runtime_admission(), Err(PreviewStartError::Closing));
        }
    }
    assert_eq!(app.game.last_terminal(), Some((id,
        GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    assert!(app.game.session().is_none() && app.game.quarantine().is_none());
    assert!(!app.ctx.runtime_reserved() && !app.ctx.playing);
    assert_eq!(scene_digest(&app), edited);
    assert_eq!(app.ctx.history.labels(), history);
    assert!(app.ctx.history.is_dirty());
}

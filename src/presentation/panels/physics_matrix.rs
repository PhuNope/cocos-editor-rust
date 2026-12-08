//! Collision matrix viewer and explicit detached draft editor.
//! IO is performed only through application use cases on user actions.
use egui::{RichText, Ui};

use crate::domain::physics::{CollisionMatrix, CollisionGroupNames};
use crate::application::ports::CollisionMatrixDocument;
use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct PhysicsMatrixPanel {
    configured_only: bool,
    selected: (usize, usize),
    draft: Option<CollisionMatrixDocument>,
    status: Option<String>,
    #[cfg(test)]
    hitboxes: std::collections::BTreeMap<String, egui::Rect>,
}

impl Panel for PhysicsMatrixPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        #[cfg(test)]
        self.hitboxes.clear();
        ui.heading("Physics 2D Collision Matrix");
        ui.label("Authoring settings. Not a runtime contact monitor.");
        if self.draft.is_some() {
            self.draft_ui(ui, env);
            return;
        }
        if let Some(status) = &self.status { ui.label(status); }
        let backend = match &env.ctx.physics_backend {
            Err(error) => {
                ui.label(RichText::new("Invalid physics configuration").strong());
                ui.label(error);
                return;
            }
            Ok(None) => {
                ui.label("No explicit Physics Web backend configured.");
                return;
            }
            Ok(Some(backend)) => backend,
        };
        ui.label(format!("Backend: {}", backend.descriptor.label));
        let can_edit = !env.ctx.build_busy() && !env.ctx.packages_busy() && !env.ctx.playing;
        if self.clicked("edit", ui.add_enabled(can_edit, egui::Button::new("Edit matrix..."))) {
            match env.ctx.load_collision_matrix() {
                Ok(document) => { self.draft = Some(document); self.status = None; }
                Err(error) => self.status = Some(error),
            }
            return;
        }
        let Some(matrix) = &backend.collision_matrix else {
            ui.label("No explicit collision matrix. The external player's matrix is preserved.");
            return;
        };
        self.matrix_ui(ui, matrix, &env.ctx.profile.project.physics_group_names);
        ui.separator();
        ui.label("Source: settings/physics-web.json (refreshed by project polling).");
        ui.label("An undeclared row exports a zero mask but fails preflight if an authored component uses that category.");
        ui.label("Allowed pairs are necessary for collision, not proof of contact. Body type, joint rules and solver state also matter.");
    }
}

impl PhysicsMatrixPanel {
    // Record actual widget bounds only in the headless test build. Tests send
    // pointer events to these bounds; they do not invoke edit handlers directly.
    fn clicked(&mut self, _key: &str, response: egui::Response) -> bool {
        #[cfg(test)]
        self.hitboxes.insert(_key.to_owned(), response.rect);
        response.clicked()
    }

    fn draft_ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        // Take the detached document so matrix_ui can update selection.
        let Some(mut document) = self.draft.take() else { return; };
        ui.label(RichText::new("Draft — not saved. Apply changes project settings, not scene history.").strong());
        if let Some(status) = &self.status { ui.label(status); }
        if let Some(matrix) = &mut document.matrix {
            self.matrix_ui(ui, matrix, &env.ctx.profile.project.physics_group_names);
            let (a, b) = self.selected;
            let pair = matrix.allows_pair(a, b);
            ui.horizontal_wrapped(|ui| {
                for bit in [a, b].into_iter().take(if a == b { 1 } else { 2 }) {
                    if matrix.row_mask(bit).is_none() {
                        if self.clicked(if bit == a { "declare-a" } else { "declare-b" }, ui.button(format!("Declare bit {bit}"))) {
                            self.status = matrix.declare_group(bit).err();
                        }
                    } else if self.clicked(if bit == a { "remove-a" } else { "remove-b" }, ui.button(format!("Remove bit {bit}")).on_hover_text("Also removes all pairs involving this group")) {
                        self.status = matrix.remove_group(bit).err();
                    }
                }
                if let Some(allowed) = pair {
                    if self.clicked("toggle-pair", ui.button(if allowed { "Block pair" } else { "Allow pair" })) {
                        self.status = matrix.set_pair(a, b, !allowed).err();
                    }
                }
            });
            if self.clicked("inherit", ui.button("Use external player matrix instead")) {
                document.matrix = None;
                self.status = None;
            }
        } else {
            ui.label("The external player's matrix will be preserved.");
            if self.clicked("create", ui.button("Create explicit matrix (Default group self-collision only)")) {
                document.matrix = Some(CollisionMatrix::default_group_only());
                self.configured_only = false;
                self.selected = (0, 0);
                self.status = None;
            }
        }
        ui.separator();
        let mut cancel = false;
        let mut apply = false;
        let can_apply = !env.ctx.build_busy() && !env.ctx.packages_busy() && !env.ctx.playing;
        ui.horizontal(|ui| {
            apply = self.clicked("apply", ui.add_enabled(can_apply, egui::Button::new("Apply")));
            cancel = self.clicked("cancel", ui.button("Cancel"));
        });
        if cancel {
            self.status = None;
            return;
        }
        if apply {
            match env.ctx.save_collision_matrix(&document) {
                Ok(_) => { self.status = Some("Collision matrix saved.".into()); return; }
                Err(error) => self.status = Some(error),
            }
        }
        self.draft = Some(document);
    }

    fn matrix_ui(&mut self, ui: &mut Ui, matrix: &CollisionMatrix, names: &CollisionGroupNames) {
        let count = (0..32).filter(|&bit| matrix.row_mask(bit).is_some()).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{count}/32 explicit groups"));
            let response = ui.checkbox(&mut self.configured_only, "Only configured groups");
            #[cfg(test)]
            self.hitboxes.insert("configured-only".into(), response.rect);
            let _ = response;
        });
        let groups: Vec<usize> = (0..32)
            .filter(|&bit| !self.configured_only || matrix.row_mask(bit).is_some())
            .collect();
        if !groups.contains(&self.selected.0) || !groups.contains(&self.selected.1) {
            if let Some(&first) = groups.first() {
                self.selected = (first, first);
            }
        }
        ui.label("+ Allowed   - Blocked   ? Undeclared");
        let (a, b) = self.selected;
        ui.label(RichText::new(format!("Selected pair: bit {a} / bit {b} — {}", pair_label(matrix.allows_pair(a, b)))).strong());
        describe_group(ui, matrix, names, a);
        if a != b {
            describe_group(ui, matrix, names, b);
        }

        egui::ScrollArea::both().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("physics-collision-matrix-grid").spacing([4.0, 3.0]).show(ui, |ui| {
                ui.label("Bit");
                for &b in &groups {
                    ui.label(RichText::new(format!("{b:02}")).monospace()).on_hover_text(names.label(b));
                }
                ui.end_row();
                for &a in &groups {
                    ui.label(RichText::new(format!("{a:02}")).monospace()).on_hover_text(names.label(a));
                    for &b in &groups {
                        let state = matrix.allows_pair(a, b);
                        let symbol = match state {
                            Some(true) => "+",
                            Some(false) => "-",
                            None => "?",
                        };
                        let selected = self.selected == (a, b) || self.selected == (b, a);
                        let response = ui.selectable_label(selected, RichText::new(symbol).monospace())
                            .on_hover_text(format!("{} [bit {a}] / {} [bit {b}]: {}", names.label(a), names.label(b), pair_label(state)));
                        #[cfg(test)]
                        self.hitboxes.insert(format!("pair:{a}:{b}"), response.rect);
                        if response.clicked() {
                            self.selected = (a, b);
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}

fn pair_label(state: Option<bool>) -> &'static str {
    match state {
        Some(true) => "Allowed",
        Some(false) => "Blocked",
        None => "Undeclared group",
    }
}

fn describe_group(ui: &mut Ui, matrix: &CollisionMatrix, names: &CollisionGroupNames, bit: usize) {
    // All indices originate from the fixed 0..32 domain above.
    let category = 1u32 << bit;
    let mask = match matrix.row_mask(bit) {
        Some(mask) => format!("0x{mask:08X} ({mask})"),
        None => "undeclared (exports zero)".to_owned(),
    };
    ui.label(format!("{} [bit {bit}]: category {category} (signed {}), mask {mask}", names.label(bit), category as i32));
}

#[cfg(test)]
mod input_tests {
    use super::*;
    use crate::application::{EditorContext, profile::EditorProfile};
    use crate::domain::physics::ConfiguredPhysicsBackend;
    use crate::extension::registry::Registries;
    use crate::infrastructure::{
        build::{FsCollisionMatrixStore, configured_physics_backend},
        fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths},
    };
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
    use serde_json::{Value, json};
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("cocos-matrix-ui-{}-{}",
                std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&root).unwrap();
            fs::create_dir(root.join("settings")).unwrap();
            Self(root)
        }
        fn config_path(&self) -> PathBuf { self.0.join("settings/physics-web.json") }
    }
    impl Drop for Root {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    // Production Panel::ui, EditorContext use cases and filesystem adapter.
    // Only the OS window and texture backend are absent.
    struct Harness {
        root: Root,
        gui: egui::Context,
        ctx: EditorContext,
        reg: Registries,
        panel: PhysicsMatrixPanel,
    }

    impl Harness {
        fn new(matrix: Option<Value>) -> Self {
            let root = Root::new();
            let mut config = json!({
                "expectedManifestSha256": "a".repeat(64),
                "capacity": 48, "solverSubsteps": 4, "timeoutMs": 1234,
            });
            if let Some(matrix) = matrix { config["collisionMatrix"] = matrix; }
            fs::write(root.config_path(), serde_json::to_vec(&config).unwrap()).unwrap();
            let paths = ProjectPaths { root: root.0.clone() };
            let mut ctx = EditorContext::new(EditorProfile::default(),
                Box::new(FsSceneRepository { paths: paths.clone() }),
                Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
            ctx.physics_backend = configured_physics_backend(&root.0);
            ctx.set_collision_matrix_store(Box::new(FsCollisionMatrixStore { root: root.0.clone() }));
            let mut h = Self { root, gui: egui::Context::default(), ctx,
                reg: Registries::default(), panel: PhysicsMatrixPanel::default() };
            h.frame(vec![]);
            h.frame(vec![]);
            h
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))),
                events, focused: true, ..Default::default()
            };
            let (panel, ctx, reg) = (&mut self.panel, &mut self.ctx, &self.reg);
            let mut output = self.gui.run_ui(input, |ui| {
                panel.ui(ui, &mut PanelEnv { ctx, reg, focused: true });
            });
            output.textures_delta.clear();
        }

        fn click(&mut self, key: &str) {
            self.frame(vec![]);
            self.frame(vec![]);
            let pos = self.panel.hitboxes.get(key)
                .unwrap_or_else(|| panic!("Missing control {key}")).center();
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary,
                    pressed, modifiers: Default::default() }]);
            }
            self.frame(vec![]);
        }

        fn bytes(&self) -> Vec<u8> { fs::read(self.root.config_path()).unwrap() }
        fn config(&self) -> Value { serde_json::from_slice(&self.bytes()).unwrap() }
        fn cache(&self) -> &ConfiguredPhysicsBackend {
            self.ctx.physics_backend.as_ref().unwrap().as_ref().unwrap()
        }
        fn draft_matrix(&self) -> &CollisionMatrix {
            self.panel.draft.as_ref().unwrap().matrix.as_ref().unwrap()
        }
        fn select_high_pair(&mut self) {
            if !self.panel.configured_only { self.click("configured-only"); }
            self.click("pair:0:31");
            assert_eq!(self.panel.selected, (0, 31));
        }
    }

    #[test]
    fn actual_pointer_edit_cancel_and_apply_preserve_scene_history() {
        let mut h = Harness::new(Some(json!({"0":1,"31":0})));
        let original = h.bytes();
        h.click("edit");
        h.select_high_pair();
        h.click("toggle-pair");
        assert_eq!(h.draft_matrix().allows_pair(0, 31), Some(true));
        assert_eq!(h.draft_matrix().allows_pair(31, 0), Some(true));
        assert_eq!(h.cache().collision_matrix.as_ref().unwrap().allows_pair(0, 31), Some(false));
        assert_eq!(h.bytes(), original);
        h.click("cancel");
        assert!(h.panel.draft.is_none());
        assert_eq!(h.bytes(), original);

        h.click("edit");
        h.select_high_pair();
        h.click("toggle-pair");
        h.click("apply");
        assert!(h.panel.draft.is_none(), "{:?}", h.panel.status);
        assert_eq!(h.config()["collisionMatrix"], json!({"0":2147483649u32,"31":1}));
        assert_eq!(h.config()["capacity"], 48);
        assert_eq!(h.config()["timeoutMs"], 1234);
        assert_eq!(h.cache().collision_matrix.as_ref().unwrap().allows_pair(31, 0), Some(true));
        assert_eq!(h.ctx.history.len(), 0);
    }

    #[test]
    fn actual_pointer_stale_draft_is_retained_until_cancel_and_reload() {
        let mut h = Harness::new(Some(json!({"0":1,"31":0})));
        h.click("edit");
        h.select_high_pair();
        h.click("toggle-pair");
        let mut external = h.config();
        external["capacity"] = json!(96);
        fs::write(h.root.config_path(), serde_json::to_vec(&external).unwrap()).unwrap();
        let changed = h.bytes();
        h.click("apply");
        assert!(h.panel.status.as_deref().unwrap_or("").contains("changed"));
        assert_eq!(h.draft_matrix().allows_pair(0, 31), Some(true));
        assert_eq!(h.cache().collision_matrix.as_ref().unwrap().allows_pair(0, 31), Some(false));
        assert_eq!(h.bytes(), changed);

        h.click("cancel");
        h.click("edit");
        h.select_high_pair();
        h.click("toggle-pair");
        h.click("apply");
        assert!(h.panel.draft.is_none(), "{:?}", h.panel.status);
        assert_eq!(h.config()["capacity"], 96);
        assert_eq!(h.config()["collisionMatrix"], json!({"0":2147483649u32,"31":1}));
        assert_eq!(h.ctx.history.len(), 0);
    }

    #[test]
    fn actual_pointer_create_remove_and_inherit_require_apply_and_idle_editor() {
        let mut h = Harness::new(None);
        let original = h.bytes();
        h.click("edit");
        h.click("create");
        assert_eq!(h.draft_matrix().authored_settings(), json!({"0":1}));
        assert_eq!(h.bytes(), original);
        h.ctx.playing = true;
        h.click("apply");
        assert!(h.panel.draft.is_some());
        assert_eq!(h.bytes(), original);
        assert!(h.ctx.save_collision_matrix(h.panel.draft.as_ref().unwrap()).is_err());
        h.ctx.playing = false;
        // The grid has one declared row; select an undeclared column in
        // the first visible row, then exercise the real declare control.
        h.click("pair:0:1");
        assert_eq!(h.panel.selected, (0, 1));
        h.click("declare-b");
        assert_eq!(h.draft_matrix().row_mask(1), Some(0));
        h.click("toggle-pair");
        assert_eq!(h.draft_matrix().allows_pair(0, 1), Some(true));
        h.click("remove-b");
        assert_eq!(h.draft_matrix().authored_settings(), json!({"0":1}));
        h.click("apply");
        assert_eq!(h.config()["collisionMatrix"], json!({"0":1}));
        assert!(h.panel.draft.is_none(), "{:?}", h.panel.status);

        let explicit = h.bytes();
        h.click("edit");
        h.click("inherit");
        assert!(h.panel.draft.as_ref().unwrap().matrix.is_none());
        assert_eq!(h.bytes(), explicit);
        h.click("cancel");
        assert_eq!(h.bytes(), explicit);
        h.click("edit");
        h.click("inherit");
        h.click("apply");
        assert!(h.config().get("collisionMatrix").is_none());
        assert!(h.cache().collision_matrix.is_none());
        assert_eq!(h.ctx.history.len(), 0);
    }
}

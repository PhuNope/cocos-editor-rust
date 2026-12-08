//! Collision matrix viewer and explicit detached draft editor.
//! IO is performed only through application use cases on user actions.
use egui::{RichText, Ui};

use crate::domain::physics::CollisionMatrix;
use crate::application::ports::CollisionMatrixDocument;
use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct PhysicsMatrixPanel {
    configured_only: bool,
    selected: (usize, usize),
    draft: Option<CollisionMatrixDocument>,
    status: Option<String>,
}

impl Panel for PhysicsMatrixPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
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
        if ui.add_enabled(can_edit, egui::Button::new("Edit matrix...")).clicked() {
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
        self.matrix_ui(ui, matrix);
        ui.separator();
        ui.label("Source: settings/physics-web.json (refreshed by project polling).");
        ui.label("An undeclared row exports a zero mask but fails preflight if an authored component uses that category.");
        ui.label("Allowed pairs are necessary for collision, not proof of contact. Body type, joint rules and solver state also matter.");
    }
}

impl PhysicsMatrixPanel {
    fn draft_ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        // Take the detached document so matrix_ui can update selection.
        let Some(mut document) = self.draft.take() else { return; };
        ui.label(RichText::new("Draft — not saved. Apply changes project settings, not scene history.").strong());
        if let Some(status) = &self.status { ui.label(status); }
        if let Some(matrix) = &mut document.matrix {
            self.matrix_ui(ui, matrix);
            let (a, b) = self.selected;
            let pair = matrix.allows_pair(a, b);
            ui.horizontal_wrapped(|ui| {
                for bit in [a, b].into_iter().take(if a == b { 1 } else { 2 }) {
                    if matrix.row_mask(bit).is_none() {
                        if ui.button(format!("Declare bit {bit}")).clicked() {
                            self.status = matrix.declare_group(bit).err();
                        }
                    } else if ui.button(format!("Remove bit {bit}")).on_hover_text("Also removes all pairs involving this group").clicked() {
                        self.status = matrix.remove_group(bit).err();
                    }
                }
                if let Some(allowed) = pair {
                    if ui.button(if allowed { "Block pair" } else { "Allow pair" }).clicked() {
                        self.status = matrix.set_pair(a, b, !allowed).err();
                    }
                }
            });
            if ui.button("Use external player matrix instead").clicked() {
                document.matrix = None;
                self.status = None;
            }
        } else {
            ui.label("The external player's matrix will be preserved.");
            if ui.button("Create explicit matrix (Default group self-collision only)").clicked() {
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
            apply = ui.add_enabled(can_apply, egui::Button::new("Apply")).clicked();
            cancel = ui.button("Cancel").clicked();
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

    fn matrix_ui(&mut self, ui: &mut Ui, matrix: &CollisionMatrix) {
        let count = (0..32).filter(|&bit| matrix.row_mask(bit).is_some()).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{count}/32 explicit groups"));
            ui.checkbox(&mut self.configured_only, "Only configured groups");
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
        describe_group(ui, matrix, a);
        if a != b {
            describe_group(ui, matrix, b);
        }

        egui::ScrollArea::both().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("physics-collision-matrix-grid").spacing([4.0, 3.0]).show(ui, |ui| {
                ui.label("Bit");
                for &b in &groups {
                    ui.label(RichText::new(format!("{b:02}")).monospace());
                }
                ui.end_row();
                for &a in &groups {
                    ui.label(RichText::new(format!("{a:02}")).monospace());
                    for &b in &groups {
                        let state = matrix.allows_pair(a, b);
                        let symbol = match state {
                            Some(true) => "+",
                            Some(false) => "-",
                            None => "?",
                        };
                        let selected = self.selected == (a, b) || self.selected == (b, a);
                        let response = ui.selectable_label(selected, RichText::new(symbol).monospace())
                            .on_hover_text(format!("Bit {a} / bit {b}: {}", pair_label(state)));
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

fn describe_group(ui: &mut Ui, matrix: &CollisionMatrix, bit: usize) {
    // All indices originate from the fixed 0..32 domain above.
    let category = 1u32 << bit;
    let mask = match matrix.row_mask(bit) {
        Some(mask) => format!("0x{mask:08X} ({mask})"),
        None => "undeclared (exports zero)".to_owned(),
    };
    ui.label(format!("Bit {bit}: category {category} (signed {}), mask {mask}", category as i32));
}

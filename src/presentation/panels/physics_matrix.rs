//! Read-only projection of the validated authoring matrix. The composition
//! root refreshes configuration; drawing never reads or writes project files.
use egui::{RichText, Ui};

use crate::domain::physics::CollisionMatrix;
use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct PhysicsMatrixPanel {
    configured_only: bool,
    selected: (usize, usize),
}

impl Panel for PhysicsMatrixPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.heading("Physics 2D Collision Matrix");
        ui.label("Read-only authoring view. Not a runtime contact monitor.");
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

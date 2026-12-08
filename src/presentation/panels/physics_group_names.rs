//! Edit display names independently from the collision matrix. No runtime
//! category is declared, removed or remapped by this panel.
use egui::{RichText, Ui};
use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct PhysicsGroupNamesPanel {
    selected: usize,
    draft: Option<String>,
    status: Option<String>,
}

impl Panel for PhysicsGroupNamesPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.heading("Physics 2D Group Names");
        ui.label("Editor-only display names. Collision masks and category bits remain unchanged.");
        let names = &env.ctx.profile.project.physics_group_names;
        let previous = self.selected;
        egui::ComboBox::from_id_salt("physics-group-name-bit")
            .selected_text(format!("{} [bit {}]", names.label(self.selected), self.selected))
            .show_ui(ui, |ui| {
                for bit in 0..32 {
                    ui.selectable_value(&mut self.selected, bit, format!("{} [bit {bit}]", names.label(bit)));
                }
            });
        if previous != self.selected {
            self.draft = None;
            self.status = None;
        }
        let category = 1u32 << self.selected;
        ui.label(format!("Category {category} (signed {})", category as i32));
        let current = names.custom_name(self.selected).map(str::to_owned);
        let text = self.draft.get_or_insert_with(|| current.clone().unwrap_or_default());
        ui.horizontal(|ui| {
            ui.label("Custom name");
            ui.text_edit_singleline(text);
        });
        let candidate = text.clone();
        let can_save = !env.ctx.build_busy() && !env.ctx.packages_busy() && !env.ctx.playing;
        let mut action = None;
        ui.horizontal(|ui| {
            if ui.add_enabled(can_save, egui::Button::new("Save name")).clicked() {
                action = Some(Some(candidate.as_str()));
            }
            if ui.add_enabled(can_save && current.is_some(), egui::Button::new("Clear custom name")).clicked() {
                action = Some(None);
            }
            if ui.button("Cancel edit").clicked() {
                self.draft = None;
                self.status = None;
            }
        });
        if let Some(name) = action {
            match env.ctx.edit_physics_group_name(self.selected, name) {
                Ok(()) => {
                    self.draft = None;
                    self.status = Some("Group label saved.".into());
                }
                Err(error) => self.status = Some(error),
            }
        }
        if let Some(status) = &self.status { ui.label(RichText::new(status)); }
        ui.separator();
        ui.label("Bit 0 retains Default collider inheritance regardless of its display name.");
        ui.label("Names are saved in project settings; use Physics Collision Matrix to configure collision behavior.");
    }
}

#[cfg(test)]
mod tests {
    use crate::application::{EditorContext, profile::{EditorProfile, ProjectProfile}};
    use crate::infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, FsSettingsStore, ProjectPaths};
    use std::{fs, path::PathBuf};

    struct Root(PathBuf);
    impl Drop for Root { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn names_persist_without_touching_matrix_and_failed_save_does_not_publish() {
        let root = Root(std::env::temp_dir().join(format!("cocos-group-names-test-{}", std::process::id())));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("settings")).unwrap();
        let physics = root.0.join("settings/physics-web.json");
        fs::write(&physics, b"unchanged physics configuration").unwrap();
        let paths = ProjectPaths { root: root.0.clone() };
        let mut ctx = EditorContext::new(EditorProfile::default(),
            Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths: paths.clone(), types: Default::default(), max_entries: 0 }));
        assert!(ctx.edit_physics_group_name(31, Some("Enemy")).is_err());
        assert_eq!(ctx.profile.project.physics_group_names.label(31), "Group 31");
        ctx.set_settings_store(Box::new(FsSettingsStore { user_dir: root.0.join("user"), project: paths }));
        ctx.edit_physics_group_name(31, Some("Enemy")).unwrap();
        let saved = root.0.join("settings/project.json");
        let profile: ProjectProfile = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
        assert_eq!(profile.physics_group_names.label(31), "Enemy");
        assert_eq!(fs::read(&physics).unwrap(), b"unchanged physics configuration");
        ctx.playing = true;
        assert!(ctx.edit_physics_group_name(31, Some("Other")).is_err());
        ctx.playing = false;
        fs::remove_file(&saved).unwrap();
        fs::create_dir(&saved).unwrap();
        assert!(ctx.edit_physics_group_name(31, Some("Other")).is_err());
        assert_eq!(ctx.profile.project.physics_group_names.label(31), "Enemy");
        assert_eq!(ctx.history.len(), 0);
    }
}

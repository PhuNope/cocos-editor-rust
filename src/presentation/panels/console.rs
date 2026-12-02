//! Console panel: editor log with level filter, search, collapse counter and clear.
//! Font size and line height come from the profile (the original's defaults 12 / 24).

use egui::{RichText, Ui};

use crate::application::console::LogLevel;
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::theme;

pub struct ConsolePanel {
    filter: Option<LogLevel>,
    search: String,
    initialized: bool,
}

impl Default for ConsolePanel {
    fn default() -> Self {
        Self { filter: None, search: String::new(), initialized: false }
    }
}

impl Panel for ConsolePanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        let prof = env.ctx.profile.console.clone();
        if !self.initialized {
            self.filter = match prof.filter_type.as_str() {
                "all" => None,
                other => Some(LogLevel::parse(other)),
            };
            self.initialized = true;
        }
        let pal = theme::palette(ui);
        ui.horizontal(|ui| {
            if ui.button("Clear").clicked() {
                env.ctx.console.clear();
            }
            ui.separator();
            let c = &env.ctx.console;
            let counts = [(None, "All".to_owned()), (Some(LogLevel::Log), format!("Log {}", c.count(LogLevel::Log))), (Some(LogLevel::Info), format!("Info {}", c.count(LogLevel::Info))), (Some(LogLevel::Warn), format!("Warn {}", c.count(LogLevel::Warn))), (Some(LogLevel::Error), format!("Error {}", c.count(LogLevel::Error)))];
            for (lvl, label) in counts {
                if ui.selectable_label(self.filter == lvl, label).clicked() {
                    self.filter = lvl;
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search").desired_width(f32::INFINITY));
        });
        ui.separator();
        let search = self.search.to_lowercase();
        let rows: Vec<_> = env
            .ctx
            .console
            .entries()
            .iter()
            .filter(|e| self.filter.is_none_or(|f| f == e.level))
            .filter(|e| search.is_empty() || e.text.to_lowercase().contains(&search))
            .cloned()
            .collect();
        let row_h = prof.line_height.max(prof.font_size + 4.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show_rows(ui, row_h, rows.len(), |ui, range| {
            for e in &rows[range] {
                let color = match e.level {
                    LogLevel::Log => pal.text,
                    LogLevel::Info => pal.info,
                    LogLevel::Warn => pal.warn,
                    LogLevel::Error => pal.error,
                };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::hover());
                let mut x = rect.left() + 4.0;
                let font = egui::FontId::monospace(prof.font_size);
                if prof.display_date {
                    let secs = e.time.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    let t = format!("{:02}:{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60, secs % 60);
                    let g = ui.painter().text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, t, font.clone(), pal.text_weak);
                    x = g.right() + 8.0;
                }
                let g = ui.painter().text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, format!("[{}]", e.source), font.clone(), pal.text_weak);
                ui.painter().text(egui::pos2(g.right() + 6.0, rect.center().y), egui::Align2::LEFT_CENTER, &e.text, font.clone(), color);
                if e.count > 1 {
                    ui.painter().text(rect.right_center() - egui::vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, e.count.to_string(), font, pal.text_weak);
                }
                ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], (1.0, pal.border));
            }
        });
        if rows.is_empty() {
            ui.label(RichText::new("No messages").weak());
        }
    }
}

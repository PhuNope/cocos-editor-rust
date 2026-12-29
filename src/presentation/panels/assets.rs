//! Assets panel: the project's `assets` folder as a tree. Select to inspect, double-click a
//! scene to open it, drag images into the scene or into asset fields, create / rename / delete.

use std::collections::HashSet;

use egui::{Align2, Color32, FontId, RichText, Sense, Ui, vec2};

use crate::application::{EditorContext, Selection};
use crate::domain::asset::AssetInfo;
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::theme;

/// Drag payload: an asset uuid.
#[derive(Clone, Debug)]
pub struct AssetDrag(pub String);

#[derive(Default)]
pub struct AssetsPanel {
    collapsed: HashSet<String>,
    filter: String,
    renaming: Option<(String, String, bool)>,
    scanned: bool,
    /// A prefab instance dropped into Assets: ask Original Prefab or Prefab Variant (Unity).
    pending_prefab: Option<(crate::domain::NodeId, String)>,
}

const ROW_H: f32 = 20.0;

const SO_TEMPLATE: &str = include_str!("../../../data/templates/NewData.ts");

const SCRIPT_TEMPLATE: &str = "import { _decorator, Component } from 'cc';\nconst { ccclass, property } = _decorator;\n\n@ccclass('NewComponent')\nexport class NewComponent extends Component {\n    start() {}\n\n    update(deltaTime: number) {}\n}\n";

impl Panel for AssetsPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        if !self.scanned {
            env.ctx.refresh_assets();
            self.scanned = true;
        }
        ui.horizontal(|ui| {
            ui.menu_button(RichText::new("+").strong(), |ui| {
                create_menu(ui, env.ctx, "db://assets")
            });
            if ui.button("⟳").on_hover_text("Refresh").clicked() {
                env.ctx.refresh_assets();
            }
            if ui.small_button("IDs").on_hover_text("Asset Identity: migrate, move and repair stable UUIDs").clicked(){
                env.ctx.post("open-panel",serde_json::json!({"panel":"asset-identity"}));
            }

            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Search assets (t:texture, t:EnemyConfig)")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.separator();
        let assets = env.ctx.assets.clone();
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let q = crate::application::search::SearchQuery::parse(&self.filter);
                if !q.is_empty() {
                    for a in assets.iter().filter(|a| !a.is_dir && q.matches_asset(a)) {
                        self.row(ui, env, a, 0, &assets);
                    }
                    return;
                }
                if let Some(root) = assets.first() {
                    self.tree(ui, env, root, 0, &assets);
                }
                // The visible space under the last row (a scroll area's own size can be unbounded).
                let top = ui.cursor().min;
                let rest_rect = egui::Rect::from_min_max(
                    top,
                    egui::pos2(
                        ui.clip_rect().right().max(top.x + 40.0),
                        ui.clip_rect().bottom().max(top.y + 30.0),
                    ),
                );
                let rest = ui.allocate_rect(rest_rect, Sense::click());
                rest.context_menu(|ui| create_menu(ui, env.ctx, "db://assets"));
                // A node dragged from the Hierarchy becomes a prefab.
                if let Some(n) = crate::presentation::dnd::released::<
                    crate::presentation::panels::hierarchy::NodeDrag,
                >(&rest)
                {
                    self.node_dropped(env, n.0, "db://assets");
                }
            });
        self.prefab_choice(ui, env);
    }
}

impl AssetsPanel {
    /// A node dropped into a folder: a plain node becomes a prefab; a prefab instance asks
    /// whether to make a new original prefab or a variant of the one it comes from.
    fn node_dropped(&mut self, env: &mut PanelEnv, node: crate::domain::NodeId, folder: &str) {
        let instance_root = env
            .ctx
            .scene
            .node(node)
            .and_then(|n| n.prefab.as_ref())
            .is_some_and(|l| l.root);
        if instance_root {
            self.pending_prefab = Some((node, folder.to_owned()));
        } else {
            env.ctx.create_prefab(node, folder);
        }
    }

    fn prefab_choice(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        let Some((node, folder)) = self.pending_prefab.clone() else {
            return;
        };
        let name = env
            .ctx
            .scene
            .node(node)
            .map(|n| n.name.clone())
            .unwrap_or_default();
        let base = env
            .ctx
            .scene
            .node(node)
            .and_then(|n| n.prefab.as_ref())
            .and_then(|l| env.ctx.asset(&l.asset))
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let mut open = true;
        let mut done = false;
        egui::Window::new("Create Prefab").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).open(&mut open).show(ui.ctx(), |ui| {
            ui.label(format!("Would you like to create a new original prefab or a variant of {base}?"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Original Prefab").on_hover_text(format!("A new prefab from {name}, unrelated to {base}")).clicked() {
                    env.ctx.unlink_prefab(node);
                    env.ctx.create_prefab(node, &folder);
                    done = true;
                }
                if ui.button(RichText::new("Prefab Variant").strong()).on_hover_text(format!("Inherits {base}: keeps only {name}'s changes, and follows edits to {base}")).clicked() {
                    env.ctx.create_variant_from_instance(node, &folder);
                    done = true;
                }
                if ui.button("Cancel").clicked() {
                    done = true;
                }
            });
        });
        if done || !open {
            self.pending_prefab = None;
        }
    }
}

impl AssetsPanel {
    fn tree(
        &mut self,
        ui: &mut Ui,
        env: &mut PanelEnv,
        a: &AssetInfo,
        depth: usize,
        all: &[AssetInfo],
    ) {
        // Open the folders on the way to a pinged asset.
        if a.is_dir
            && let Some((url, age)) = crate::presentation::ping::current_ping(ui.ctx())
            && age < 0.1
            && url.starts_with(&format!("{}/", a.url))
        {
            self.collapsed.remove(&a.url);
        }
        self.row(ui, env, a, depth, all);
        if a.is_dir && !self.collapsed.contains(&a.url) {
            for c in &a.children {
                if let Some(child) = all.iter().find(|x| &x.url == c) {
                    self.tree(ui, env, child, depth + 1, all);
                }
            }
        }
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        env: &mut PanelEnv,
        a: &AssetInfo,
        depth: usize,
        _all: &[AssetInfo],
    ) {
        let pal = theme::palette(ui);
        let (rect, resp) = ui.allocate_exact_size(
            vec2(ui.available_width().max(160.0), ROW_H),
            Sense::click_and_drag(),
        );
        let selected = matches!(env.ctx.selection.current(), Selection::Asset(u) if *u == a.url);
        if selected {
            ui.painter().rect_filled(rect, 0.0, pal.selection);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, pal.hover);
        }
        let x0 = rect.left() + 4.0 + depth as f32 * 14.0;
        let open = !self.collapsed.contains(&a.url);
        if a.is_dir && !a.children.is_empty() {
            theme::tree_arrow(
                ui.painter(),
                egui::pos2(x0 + 4.0, rect.center().y),
                open,
                pal.text_weak,
            );
        }
        let decl = env.ctx.asset_types.decl(&a.asset_type);
        let icon = if a.is_dir {
            "📁"
        } else {
            decl.map(|d| d.icon.as_str())
                .filter(|i| !i.is_empty())
                .unwrap_or("📄")
        };
        let tint = decl
            .and_then(|d| d.color)
            .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
            .unwrap_or(if a.is_dir {
                Color32::from_rgb(220, 180, 90)
            } else {
                pal.icon
            });
        ui.painter().text(
            egui::pos2(x0 + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(12.0),
            tint,
        );

        let renaming = matches!(&self.renaming, Some((u, _, _)) if *u == a.url);
        if renaming {
            let r = egui::Rect::from_min_max(
                egui::pos2(x0 + 30.0, rect.top() + 1.0),
                egui::pos2(rect.right() - 4.0, rect.bottom() - 1.0),
            );
            let (_, text, first) = self.renaming.as_mut().expect("checked");
            let te = ui.put(r, egui::TextEdit::singleline(text));
            if *first {
                te.request_focus();
                *first = false;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.renaming = None;
            } else if te.lost_focus() {
                let (u, t, _) = self.renaming.take().expect("checked");
                if !t.trim().is_empty() && t != a.name {
                    env.ctx.rename_asset(&u, t.trim());
                }
            }
        } else {
            let mut name = a.name.clone();
            if env.ctx.scene_url.as_deref() == Some(a.url.as_str()) {
                name.push_str("  (open)");
            }
            ui.painter().text(
                egui::pos2(x0 + 30.0, rect.center().y),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(12.5),
                pal.text,
            );
        }

        if resp.clicked() {
            if a.is_dir
                && ui
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| p.x < x0 + 12.0)
            {
                self.toggle(&a.url);
            }
            env.ctx.selection.set(Selection::Asset(a.url.clone()));
        }
        if resp.double_clicked() {
            match a.asset_type.as_str() {
                "folder" => self.toggle(&a.url),
                "scene" => env
                    .ctx
                    .post("open-scene", serde_json::json!({ "url": a.url })),
                "script" => env
                    .ctx
                    .post("open-project-in-ide", serde_json::json!({ "file": a.url })),
                "prefab" => env
                    .ctx
                    .post("edit-prefab", serde_json::json!({ "url": a.url })),
                _ => {}
            }
        }
        if !a.is_dir {
            resp.dnd_set_drag_payload(AssetDrag(a.uuid.clone()));
        }
        // Drop a node on a folder (or a file in it) to save it as a prefab there.
        let folder = if a.is_dir {
            a.url.clone()
        } else {
            a.url
                .rsplit_once('/')
                .map(|x| x.0.to_owned())
                .unwrap_or_else(|| "db://assets".into())
        };
        if resp
            .dnd_hover_payload::<crate::presentation::panels::hierarchy::NodeDrag>()
            .is_some()
        {
            ui.painter()
                .rect_stroke(rect, 2.0, (1.5, pal.focus), egui::StrokeKind::Inside);
        }
        if let Some(n) = crate::presentation::dnd::released::<
            crate::presentation::panels::hierarchy::NodeDrag,
        >(&resp)
        {
            self.node_dropped(env, n.0, &folder);
        }
        // Pinged from an asset field ("Locate"): flash and scroll here.
        if let Some((url, age)) = crate::presentation::ping::current_ping(ui.ctx())
            && url == a.url
        {
            let alpha = ((1.0 - age / 2.0) * 120.0) as u8;
            ui.painter().rect_filled(
                rect,
                2.0,
                egui::Color32::from_rgba_unmultiplied(255, 200, 60, alpha),
            );
            if age < 0.1 {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
            ui.ctx().request_repaint();
        }
        let is_root = a.url == "db://assets";
        if a.editor_only && a.is_dir {
            // "E" badge: never built into the game.
            let p = egui::pos2(rect.right() - 14.0, rect.center().y);
            ui.painter().rect_filled(
                egui::Rect::from_center_size(p, egui::vec2(14.0, 13.0)),
                2.0,
                egui::Color32::from_rgb(150, 90, 30),
            );
            ui.painter().text(
                p,
                egui::Align2::CENTER_CENTER,
                "E",
                egui::FontId::proportional(10.0),
                egui::Color32::WHITE,
            );
        }
        resp.context_menu(|ui| {
            let parent = if a.is_dir {
                a.url.clone()
            } else {
                a.url
                    .rsplit_once('/')
                    .map(|x| x.0.to_owned())
                    .unwrap_or_else(|| "db://assets".into())
            };
            ui.menu_button("Create", |ui| create_menu(ui, env.ctx, &parent));
            ui.separator();
            if a.is_dir && !is_root {
                let named = crate::domain::asset::is_editor_folder_name(&a.name);
                let mut on = a.editor_only;
                let tip = if named {
                    "Folders named 'editor' are always editor-only"
                } else {
                    "Scripts here customise the editor and are never built into the game"
                };
                if ui
                    .add_enabled(!named, egui::Checkbox::new(&mut on, "Editor-only folder"))
                    .on_hover_text(tip)
                    .changed()
                {
                    env.ctx.set_editor_only(&a.url, on);
                    ui.close();
                }
            }
            if a.asset_type == "prefab"
                && ui
                    .button("Create Prefab Variant")
                    .on_hover_text("A prefab that inherits this one and keeps only its own changes")
                    .clicked()
            {
                if let Some(url) = env.ctx.create_prefab_variant(&a.uuid, None) {
                    env.ctx.selection.set(Selection::Asset(url));
                }
                ui.close();
            }
            if ui
                .add_enabled(!is_root, egui::Button::new("Rename"))
                .clicked()
            {
                self.renaming = Some((a.url.clone(), a.name.clone(), true));
                ui.close();
            }
            if ui
                .add_enabled(!is_root, egui::Button::new("Delete"))
                .clicked()
            {
                env.ctx.delete_asset(&a.url);
                ui.close();
            }
            ui.separator();
            if ui.button("Refresh").clicked() {
                env.ctx.refresh_assets();
                ui.close();
            }
        });
    }

    fn toggle(&mut self, url: &str) {
        if !self.collapsed.remove(url) {
            self.collapsed.insert(url.to_owned());
        }
    }
}

fn create_menu(ui: &mut Ui, ctx: &mut EditorContext, parent: &str) {
    if ui.button("📁 Folder").clicked() {
        ctx.create_asset_folder(parent);
        ui.close();
    }
    let types: Vec<(String, String)> = ctx
        .schemas
        .scriptables()
        .map(|s| (s.id.clone(), s.label()))
        .collect();
    ui.menu_button("📦 ScriptableObject", |ui| {
        if types.is_empty() {
            ui.label(RichText::new("No types yet: create a ScriptableObject script").weak());
        }
        for (id, label) in &types {
            if ui.button(label).on_hover_text(id).clicked() {
                ctx.create_scriptable(parent, id);
                ui.close();
            }
        }
    });
    if ui.button("📜 ScriptableObject script").clicked() {
        let name = (0..).map(|i| {
            if i == 0 {
                "NewData.ts".to_owned()
            } else {
                format!("NewData-{i:03}.ts")
            }
        });
        let name = name
            .into_iter()
            .find(|n| ctx.asset(&format!("{parent}/{n}")).is_none())
            .expect("infinite");
        let class = name.trim_end_matches(".ts").replace('-', "_");
        ctx.create_asset_file(
            parent,
            &name,
            SO_TEMPLATE.replace("NewData", &class).as_bytes(),
        );
        ui.close();
    }
    if ui.button("🎬 Scene").clicked() {
        let scene = crate::domain::Scene::new("New Scene");
        let json = serde_json::to_vec_pretty(&scene).unwrap_or_default();
        let name = (0..).map(|i| {
            if i == 0 {
                "New Scene.scene".to_owned()
            } else {
                format!("New Scene-{i:03}.scene")
            }
        });
        let name = name
            .into_iter()
            .find(|n| ctx.asset(&format!("{parent}/{n}")).is_none())
            .expect("infinite");
        ctx.create_asset_file(parent, &name, &json);
        ui.close();
    }
    if ui.button("📜 TypeScript").clicked() {
        let name = (0..).map(|i| {
            if i == 0 {
                "NewComponent.ts".to_owned()
            } else {
                format!("NewComponent-{i:03}.ts")
            }
        });
        let name = name
            .into_iter()
            .find(|n| ctx.asset(&format!("{parent}/{n}")).is_none())
            .expect("infinite");
        ctx.create_asset_file(parent, &name, SCRIPT_TEMPLATE.as_bytes());
        ui.close();
    }
}

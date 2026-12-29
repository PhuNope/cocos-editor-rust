//! Menus built from data: the main menu bar from every extension's `menu` contributions,
//! the "Create" menus from node templates. Clicking an entry posts its message.

use std::collections::BTreeMap;

use egui::Ui;

use crate::application::EditorContext;
use crate::extension::model::MenuItem;
use crate::extension::registry::Registries;

/// Fixed order of top-level menus (the original's File, Edit, Node, Panel, Extension, Developer, Help).
const TOP_ORDER: &[&str] = &["File", "Edit", "Node", "Project", "Panel", "Extension", "Developer", "Help"];

#[derive(Default)]
struct MenuTree<'a> {
    items: Vec<&'a MenuItem>,
    subs: BTreeMap<String, MenuTree<'a>>,
}

impl<'a> MenuTree<'a> {
    fn insert(&mut self, path: &[&str], item: &'a MenuItem) {
        match path.split_first() {
            None => self.items.push(item),
            Some((head, rest)) => self.subs.entry((*head).to_owned()).or_default().insert(rest, item),
        }
    }

    fn show(&self, ui: &mut Ui, ctx: &mut EditorContext, reg: &Registries) {
        let mut items = self.items.clone();
        items.sort_by_key(|i| i.order);
        for (name, sub) in &self.subs {
            ui.menu_button(name, |ui| sub.show(ui, ctx, reg));
        }
        if !self.subs.is_empty() && !items.is_empty() {
            ui.separator();
        }
        for it in items {
            if it.separator {
                ui.separator();
            }
            let mut b = egui::Button::new(&it.label);
            if let Some(s) = ctx.keymap.key_for(&it.message, &it.args) {
                b = b.shortcut_text(pretty_shortcut(&s));
            }
            let enabled = match it.message.as_str() {
                "undo" => ctx.history.can_undo(),
                "redo" => ctx.history.can_redo(),
                "remove-node" | "duplicate-node" | "copy-node" | "cut-node" => !ctx.selected_roots().is_empty(),
                _ => true,
            };
            let mut r = ui.add_enabled(enabled, b);
            if !it.owner.is_empty() && it.owner != "builtin" {
                r = r.on_hover_text(format!("from extension '{}'", it.owner));
            }
            #[cfg(test)]
            ui.ctx().data_mut(|data| data.insert_temp(
                egui::Id::unique(("test-menu-item", it.path.as_str(), it.label.as_str())), r.rect));
            if r.clicked() {
                ctx.post(&it.message, it.args.clone());
                ui.close();
            }
        }
    }
}

pub fn pretty_shortcut(s: &str) -> String {
    s.split('+')
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub fn menu_bar(ui: &mut Ui, ctx: &mut EditorContext, reg: &Registries) {
    let mut tops: BTreeMap<String, MenuTree> = BTreeMap::new();
    for m in &reg.menus {
        let parts: Vec<&str> = m.path.split('/').filter(|s| !s.is_empty()).collect();
        if let Some((head, rest)) = parts.split_first() {
            tops.entry((*head).to_owned()).or_default().insert(rest, m);
        }
    }
    let mut names: Vec<String> = tops.keys().cloned().collect();
    names.sort_by_key(|n| TOP_ORDER.iter().position(|t| t == n).unwrap_or(TOP_ORDER.len()));
    egui::MenuBar::new().ui(ui, |ui| {
        for n in names {
            let _response = ui.menu_button(&n, |ui| {
                ui.set_min_width(200.0);
                if n == "Node" {
                    ui.menu_button("Create", |ui| create_node_menu(ui, ctx));
                    ui.separator();
                }
                tops[&n].show(ui, ctx, reg);
            });
            #[cfg(test)]
            ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(("test-menu-top", n.as_str())), _response.response.rect));
        }
    });
}

/// "Create" menu from node templates, nested by their menu path.
pub fn create_node_menu(ui: &mut Ui, ctx: &mut EditorContext) {
    #[derive(Default)]
    struct T {
        items: Vec<(String, String)>,
        subs: BTreeMap<String, T>,
    }
    fn show(ui: &mut Ui, t: &T, out: &mut Option<String>) {
        for (name, sub) in &t.subs {
            ui.menu_button(name, |ui| show(ui, sub, out));
        }
        for (label, id) in &t.items {
            if ui.button(label).clicked() {
                *out = Some(id.clone());
                ui.close();
            }
        }
    }
    let mut root = T::default();
    for t in ctx.templates.iter() {
        let parts: Vec<&str> = t.menu.split('/').collect();
        let (label, dirs) = parts.split_last().expect("non-empty");
        let mut cur = &mut root;
        for d in dirs {
            cur = cur.subs.entry((*d).to_owned()).or_default();
        }
        cur.items.push(((*label).to_owned(), t.id.clone()));
    }
    let mut chosen = None;
    show(ui, &root, &mut chosen);
    if let Some(id) = chosen {
        ctx.post("create-node", serde_json::json!({ "template": id }));
    }
}

pub fn node_context_menu(ui: &mut Ui, ctx: &mut EditorContext, _reg: &Registries) {
    ui.menu_button("Create", |ui| create_node_menu(ui, ctx));
    if ui.button("Batch Edit…").clicked(){ctx.post("open-hierarchy-batch",serde_json::Value::Null);ui.close();}
    if ui.add_enabled(ctx.selected_roots().len()>=2,egui::Button::new("Group Selected")).clicked(){ctx.post("group-selected",serde_json::Value::Null);ui.close();}
    if ui.add_enabled(ctx.selected_roots().len()==1,egui::Button::new("Ungroup Selected")).clicked(){ctx.post("ungroup-selected",serde_json::Value::Null);ui.close();}
    ui.separator();
    for (label, msg) in [("Copy", "copy-node"), ("Cut", "cut-node"), ("Paste", "paste-node"), ("Paste As Child", "paste-as-child"), ("Duplicate", "duplicate-node"), ("Delete", "remove-node")] {
        let mut b = egui::Button::new(label);
        if let Some(s) = ctx.keymap.key_for(msg, &serde_json::Value::Null) {
            b = b.shortcut_text(pretty_shortcut(&s));
        }
        if ui.add(b).clicked() {
            ctx.post(msg, serde_json::Value::Null);
            ui.close();
        }
    }
    ui.separator();
    if ui.button("Frame in Scene").clicked() {
        ctx.post("align-view-with-node", serde_json::Value::Null);
        ui.close();
    }
}

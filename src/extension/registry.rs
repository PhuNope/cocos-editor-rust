//! Registries hold everything extensions contribute. `ExtensionHost` is the narrow interface
//! an extension gets while activating (it can only add, never reach into the shell).

use std::collections::BTreeMap;
use std::rc::Rc;

use egui::Ui;
use serde_json::Value as Json;

use super::api::{AssetInspector, ComponentEditor, DrawEnv, Panel, PropertyDrawer, SceneDrawer, SceneDrawer3d};
use super::model::{DockHint, MenuItem, ShortcutDecl};
use crate::application::keymap::KeyBinding;
use crate::application::settings::SettingsPage;
use crate::application::EditorContext;
use crate::application::messages::MessageRouter;
use crate::application::templates::NodeTemplate;
use crate::domain::{ComponentSchema, PropertySchema, Value, ValueKind};

pub type PanelFactory = Rc<dyn Fn() -> Box<dyn Panel>>;

#[derive(Clone)]
pub struct PanelEntry {
    pub id: String,
    pub title: String,
    pub dock: DockHint,
    pub owner: String,
    pub factory: PanelFactory,
}

#[derive(Clone, Debug, Default)]
pub struct ExtensionInfo {
    pub name: String,
    pub title: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub origin: String,
    pub builtin: bool,
    /// What it contributed, for the extension manager ("3 components, 2 menus"...).
    pub summary: Vec<String>,
    /// Every contribution as (kind, detail).
    pub items: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Registries {
    pub panels: Vec<PanelEntry>,
    pub drawers_by_ui: BTreeMap<String, Rc<dyn PropertyDrawer>>,
    pub drawers_by_kind: BTreeMap<&'static str, Rc<dyn PropertyDrawer>>,
    pub component_editors: BTreeMap<String, Vec<(String, Rc<dyn ComponentEditor>)>>,
    pub asset_inspectors: BTreeMap<String, Vec<(String, Rc<dyn AssetInspector>)>>,
    pub scene_drawers: BTreeMap<String, Vec<(String, Rc<dyn SceneDrawer>)>>,
    pub scene_drawers3d: BTreeMap<String, Vec<(String, Rc<dyn SceneDrawer3d>)>>,
    pub menus: Vec<MenuItem>,
    /// Settings windows (Preferences, Project Settings...) and their sections.
    pub settings_pages: Vec<SettingsPage>,
    pub extensions: Vec<ExtensionInfo>,
}

impl Registries {
    pub fn panel(&self, id: &str) -> Option<&PanelEntry> {
        self.panels.iter().find(|p| p.id == id)
    }

    /// Drawer resolution order: the property's `ui` id, `kind:asset_type`, then the kind.
    pub fn drawer_for(&self, prop: &PropertySchema) -> Option<&Rc<dyn PropertyDrawer>> {
        if let Some(ui) = &prop.ui
            && let Some(d) = self.drawers_by_ui.get(ui)
        {
            return Some(d);
        }
        if let Some(t) = &prop.asset_type
            && let Some(d) = self.drawers_by_ui.get(&format!("asset:{t}"))
        {
            return Some(d);
        }
        // A custom drawer for a nested serializable type (`@customPropertyDrawer(Stats)`).
        if prop.kind == ValueKind::Object
            && let Some(t) = &prop.object_type
            && let Some(d) = self.drawers_by_ui.get(&format!("scripts:object:{t}"))
        {
            return Some(d);
        }
        if prop.kind == ValueKind::Float && prop.slide {
            if let Some(d) = self.drawers_by_ui.get("slider") {
                return Some(d);
            }
        }
        self.drawers_by_kind.get(prop.kind.as_str())
    }

    pub fn draw_property(&self, ui: &mut Ui, prop: &PropertySchema, value: &mut Value, env: &DrawEnv) -> bool {
        match self.drawer_for(prop) {
            Some(d) => d.ui(ui, prop, value, env),
            None => {
                ui.label(format!("{}: no drawer for {}", prop.label(), prop.kind.as_str()));
                false
            }
        }
    }

    pub fn editors_for(&self, type_id: &str) -> &[(String, Rc<dyn ComponentEditor>)] {
        self.component_editors.get(type_id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Drop every contribution of one owner (re-registering script-defined editors).
    pub fn remove_owner(&mut self, owner: &str) {
        self.panels.retain(|p| p.owner != owner);
        for v in self.component_editors.values_mut() {
            v.retain(|(o, _)| o != owner);
        }
        for v in self.asset_inspectors.values_mut() {
            v.retain(|(o, _)| o != owner);
        }
        for v in self.scene_drawers.values_mut() {
            v.retain(|(o, _)| o != owner);
        }
        for v in self.scene_drawers3d.values_mut(){v.retain(|(o,_)|o!=owner);}
        self.menus.retain(|m| m.owner != owner);
        self.extensions.retain(|e| e.name != owner);
        self.drawers_by_ui.retain(|k, _| !k.starts_with(&format!("{owner}:"))&&!(owner.starts_with("sdk.")&&k.starts_with(&format!("{owner}."))));
    }

    pub fn settings_page(&self, id: &str) -> Option<&SettingsPage> {
        self.settings_pages.iter().find(|p| p.id == id)
    }
}

/// What an extension receives while activating.
pub struct ExtensionHost<'a> {
    pub owner: String,
    pub reg: &'a mut Registries,
    pub router: &'a mut MessageRouter,
    pub ctx: &'a mut EditorContext,
    pub contributed: Vec<(String, String)>,
}

impl ExtensionHost<'_> {
    fn note(&mut self, kind: &str, detail: String) {
        self.contributed.push((kind.to_owned(), detail));
    }

    pub fn register_component(&mut self, mut schema: ComponentSchema) {
        schema.source = self.owner.clone();
        let id = schema.id.clone();
        if let Some(old) = self.ctx.schemas.register(schema) {
            self.ctx.console.info(format!("{}: component {id} replaces the one from {}", self.owner, old.source));
        }
        self.note("component", id);
    }

    pub fn register_template(&mut self, mut t: NodeTemplate) {
        t.source = self.owner.clone();
        self.note("node template", t.menu.clone());
        self.ctx.templates.register(t);
    }

    pub fn register_panel(&mut self, id: &str, title: &str, dock: DockHint, factory: PanelFactory) {
        if self.reg.panel(id).is_some() {
            self.ctx.console.warn(format!("{}: panel '{id}' overrides an existing panel", self.owner));
            self.reg.panels.retain(|p| p.id != id);
        }
        self.reg.panels.push(PanelEntry { id: id.into(), title: title.into(), dock, owner: self.owner.clone(), factory });
        self.note("panel", id.to_owned());
    }

    /// Register a drawer under a `ui` id (referenced by a schema's `ui` field).
    pub fn register_drawer(&mut self, ui_id: &str, d: Rc<dyn PropertyDrawer>) {
        self.reg.drawers_by_ui.insert(ui_id.into(), d);
        self.note("property drawer", ui_id.to_owned());
    }

    /// Replace the default drawer for a value kind (e.g. a custom colour picker everywhere).
    pub fn register_kind_drawer(&mut self, kind: ValueKind, d: Rc<dyn PropertyDrawer>) {
        self.reg.drawers_by_kind.insert(kind.as_str(), d);
        self.note("kind drawer", kind.as_str().to_owned());
    }

    pub fn register_component_editor(&mut self, type_id: &str, e: Rc<dyn ComponentEditor>) {
        self.reg.component_editors.entry(type_id.into()).or_default().push((self.owner.clone(), e));
        self.note("component inspector", type_id.to_owned());
    }

    pub fn register_asset_inspector(&mut self, asset_type: &str, e: Rc<dyn AssetInspector>) {
        self.reg.asset_inspectors.entry(asset_type.into()).or_default().push((self.owner.clone(), e));
        self.note("asset inspector", asset_type.to_owned());
    }

    pub fn register_scene_drawer(&mut self, type_id: &str, d: Rc<dyn SceneDrawer>) {
        self.reg.scene_drawers.entry(type_id.into()).or_default().push((self.owner.clone(), d));
        self.note("scene drawer", type_id.to_owned());
    }

    pub fn register_scene_drawer3d(&mut self,type_id:&str,d:Rc<dyn SceneDrawer3d>){
        self.reg.scene_drawers3d.entry(type_id.into()).or_default().push((self.owner.clone(),d));
        self.note("Scene 3D drawer",type_id.to_owned());
    }
    pub fn add_menu(&mut self, mut item: MenuItem) {
        item.owner = self.owner.clone();
        self.note("menu", format!("{}/{}", item.path, item.label));
        self.reg.menus.push(item);
    }

    pub fn add_shortcut(&mut self, s: ShortcutDecl) {
        self.note("shortcut", format!("{} -> {}", s.win, s.message));
        self.ctx.keymap.add_default(KeyBinding { message: s.message, args: s.args, key: s.win, when: s.when, owner: self.owner.clone() });
    }

    /// Add a settings page, or append its sections to the page with the same id.
    pub fn add_settings(&mut self, page: SettingsPage) {
        self.note("settings", page.id.clone());
        match self.reg.settings_pages.iter_mut().find(|p| p.id == page.id) {
            Some(existing) => existing.sections.extend(page.sections),
            None => self.reg.settings_pages.push(page),
        }
    }

    pub fn on_message(&mut self, name: &str, f: impl Fn(&mut EditorContext, &Json) + 'static) {
        self.router.on(name, &self.owner.clone(), f);
        self.note("message", name.to_owned());
    }
}

/// A compiled-in extension. Data-only extensions are wrapped by `DataExtension`.
pub trait EditorExtension {
    fn info(&self) -> ExtensionInfo;
    fn activate(&self, host: &mut ExtensionHost);
}

/// Activate extensions in order, recording what each contributed.
pub fn activate_all(exts: &[Box<dyn EditorExtension>], reg: &mut Registries, router: &mut MessageRouter, ctx: &mut EditorContext) {
    for e in exts {
        let mut info = e.info();
        let mut host = ExtensionHost { owner: info.name.clone(), reg, router, ctx, contributed: Vec::new() };
        e.activate(&mut host);
        info.summary = summarize(&host.contributed);
        info.items = host.contributed.clone();
        let n = host.contributed.len();
        ctx.console.log(format!("Extension '{}' loaded ({n} contributions)", info.name));
        reg.extensions.push(info);
    }
}

pub(crate) fn summarize(items: &[(String, String)]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (k, _) in items {
        *counts.entry(k.as_str()).or_default() += 1;
    }
    counts.into_iter().map(|(k, v)| format!("{v} × {k}")).collect()
}

//! Turns a JSON manifest into contributions, so an extension can be written without code:
//! components, node templates, asset types, menus, shortcuts, message actions, simple-json
//! panels and simple-json inspectors.

use std::rc::Rc;

use egui::Ui;
use serde_json::Value as Json;

use super::api::{AssetInspector, ComponentEditor, ComponentView, Panel, PanelEnv};
use super::model::{InspectorLayout, Widget};
use super::registry::{EditorExtension, ExtensionHost, ExtensionInfo};
use super::widgets::{self, WidgetHost, resolve_common};
use crate::application::EditorContext;
use crate::application::actions;
use crate::domain::asset::AssetInfo;
use crate::infrastructure::manifest::LoadedManifest;

pub struct DataExtension {
    pub loaded: LoadedManifest,
}

impl EditorExtension for DataExtension {
    fn info(&self) -> ExtensionInfo {
        let m = &self.loaded.manifest;
        ExtensionInfo {
            name: m.name.clone(),
            title: m.title.clone().unwrap_or_else(|| m.name.clone()),
            version: m.version.clone(),
            author: m.author.clone(),
            description: m.description.clone(),
            origin: self.loaded.origin.clone(),
            builtin: self.loaded.builtin,
            ..Default::default()
        }
    }

    fn activate(&self, host: &mut ExtensionHost) {
        let m = self.loaded.manifest.clone();
        let c = m.contributions;
        for t in c.asset_types {
            host.ctx.asset_types.types.retain(|x| x.id != t.id);
            host.ctx.asset_types.types.push(t);
        }
        for s in c.components {
            host.register_component(s);
        }
        for mut s in c.scriptable_objects {
            s.scriptable = true;
            if s.category.is_empty() {
                s.category = "ScriptableObject".into();
            }
            host.register_component(s);
        }
        for t in c.node_templates {
            host.register_template(t);
        }
        for (k, v) in c.store {
            host.ctx.store.entry(k).or_insert(v);
        }
        for item in c.menu {
            host.add_menu(item);
        }
        for s in c.shortcuts {
            host.add_shortcut(s);
        }
        for p in c.settings {
            host.add_settings(p);
        }
        for (name, list) in c.messages {
            let label = format!("{}:{name}", m.name);
            host.on_message(&name, move |ctx, _args| actions::run(ctx, &label, &list));
        }
        for (type_id, layout) in c.inspector.component {
            host.register_component_editor(&type_id, Rc::new(DataComponentEditor { layout }));
        }
        for (asset_type, layout) in c.inspector.asset {
            host.register_asset_inspector(&asset_type, Rc::new(DataAssetInspector { layout }));
        }
        for (id, decl) in m.panels {
            if decl.kind.as_deref().unwrap_or("simple-json") == "simple-json" {
                let widgets = Rc::new(decl.layout.clone());
                let full_id = if id == "default" { m.name.clone() } else { format!("{}.{id}", m.name) };
                host.register_panel(&full_id, &decl.title, decl.dock, Rc::new(move || Box::new(SimplePanel { widgets: widgets.clone() })));
                host.add_menu(super::model::MenuItem {
                    path: "Panel".into(),
                    label: decl.title.clone(),
                    message: "open-panel".into(),
                    args: serde_json::json!({ "panel": full_id }),
                    order: 100,
                    separator: false,
                    owner: String::new(),
                });
            }
        }
    }
}

// ---- simple-json panel ----------------------------------------------------------------------

pub struct SimplePanel {
    widgets: Rc<Vec<Widget>>,
}
impl SimplePanel{pub(crate) fn new(widgets:Rc<Vec<Widget>>)->Self{Self{widgets}}}

struct PanelHost<'a> {
    ctx: &'a mut EditorContext,
}

impl WidgetHost for PanelHost<'_> {
    fn text(&self, s: &str) -> String {
        self.ctx.interpolate(s)
    }
    fn resolve(&self, r: &str) -> Json {
        let ctx = &*self.ctx;
        resolve_common(r, &ctx.store, |_| None)
    }
    fn set_store(&mut self, key: &str, v: Json) {
        self.ctx.store_set(key, v);
    }
    fn post(&mut self, message: &str, args: Json) {
        self.ctx.post(message, args);
    }
    fn property(&mut self, ui: &mut Ui, name: &str) {
        ui.label(format!("(property '{name}' only works inside an inspector)"));
    }
}

impl Panel for SimplePanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            let mut host = PanelHost { ctx: env.ctx };
            widgets::show(ui, &self.widgets, &mut host);
        });
    }
}

// ---- simple-json component inspector ------------------------------------------------------

pub struct DataComponentEditor {
    pub layout: InspectorLayout,
}

impl WidgetHost for ComponentView<'_> {
    fn text(&self, s: &str) -> String {
        // `{prop.x}` first, then the editor's own placeholders.
        let mut t = s.to_owned();
        if let Some(schema) = self.schema {
            for p in &schema.properties {
                let key = format!("{{prop.{}}}", p.name);
                if t.contains(&key) {
                    let v = self.value(&p.name).map(|v| match v.to_json() {
                        Json::String(s) => s,
                        Json::Number(n) => {
                            let f = n.as_f64().unwrap_or(0.0);
                            if f.fract() == 0.0 { format!("{f:.0}") } else { format!("{f:.2}") }
                        }
                        j => j.to_string(),
                    });
                    t = t.replace(&key, &v.unwrap_or_default());
                }
            }
        }
        (self.interpolate)(&t)
    }
    fn resolve(&self, r: &str) -> Json {
        resolve_common(r, self.store, |p| self.value(p))
    }
    fn set_store(&mut self, key: &str, v: Json) {
        self.store_writes.push((key.to_owned(), v));
    }
    fn post(&mut self, message: &str, args: Json) {
        ComponentView::post(self, message, args);
    }
    fn property(&mut self, ui: &mut Ui, name: &str) {
        ComponentView::property(self, ui, name);
    }
}

impl ComponentEditor for DataComponentEditor {
    fn header(&self, ui: &mut Ui, view: &mut ComponentView) {
        widgets::show(ui, &self.layout.header, view);
    }

    fn body(&self, ui: &mut Ui, view: &mut ComponentView) -> bool {
        if self.layout.sections.is_empty() && self.layout.hide.is_empty() {
            return false;
        }
        let Some(schema) = view.schema else { return false };
        let mut listed: Vec<String> = self.layout.hide.clone();
        for (i, s) in self.layout.sections.iter().enumerate() {
            egui::CollapsingHeader::new(&s.title)
                .id_salt(("section", i))
                .default_open(!s.collapsed)
                .show(ui, |ui| {
                    for p in &s.properties {
                        view.property(ui, p);
                    }
                    widgets::show(ui, &s.widgets, view);
                });
            listed.extend(s.properties.iter().cloned());
        }
        // Properties no section mentions still show, so nothing becomes uneditable by accident.
        let rest: Vec<String> =
            schema.ordered_properties().iter().map(|p| p.name.clone()).filter(|n| !listed.contains(n)).collect();
        for p in rest {
            view.property(ui, &p);
        }
        true
    }

    fn footer(&self, ui: &mut Ui, view: &mut ComponentView) {
        widgets::show(ui, &self.layout.footer, view);
    }
}

// ---- simple-json asset inspector ----------------------------------------------------------

pub struct DataAssetInspector {
    pub layout: InspectorLayout,
}

struct AssetHost<'a> {
    ctx: &'a mut EditorContext,
    asset: &'a AssetInfo,
}

impl WidgetHost for AssetHost<'_> {
    fn text(&self, s: &str) -> String {
        let s = s.replace("{asset.name}", &self.asset.name).replace("{asset.url}", &self.asset.url).replace("{asset.size}", &self.asset.size.to_string());
        self.ctx.interpolate(&s)
    }
    fn resolve(&self, r: &str) -> Json {
        resolve_common(r, &self.ctx.store, |_| None)
    }
    fn set_store(&mut self, key: &str, v: Json) {
        self.ctx.store_set(key, v);
    }
    fn post(&mut self, message: &str, args: Json) {
        let mut a = args;
        if a.is_null() {
            a = serde_json::json!({ "url": self.asset.url });
        }
        self.ctx.post(message, a);
    }
    fn property(&mut self, _ui: &mut Ui, _name: &str) {}
}

impl AssetInspector for DataAssetInspector {
    fn ui(&self, ui: &mut Ui, asset: &AssetInfo, ctx: &mut EditorContext) {
        let mut host = AssetHost { ctx, asset };
        widgets::show(ui, &self.layout.header, &mut host);
        widgets::show(ui, &self.layout.footer, &mut host);
    }
}

// ---- editor scripts (TypeScript) ----------------------------------------------------------------

/// Owner name of everything registered from the project's editor scripts.
pub const SCRIPTS_OWNER: &str = "scripts";

/// (Re)register the editor customisations declared by editor scripts: custom inspectors,
/// nested-type drawers, windows and menu items. Called whenever scripts change.
pub fn apply_script_editors(reg: &mut super::registry::Registries, router: &mut crate::application::messages::MessageRouter, ctx: &mut EditorContext) {
    use crate::application::ports::ScriptEditorKind;
    reg.remove_owner(SCRIPTS_OWNER);
    router.remove_owner(SCRIPTS_OWNER);
    let decls = ctx.script_editors.clone();
    let mut host = ExtensionHost { owner: SCRIPTS_OWNER.into(), reg, router, ctx, contributed: Vec::new() };
    for d in decls {
        match d.kind {
            ScriptEditorKind::ComponentEditor => match serde_json::from_value::<InspectorLayout>(d.data.clone()) {
                Ok(layout) => host.register_component_editor(&d.target, Rc::new(DataComponentEditor { layout })),
                Err(e) => host.ctx.console.warn(format!("{}: {} layout: {e}", d.source, d.class_name)),
            },
            ScriptEditorKind::PropertyDrawer => match serde_json::from_value::<InspectorLayout>(d.data.clone()) {
                Ok(layout) => host.register_drawer(&format!("{SCRIPTS_OWNER}:object:{}", d.target), Rc::new(DataObjectDrawer { layout })),
                Err(e) => host.ctx.console.warn(format!("{}: {} layout: {e}", d.source, d.class_name)),
            },
            ScriptEditorKind::Window => {
                let widgets: Vec<Widget> = match serde_json::from_value(d.data.clone()) {
                    Ok(w) => w,
                    Err(e) => {
                        host.ctx.console.warn(format!("{}: {} layout: {e}", d.source, d.class_name));
                        continue;
                    }
                };
                let id = format!("script:{}", d.class_name);
                let widgets = Rc::new(widgets);
                host.register_panel(&id, &d.target, super::model::DockHint::Float, Rc::new(move || Box::new(SimplePanel { widgets: widgets.clone() })));
                host.add_menu(super::model::MenuItem {
                    path: "Panel".into(),
                    label: d.target.clone(),
                    message: "open-panel".into(),
                    args: serde_json::json!({ "panel": id }),
                    order: 200,
                    separator: false,
                    owner: String::new(),
                });
            }
            ScriptEditorKind::Menu => {
                let acts: Vec<actions::Action> = match serde_json::from_value(d.data.clone()) {
                    Ok(a) => a,
                    Err(e) => {
                        host.ctx.console.warn(format!("{}: menu {}: {e}", d.source, d.target));
                        continue;
                    }
                };
                let (path, label) = d.target.rsplit_once('/').map(|(p, l)| (p.to_owned(), l.to_owned())).unwrap_or_else(|| ("Tools".into(), d.target.clone()));
                let message = format!("script-menu:{}", d.target);
                host.add_menu(super::model::MenuItem { path, label: label.clone(), message: message.clone(), args: Json::Null, order: 0, separator: false, owner: String::new() });
                host.on_message(&message, move |ctx, _| actions::run(ctx, &label, &acts));
            }
        }
    }
    let items = host.contributed.clone();
    if !items.is_empty() {
        reg.extensions.push(ExtensionInfo {
            name: SCRIPTS_OWNER.into(),
            title: "Editor scripts (TypeScript)".into(),
            description: "Custom inspectors, drawers, windows and menus declared by the project's editor scripts.".into(),
            origin: "assets/**/editor".into(),
            summary: vec![format!("{} contribution(s)", items.len())],
            items,
            ..Default::default()
        });
    }
}

/// A nested serializable type drawn with a script's layout (`@customPropertyDrawer`).
pub struct DataObjectDrawer {
    pub layout: InspectorLayout,
}

impl super::api::PropertyDrawer for DataObjectDrawer {
    fn ui(&self, ui: &mut Ui, p: &crate::domain::PropertySchema, v: &mut crate::domain::Value, env: &super::api::DrawEnv) -> bool {
        use crate::domain::Value;
        let type_id = p.object_type.clone().unwrap_or_default();
        let Some(schema) = env.schemas.get(&type_id).cloned() else { return false };
        let mut fields = match v {
            Value::Object { fields, .. } => fields.clone(),
            _ => Default::default(),
        };
        let mut changed = false;
        egui::CollapsingHeader::new(format!("{}  ({})", p.label(), schema.label())).id_salt(("sobj", &p.name)).default_open(true).show(ui, |ui| {
            let mut listed: Vec<String> = self.layout.hide.clone();
            let mut draw = |ui: &mut Ui, name: &str, changed: &mut bool| {
                let Some(fp) = schema.property(name) else { return };
                if fp.hidden {
                    return;
                }
                let mut fv = fields.get(name).cloned().unwrap_or_else(|| fp.default_value());
                ui.push_id(name, |ui| {
                    if env.reg.draw_property(ui, fp, &mut fv, env) {
                        fields.insert(name.to_owned(), fv);
                        *changed = true;
                    }
                });
            };
            for s in &self.layout.sections {
                ui.label(egui::RichText::new(&s.title).strong());
                for name in &s.properties {
                    draw(ui, name, &mut changed);
                }
                listed.extend(s.properties.iter().cloned());
            }
            for fp in schema.ordered_properties() {
                if !listed.contains(&fp.name) {
                    draw(ui, &fp.name, &mut changed);
                }
            }
        });
        if changed {
            *v = Value::Object { type_id, fields };
        }
        changed
    }
}

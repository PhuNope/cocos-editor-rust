//! The custom-editor API. Everything the editor shows is pluggable through these traits:
//! panels, property drawers, component inspectors (header / body / footer slots), asset
//! inspectors and scene-view drawers. Built-in features use the same API as extensions.

use egui::{Painter, Pos2, Ui};
use serde_json::Value as Json;

use crate::application::EditorContext;
use crate::domain::asset::AssetInfo;
use crate::domain::{
    Affine2, Component, ComponentSchema, Node, PropertySchema, Scene, Value, Vec2,
};

use super::registry::Registries;

// ---- panels ---------------------------------------------------------------------------------

/// What a panel gets each frame.
pub struct PanelEnv<'a> {
    pub ctx: &'a mut EditorContext,
    pub reg: &'a Registries,
    /// Whether this panel has keyboard focus (shortcuts scoped with `when`).
    pub focused: bool,
}

pub trait Panel {
    fn on_hidden(&mut self) {}
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv);
}

// ---- property drawers --------------------------------------------------------------------

/// Read-only facts a drawer may need (asset lists for pickers, the scene for node refs).
pub struct DrawEnv<'a> {
    pub assets: &'a [AssetInfo],
    /// Asset type labels and icons (object fields show them).
    pub asset_types: &'a crate::domain::asset::AssetTypeTable,
    pub scene: &'a Scene,
    pub label_width: f32,
    /// Every known type (nested serializable objects look up their fields here).
    pub schemas: &'a crate::domain::SchemaRegistry,
    /// Drawers, for drawing nested fields.
    pub reg: &'a Registries,
    /// Overridden prefab fields draw their label heavier.
    pub emphasis: bool,
}

/// Draws and edits one property value. Return true when the value changed.
/// Registered by `ui` id (the schema's `ui` field) or as the default for a value kind.
pub trait PropertyDrawer {
    fn ui(&self, ui: &mut Ui, prop: &PropertySchema, value: &mut Value, env: &DrawEnv) -> bool;
}

// ---- component inspectors ---------------------------------------------------------------

/// A component as an inspector sees it. Edits and messages are collected and applied by
/// the inspector afterwards, as one undoable step per property.
pub struct ComponentView<'a> {
    pub node: &'a Node,
    pub component: &'a Component,
    pub schema: Option<&'a ComponentSchema>,
    pub env: DrawEnv<'a>,
    pub reg: &'a Registries,
    pub edits: Vec<(String, Value)>,
    pub posts: Vec<(String, Json)>,
    pub store_writes: Vec<(String, Json)>,
    pub store: &'a std::collections::BTreeMap<String, Json>,
    /// Text interpolation from the editor (`{scene.nodes}`...).
    pub interpolate: &'a dyn Fn(&str) -> String,
    /// Property names that differ from the prefab (empty when this node is not an instance).
    pub overridden: &'a std::collections::BTreeSet<String>,
    /// Which component of `type_id` this is (0 = first). Used by per-property Apply.
    pub component_nth: usize,
}

impl ComponentView<'_> {
    /// Current value of a property (including edits made earlier this frame).
    pub fn value(&self, name: &str) -> Option<Value> {
        self.edits
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .or_else(|| self.component.get(name).cloned())
            .or_else(|| {
                self.schema
                    .and_then(|s| s.property(name))
                    .map(|p| p.default_value())
            })
    }

    pub fn set(&mut self, name: &str, v: Value) {
        self.edits.push((name.to_owned(), v));
    }

    pub fn post(&mut self, message: &str, args: Json) {
        self.posts.push((message.to_owned(), args));
    }

    /// Draw one property with whatever drawer is registered for it. Returns true if it changed.
    pub fn property(&mut self, ui: &mut Ui, name: &str) -> bool {
        let Some(prop) = self.schema.and_then(|s| s.property(name)).cloned() else {
            ui.label(format!("(unknown property '{name}')"));
            return false;
        };
        if prop.hidden {
            return false;
        }
        if let Some(cond) = &prop.visible_if
            && !cond.holds(self.value(&cond.property).as_ref())
        {
            return false;
        }
        draw_attributes(ui, &prop);
        let mut v = self.value(name).unwrap_or_else(|| prop.default_value());
        let overridden = self.overridden.contains(&prop.name);
        self.env.emphasis = overridden;
        let response = ui.scope(|ui| {
            ui.add_enabled_ui(!prop.readonly, |ui| {
                self.reg.draw_property(ui, &prop, &mut v, &self.env)
            })
            .inner
        });
        if overridden {
            let node = self.node.id.0;
            let type_id = self.component.type_id.clone();
            let nth = self.component_nth;
            let prop_name = prop.name.clone();
            let mut apply = None;
            response.response.context_menu(|ui| {
                if ui.button("Apply property").clicked() {
                    apply = Some(true);
                    ui.close();
                }
                if ui.button("Revert property").clicked() {
                    apply = Some(false);
                    ui.close();
                }
            });
            if let Some(apply) = apply {
                let args = serde_json::json!({
                    "node": node,
                    "field": "prop",
                    "type": type_id,
                    "nth": nth,
                    "name": prop_name,
                });
                self.post(
                    if apply {
                        "apply-prefab-field"
                    } else {
                        "revert-prefab-field"
                    },
                    args,
                );
            }
        }
        if matches!(prop.kind,crate::domain::ValueKind::Array|crate::domain::ValueKind::Object)&&!prop.readonly&&ui.small_button("Edit Draft…").clicked(){
            crate::presentation::panels::inspector::complex_dialog::request(ui,
                crate::application::complex_properties::ComplexRequest::Component{nodes:vec![self.node.id],type_id:self.component.type_id.clone(),nth:self.component_nth,property:prop.name.clone()});
        }
        if prop.kind==crate::domain::ValueKind::Asset&&!prop.readonly&&ui.small_button("Resource…").clicked(){
            crate::presentation::panels::inspector::resource_dialog::request(ui,
                crate::application::resource_picker::ResourceRequest::Component{nodes:vec![self.node.id],type_id:self.component.type_id.clone(),nth:self.component_nth,property:prop.name.clone()});
        }
        if response.inner {
            self.set(name, v);
        }
        response.inner
    }
}

/// `@space` and `@header` above a field (Unity [Space] / [Header]).
pub fn draw_attributes(ui: &mut Ui, prop: &PropertySchema) {
    if let Some(s) = prop.space {
        ui.add_space(s);
    }
    if let Some(h) = &prop.header {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(h).strong());
    }
}

/// A custom inspector for a component type. Several editors can stack on one type: every
/// header and footer is drawn; the most recently registered editor that draws the body wins.
pub trait ComponentEditor {
    fn header(&self, _ui: &mut Ui, _view: &mut ComponentView) {}
    /// Draw the property area. Return false to fall back to the default property list.
    fn body(&self, _ui: &mut Ui, _view: &mut ComponentView) -> bool {
        false
    }
    fn footer(&self, _ui: &mut Ui, _view: &mut ComponentView) {}
}

// ---- asset inspectors -------------------------------------------------------------------

pub trait AssetInspector {
    fn ui(&self, ui: &mut Ui, asset: &AssetInfo, ctx: &mut EditorContext);
}

// ---- scene view drawers -----------------------------------------------------------------

/// Everything a scene drawer needs to paint one component of one node.
pub struct SceneDraw<'a> {
    pub node: &'a Node,
    pub component: &'a Component,
    pub schema: Option<&'a ComponentSchema>,
    /// Node's world transform (scene units, y up).
    pub world: Affine2,
    /// Scene units -> screen points.
    pub to_screen: &'a dyn Fn(Vec2) -> Pos2,
    pub zoom: f32,
    pub selected: bool,
    pub active: bool,
    /// Asset uuid -> file on disk (for drawing images).
    pub asset_path: &'a dyn Fn(&str) -> Option<std::path::PathBuf>,
}

impl SceneDraw<'_> {
    /// Size and anchor from the node's UITransform (or a default box).
    pub fn rect_corners(&self, default: (f64, f64)) -> [Pos2; 4] {
        let ut = self.node.component("cc.UITransform");
        let size = ut
            .and_then(|c| c.get("contentSize"))
            .and_then(Value::as_vec2)
            .unwrap_or(Vec2::new(default.0, default.1));
        let anchor = ut
            .and_then(|c| c.get("anchorPoint"))
            .and_then(Value::as_vec2)
            .unwrap_or(Vec2::new(0.5, 0.5));
        let x0 = -anchor.x * size.x;
        let y0 = -anchor.y * size.y;
        let pts = [
            Vec2::new(x0, y0),
            Vec2::new(x0 + size.x, y0),
            Vec2::new(x0 + size.x, y0 + size.y),
            Vec2::new(x0, y0 + size.y),
        ];
        pts.map(|p| (self.to_screen)(self.world.apply(p)))
    }
}

/// Paints a component in the scene view: content (sprites, labels) or a gizmo shown when
/// the node is selected (camera frustum, light icon...).
pub trait SceneDrawer {
    fn draw(&self, painter: &Painter, d: &SceneDraw);
    fn only_when_selected(&self) -> bool {
        false
    }
    /// Editor-only drawing (icons, frames): hidden in the Game panel and builds.
    fn editor_only(&self) -> bool {
        false
    }
}

/// Editor-only 3D gizmo data. Drawers return bounded world-space lines;
/// Scene 3D owns projection, clipping, visibility and frame admission.
/// They cannot write the scene or access a runtime handle.
pub struct SceneGizmo3d<'a>{
    pub node:&'a Node,
    pub component:&'a Component,
    pub schema:Option<&'a ComponentSchema>,
    pub world:&'a dyn Fn(crate::domain::Vec3)->crate::domain::Vec3,
    pub rigid:&'a dyn Fn(crate::domain::Vec3)->crate::domain::Vec3,
    pub aspect:f64,
    pub icon_scale:f64,
    pub selected:bool,
}
impl SceneGizmo3d<'_>{
    pub fn value(&self,name:&str)->Option<Value>{
        self.component.get(name).cloned().or_else(||self.schema?.property(name).map(|p|p.default_value()))
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct GizmoLine3d{pub a:crate::domain::Vec3,pub b:crate::domain::Vec3,pub color:egui::Color32}
pub trait SceneDrawer3d{
    fn lines(&self,draw:&SceneGizmo3d<'_>)->Vec<GizmoLine3d>;
}

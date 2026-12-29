//! Built-in property drawers, one per value kind, plus a few named ones (`slider`, `angle`,
//! `layer-mask`...). Registered through the same API extensions use, so any of them can be
//! replaced.

use egui::{Color32, DragValue, Ui};

use crate::domain::{Color, NodeId, PropertySchema, Value, ValueKind, Vec2, Vec3};
use crate::extension::api::{DrawEnv, PropertyDrawer};
use crate::presentation::object_field::{ObjectField, PickItem};
use crate::presentation::panels::assets::AssetDrag;
use crate::presentation::panels::hierarchy::NodeDrag;
use crate::presentation::ping;

/// Label column + editor column, the inspector's two-column row.
pub fn prop_row<R>(
    ui: &mut Ui,
    prop: &PropertySchema,
    env: &DrawEnv,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        let w = (ui.available_width() * env.label_width).clamp(60.0, 220.0);
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(w, ui.spacing().interact_size.y),
            egui::Sense::hover(),
        );
        let mut label = prop.label();
        if let Some(u) = &prop.unit {
            label = format!("{label} ({u})");
        }
        let color = if env.emphasis {
            egui::Color32::from_rgb(236, 242, 255)
        } else {
            ui.visuals().text_color()
        };
        let galley = ui
            .painter()
            .layout(label, egui::FontId::proportional(12.0), color, w - 4.0);
        let galley_h = galley.size().y;
        let pos = egui::pos2(rect.left(), rect.center().y - galley_h / 2.0);
        ui.painter().galley(pos, galley.clone(), color);
        if env.emphasis {
            ui.painter()
                .galley(pos + egui::vec2(0.65, 0.0), galley, color);
        }
        if let Some(t) = &prop.tooltip {
            resp.on_hover_text(t);
        }
        add(ui)
    })
    .inner
}

fn drag(ui: &mut Ui, v: &mut f64, prop: &PropertySchema, speed: f64) -> bool {
    let mut d = DragValue::new(v).speed(prop.step.unwrap_or(speed));
    if prop.min.is_some() || prop.max.is_some() {
        d = d.range(prop.min.unwrap_or(f64::MIN)..=prop.max.unwrap_or(f64::MAX));
    }
    ui.add(d).changed()
}

fn axis(
    ui: &mut Ui,
    name: &str,
    color: Color32,
    v: &mut f64,
    prop: &PropertySchema,
    width: f32,
) -> bool {
    ui.label(egui::RichText::new(name).color(color).small());
    let mut d = DragValue::new(v)
        .speed(prop.step.unwrap_or(0.1))
        .max_decimals(3);
    if prop.min.is_some() || prop.max.is_some() {
        d = d.range(prop.min.unwrap_or(f64::MIN)..=prop.max.unwrap_or(f64::MAX));
    }
    ui.add_sized([width, ui.spacing().interact_size.y], d)
        .changed()
}

const X: Color32 = Color32::from_rgb(230, 90, 90);
const Y: Color32 = Color32::from_rgb(110, 200, 90);
const Z: Color32 = Color32::from_rgb(90, 150, 240);

pub struct BoolDrawer;
impl PropertyDrawer for BoolDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut b = v.as_bool().unwrap_or(false);
        let c = prop_row(ui, p, env, |ui| ui.checkbox(&mut b, "").changed());
        if c {
            *v = Value::Bool(b);
        }
        c
    }
}

pub struct NumberDrawer;
impl PropertyDrawer for NumberDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut f = v.as_f64().unwrap_or(0.0);
        let int = p.kind == ValueKind::Int;
        let c = prop_row(ui, p, env, |ui| {
            drag(ui, &mut f, p, if int { 1.0 } else { 0.1 })
        });
        if c {
            *v = if int {
                Value::Int(f.round() as i64)
            } else {
                Value::Float(f)
            };
        }
        c
    }
}

/// `slide: true` or `ui: "slider"` — needs min and max.
pub struct SliderDrawer;
impl PropertyDrawer for SliderDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut f = v.as_f64().unwrap_or(0.0);
        let range = p.min.unwrap_or(0.0)..=p.max.unwrap_or(1.0);
        let c = prop_row(ui, p, env, |ui| {
            let mut s = egui::Slider::new(&mut f, range);
            if let Some(st) = p.step {
                s = s.step_by(st);
            }
            ui.add(s).changed()
        });
        if c {
            *v = if p.kind == ValueKind::Int {
                Value::Int(f.round() as i64)
            } else {
                Value::Float(f)
            };
        }
        c
    }
}

/// `ui: "angle"` — a number with a small dial.
pub struct AngleDrawer;
impl PropertyDrawer for AngleDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut f = v.as_f64().unwrap_or(0.0);
        let c = prop_row(ui, p, env, |ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::drag());
            let painter = ui.painter();
            painter.circle_stroke(rect.center(), 8.0, (1.0, ui.visuals().text_color()));
            let a = (f as f32).to_radians();
            painter.line_segment(
                [
                    rect.center(),
                    rect.center() + egui::vec2(a.cos(), -a.sin()) * 8.0,
                ],
                (1.5, Z),
            );
            let mut changed = false;
            if resp.dragged()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                let d = pos - rect.center();
                f = (-d.y).atan2(d.x).to_degrees().round() as f64;
                changed = true;
            }
            changed
                | ui.add(DragValue::new(&mut f).speed(1.0).suffix("°"))
                    .changed()
        });
        if c {
            *v = Value::Float(f);
        }
        c
    }
}

pub struct StringDrawer;
impl PropertyDrawer for StringDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut s = v.as_str().unwrap_or_default().to_owned();
        let c = prop_row(ui, p, env, |ui| {
            if p.multiline {
                ui.add(
                    egui::TextEdit::multiline(&mut s)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            } else {
                ui.add(egui::TextEdit::singleline(&mut s).desired_width(f32::INFINITY))
                    .changed()
            }
        });
        if c {
            *v = Value::String(s);
        }
        c
    }
}

pub struct Vec2Drawer;
impl PropertyDrawer for Vec2Drawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut a = v.as_vec2().unwrap_or_default();
        let c = prop_row(ui, p, env, |ui| {
            let w = ((ui.available_width() - 30.0) / 2.0).max(40.0);
            axis(ui, "X", X, &mut a.x, p, w) | axis(ui, "Y", Y, &mut a.y, p, w)
        });
        if c {
            *v = Value::Vec2(Vec2::new(a.x, a.y));
        }
        c
    }
}

pub struct Vec3Drawer;
impl PropertyDrawer for Vec3Drawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut a = match v {
            Value::Vec3(x) => *x,
            _ => Vec3::ZERO,
        };
        let c = prop_row(ui, p, env, |ui| {
            let w = ((ui.available_width() - 45.0) / 3.0).max(36.0);
            axis(ui, "X", X, &mut a.x, p, w)
                | axis(ui, "Y", Y, &mut a.y, p, w)
                | axis(ui, "Z", Z, &mut a.z, p, w)
        });
        if c {
            *v = Value::Vec3(a);
        }
        c
    }
}

pub struct ColorDrawer;
impl PropertyDrawer for ColorDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let c0 = v.as_color().unwrap_or(Color::WHITE);
        let mut c32 = Color32::from_rgba_unmultiplied(c0.r, c0.g, c0.b, c0.a);
        let changed = prop_row(ui, p, env, |ui| {
            let r = egui::color_picker::color_edit_button_srgba(
                ui,
                &mut c32,
                egui::color_picker::Alpha::OnlyBlend,
            )
            .changed();
            let [r_, g, b, a] = c32.to_srgba_unmultiplied();
            ui.label(
                egui::RichText::new(format!("#{r_:02X}{g:02X}{b:02X}{a:02X}"))
                    .monospace()
                    .small(),
            );
            r
        });
        if changed {
            let [r, g, b, a] = c32.to_srgba_unmultiplied();
            *v = Value::Color(Color::rgba(r, g, b, a));
        }
        changed
    }
}

pub struct EnumDrawer;
impl PropertyDrawer for EnumDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let cur = v.as_f64().unwrap_or(0.0) as i64;
        let mut sel = cur;
        let name = p
            .enum_list
            .iter()
            .find(|e| e.value == cur)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| cur.to_string());
        prop_row(ui, p, env, |ui| {
            egui::ComboBox::from_id_salt(&p.name)
                .selected_text(name)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for e in &p.enum_list {
                        ui.selectable_value(&mut sel, e.value, &e.name);
                    }
                });
        });
        if sel != cur {
            *v = Value::Enum(sel);
            return true;
        }
        false
    }
}

/// A single category bit, not a bitmask or Value::Enum. Preserve existing
/// signed/unsigned aliases and invalid imported values until an explicit edit.
pub struct CollisionGroupDrawer;

// Real widget geometry, compiled only for the headless Inspector regression
// tests. Thread-local so parallel test runs cannot capture each other's UI.
#[cfg(test)]
pub(crate) mod collision_group_hits {
    use std::{cell::RefCell, collections::BTreeMap};
    thread_local! {
        static HITS: RefCell<BTreeMap<String, egui::Rect>> = RefCell::new(BTreeMap::new());
    }
    pub fn clear() { HITS.with(|hits| hits.borrow_mut().clear()); }
    pub fn record(key: String, rect: egui::Rect) {
        HITS.with(|hits| { hits.borrow_mut().insert(key, rect); });
    }
    pub fn get(key: &str) -> Option<egui::Rect> {
        HITS.with(|hits| hits.borrow().get(key).copied())
    }
}

fn category_bit(value: &Value) -> Option<usize> {
    let number = match value {
        Value::Int(n) | Value::Enum(n) => *n,
        _ => return None,
    };
    crate::domain::physics::collision_group_bit(number)
}

fn choose_category(value: &mut Value, choice: i64) -> bool {
    let Some(bit) = crate::domain::physics::collision_group_bit(choice) else { return false; };
    if category_bit(value) == Some(bit) { return false; }
    *value = Value::Int(choice);
    true
}

impl PropertyDrawer for CollisionGroupDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, value: &mut Value, env: &DrawEnv) -> bool {
        let current = category_bit(value);
        let selected = p.enum_list.iter()
            .find(|e| crate::domain::physics::collision_group_bit(e.value).is_some_and(|b| Some(b) == current))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| format!("Invalid category ({})", value.to_json()));
        let mut choice = None;
        prop_row(ui, p, env, |ui| {
            let response = egui::ComboBox::from_id_salt(&p.name)
                .selected_text(selected)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for item in &p.enum_list {
                        let Some(bit) = crate::domain::physics::collision_group_bit(item.value) else { continue; };
                        let response = ui.selectable_label(Some(bit) == current, &item.name);
                        #[cfg(test)]
                        if ui.clip_rect().contains(response.rect.center()) {
                            collision_group_hits::record(format!("bit:{bit}"), response.rect);
                        }
                        if response.clicked() {
                            choice = Some(item.value);
                        }
                    }
                });
            #[cfg(test)]
            collision_group_hits::record("combo".into(), response.response.rect);
            let _ = response;
        });
        choice.is_some_and(|selected| choose_category(value, selected))
    }
}

#[cfg(test)]
mod collision_group_drawer_tests {
    use super::*;

    #[test]
    fn group_selection_keeps_numeric_contract_and_does_not_rewrite_aliases() {
        for original in [-2147483648i64, 2147483648] {
            let mut value = Value::Int(original);
            assert!(!choose_category(&mut value, -2147483648));
            assert_eq!(value, Value::Int(original));
            assert!(choose_category(&mut value, 2));
            assert_eq!(value, Value::Int(2));
            assert!(choose_category(&mut value, -2147483648));
            assert_eq!(value, Value::Int(-2147483648));
        }
        let mut invalid = Value::Int(3);
        assert_eq!(category_bit(&invalid), None);
        assert!(!choose_category(&mut invalid, 0));
        assert!(!choose_category(&mut invalid, 3));
        assert_eq!(invalid, Value::Int(3));
        assert!(choose_category(&mut invalid, 1));
        assert_eq!(invalid, Value::Int(1));
        assert!(!choose_category(&mut invalid, 1));
    }
}

/// Asset reference (Unity ObjectField): drag an asset from the Assets panel, or pick one with
/// the target button; click pings it in Assets. Only assets of `asset_type` fit.
pub struct AssetDrawer;
impl PropertyDrawer for AssetDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let cur = match v {
            Value::Asset(a) => a.clone(),
            _ => None,
        };
        let wanted = p.asset_type.as_deref();
        let type_label = asset_type_label(env, wanted);
        let exact=|id:&str|{
            let mut rows=env.assets.iter().filter(|a|a.uuid==id);
            let a=rows.next()?;
            if rows.next().is_some()||a.is_dir||a.editor_only||!a.matches(wanted){None}else{Some(a)}
        };
        let asset = cur.as_deref().and_then(|id|exact(id));
        let (icon, tint) = asset
            .map(|a| asset_icon(env, a))
            .unwrap_or(("", Color32::GRAY));
        let mut new = cur.clone();
        prop_row(ui, p, env, |ui| {
            let field = ObjectField::new(
                ui.make_persistent_id(("asset-field", &p.name)),
                type_label.clone(),
            )
            .value(
                asset.map(|a| {
                    a.name
                        .rsplit_once('.')
                        .map(|x| x.0)
                        .unwrap_or(&a.name)
                        .to_owned()
                }),
                icon,
                tint,
            )
            .missing(cur.is_some() && asset.is_none())
            .enabled(!p.readonly);
            let r = field.show::<AssetDrag, String>(
                ui,
                |d| match exact(&d.0) {Some(a)=>Ok(a.uuid.clone()),None=>Err(format!("Missing, ambiguous, editor-only, or not a {type_label}"))},
                || {
                    crate::application::resource_picker::candidates(env.assets,wanted,"")
                        .iter()
                        .map(|a| {
                            let (icon, tint) = asset_icon(env, a);
                            PickItem {
                                key: a.uuid.clone(),
                                label: a.name.clone(),
                                detail: format!("{} · {}",a.url.trim_start_matches("db://"),a.uuid),
                                icon: icon.to_owned(),
                                tint,
                            }
                        })
                        .collect()
                },
            );
            if let Some(n) = r.picked {
                new = n;
            }
            if (r.ping || r.open)
                && let Some(a) = asset
            {
                ping::ping_asset(ui.ctx(), &a.url);
            }
            r.response.context_menu(|ui| {
                if let Some(id)=&cur{ui.weak(format!("UUID: {id}"));}
                if cur.is_some()&&asset.is_none(){ui.colored_label(Color32::YELLOW,"Missing or incompatible: select a typed replacement.");}
                if ui
                    .add_enabled(asset.is_some(), egui::Button::new("Locate in Assets"))
                    .clicked()
                {
                    if let Some(a) = asset {
                        ping::ping_asset(ui.ctx(), &a.url);
                    }
                    ui.close();
                }
                if ui
                    .add_enabled(cur.is_some() && !p.readonly, egui::Button::new("Clear"))
                    .clicked()
                {
                    new = None;
                    ui.close();
                }
            });
        });
        if new != cur {
            *v = Value::Asset(new);
            return true;
        }
        false
    }
}

/// "Sprite Frame" for `sprite-frame`, the class name for `so:Foo`, "Asset" for anything.
fn asset_type_label(env: &DrawEnv, wanted: Option<&str>) -> String {
    match wanted {
        None => "Asset".into(),
        Some(w) => match w.strip_prefix("so:") {
            Some(class) => class.to_owned(),
            None => env
                .asset_types
                .decl(w)
                .map(|d| d.label.clone())
                .unwrap_or_else(|| crate::domain::schema::humanize(w)),
        },
    }
}

/// The glyph and tint the Assets panel shows for an asset.
fn asset_icon<'e>(env: &DrawEnv<'e>, a: &crate::domain::asset::AssetInfo) -> (&'e str, Color32) {
    let decl = env.asset_types.decl(&a.asset_type);
    let icon = decl
        .map(|d| d.icon.as_str())
        .filter(|i| !i.is_empty())
        .unwrap_or("📄");
    let tint = decl
        .and_then(|d| d.color)
        .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
        .unwrap_or(Color32::from_gray(170));
    (icon, tint)
}

/// Node reference (also a component typed field, `target: Player`): drag a node from the
/// Hierarchy or pick one; click pings it in the Hierarchy, double-click selects it. A field
/// typed as a component only takes nodes that have that component.
pub struct NodeRefDrawer;
impl PropertyDrawer for NodeRefDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let cur = match v {
            Value::Node(n) => *n,
            _ => None,
        };
        let wanted = p.component_type.as_deref();
        let fits = |n: &crate::domain::Node| wanted.is_none_or(|t| node_has_class(env, n, t));
        let type_label = wanted
            .map(|t| t.rsplit('.').next().unwrap_or(t).to_owned())
            .unwrap_or_else(|| "Node".into());
        let node = cur.and_then(|n| env.scene.node(n));
        let mut new = cur;
        prop_row(ui, p, env, |ui| {
            let icon = node
                .map(crate::presentation::panels::hierarchy::node_icon)
                .unwrap_or("");
            let field = ObjectField::new(
                ui.make_persistent_id(("node-field", &p.name)),
                type_label.clone(),
            )
            .value(node.map(|n| n.name.clone()), icon, Color32::from_gray(190))
            .missing(cur.is_some() && node.is_none())
            .enabled(!p.readonly);
            let r = field.show::<NodeDrag, NodeId>(
                ui,
                |d| match env.scene.node(d.0) {
                    Some(n) if fits(n) => Ok(n.id),
                    Some(n) => Err(format!("{} has no {type_label} component", n.name)),
                    None => Err("Unknown node".into()),
                },
                || {
                    env.scene
                        .nodes()
                        .filter(|n| n.id != env.scene.root && fits(n))
                        .map(|n| PickItem {
                            key: n.id,
                            label: n.name.clone(),
                            detail: node_path(env, n.parent),
                            icon: crate::presentation::panels::hierarchy::node_icon(n).to_owned(),
                            tint: Color32::from_gray(190),
                        })
                        .collect()
                },
            );
            if let Some(n) = r.picked {
                new = n;
            }
            if let Some(n) = cur {
                if r.ping {
                    ping::ping_node(ui.ctx(), n);
                }
                if r.open {
                    ping::request_select_node(ui.ctx(), n);
                }
            }
            r.response.context_menu(|ui| {
                if ui
                    .add_enabled(node.is_some(), egui::Button::new("Select in Hierarchy"))
                    .clicked()
                {
                    if let Some(n) = cur {
                        ping::request_select_node(ui.ctx(), n);
                    }
                    ui.close();
                }
                if ui
                    .add_enabled(cur.is_some() && !p.readonly, egui::Button::new("Clear"))
                    .clicked()
                {
                    new = None;
                    ui.close();
                }
            });
        });
        if new != cur {
            *v = Value::Node(new);
            return true;
        }
        false
    }
}

/// Whether a node has a component of TypeScript class (or ccclass id, or interface) `class`.
fn node_has_class(env: &DrawEnv, n: &crate::domain::Node, class: &str) -> bool {
    n.components.iter().any(|c| {
        c.type_id == class
            || c.type_id.strip_prefix("cc.") == Some(class)
            || env.schemas.get(&c.type_id).is_some_and(|s| {
                s.script_class.as_deref() == Some(class) || s.implements.iter().any(|i| i == class)
            })
    })
}

/// `Canvas/Panel` for a node's parent chain (the scene root left out).
fn node_path(env: &DrawEnv, mut parent: Option<NodeId>) -> String {
    let mut parts = Vec::new();
    while let Some(p) = parent.filter(|p| *p != env.scene.root) {
        let Some(n) = env.scene.node(p) else { break };
        parts.push(n.name.as_str());
        parent = n.parent;
    }
    parts.reverse();
    parts.join("/")
}

/// Arrays: element list with add/remove, each element drawn by its kind's drawer.
pub struct ArrayDrawer;
impl PropertyDrawer for ArrayDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let mut items = match v {
            Value::Array(a) => a.clone(),
            _ => Vec::new(),
        };
        let ek = p.element_kind.unwrap_or(ValueKind::Float);
        let mut changed = false;
        egui::CollapsingHeader::new(format!("{} [{}]", p.label(), items.len()))
            .id_salt(("arr", &p.name))
            .show(ui, |ui| {
                let mut remove = None;
                for (i, item) in items.iter_mut().enumerate() {
                    let ep = PropertySchema {
                        name: format!("{}[{i}]", p.name),
                        kind: ek,
                        display_name: Some(format!("{i}")),
                        ..element_schema(p, ek)
                    };
                    ui.horizontal(|ui| {
                        if ui.small_button("×").on_hover_text("Remove").clicked() {
                            remove = Some(i);
                        }
                        let d: &dyn PropertyDrawer = match ek {
                            ValueKind::Bool => &BoolDrawer,
                            ValueKind::Int | ValueKind::Float => &NumberDrawer,
                            ValueKind::String => &StringDrawer,
                            ValueKind::Vec2 => &Vec2Drawer,
                            ValueKind::Vec3 => &Vec3Drawer,
                            ValueKind::Color => &ColorDrawer,
                            ValueKind::Enum => &EnumDrawer,
                            ValueKind::Asset => &AssetDrawer,
                            ValueKind::Node => &NodeRefDrawer,
                            ValueKind::Object => &ObjectDrawer,
                            ValueKind::Array => return,
                        };
                        ui.vertical(|ui| changed |= d.ui(ui, &ep, item, env));
                    });
                }
                if let Some(i) = remove {
                    items.remove(i);
                    changed = true;
                }
                if ui.small_button("+ Add element").clicked() {
                    items.push(Value::zero(ek));
                    changed = true;
                }
            });
        if changed {
            *v = Value::Array(items);
        }
        changed
    }
}

fn element_schema(p: &PropertySchema, ek: ValueKind) -> PropertySchema {
    PropertySchema {
        name: p.name.clone(),
        kind: ek,
        default: None,
        display_name: None,
        tooltip: None,
        min: p.min,
        max: p.max,
        step: p.step,
        slide: false,
        unit: None,
        multiline: false,
        enum_list: p.enum_list.clone(),
        asset_type: p.asset_type.clone(),
        element_kind: None,
        readonly: false,
        visible_if: None,
        group: None,
        display_order: 0,
        ui: None,
        object_type: p.object_type.clone(),
        header: None,
        space: None,
        hidden: false,
        component_type: p.component_type.clone(),
    }
}

/// `ui: "layer-mask"` — a bitmask shown as toggles for the layers named in `enum_list`.
pub struct BitmaskDrawer;
impl PropertyDrawer for BitmaskDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let cur = v.as_f64().unwrap_or(0.0) as i64;
        let mut m = cur;
        prop_row(ui, p, env, |ui| {
            ui.menu_button(format!("0x{cur:08X}"), |ui| {
                for e in &p.enum_list {
                    let mut on = m & e.value != 0;
                    if ui.checkbox(&mut on, &e.name).changed() {
                        m = if on { m | e.value } else { m & !e.value };
                    }
                }
            });
        });
        if m != cur {
            *v = Value::Int(m);
            return true;
        }
        false
    }
}

/// Nested serializable object (TS class implementing `ISerializable`, like Unity's
/// `[Serializable]`): a foldout with the class's own fields, each drawn by its drawer.
pub struct ObjectDrawer;
impl PropertyDrawer for ObjectDrawer {
    fn ui(&self, ui: &mut Ui, p: &PropertySchema, v: &mut Value, env: &DrawEnv) -> bool {
        let type_id = p
            .object_type
            .clone()
            .or_else(|| {
                if let Value::Object { type_id, .. } = v {
                    Some(type_id.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let Some(schema) = env.schemas.get(&type_id).cloned() else {
            ui.label(format!(
                "{}: unknown serializable type '{type_id}'",
                p.label()
            ));
            return false;
        };
        let mut fields = match v {
            Value::Object { fields, .. } => fields.clone(),
            _ => Default::default(),
        };
        let mut changed = false;
        egui::CollapsingHeader::new(format!("{}  ({})", p.label(), schema.label()))
            .id_salt(("obj", &p.name))
            .show(ui, |ui| {
                for fp in schema.ordered_properties() {
                    if fp.hidden {
                        continue;
                    }
                    if let Some(c) = &fp.visible_if
                        && !c.holds(fields.get(&c.property))
                    {
                        continue;
                    }
                    crate::extension::api::draw_attributes(ui, fp);
                    let mut fv = fields
                        .get(&fp.name)
                        .cloned()
                        .unwrap_or_else(|| fp.default_value());
                    ui.push_id(&fp.name, |ui| {
                        if env.reg.draw_property(ui, fp, &mut fv, env) {
                            fields.insert(fp.name.clone(), fv);
                            changed = true;
                        }
                    });
                }
            });
        if changed {
            *v = Value::Object { type_id, fields };
        }
        changed
    }
}

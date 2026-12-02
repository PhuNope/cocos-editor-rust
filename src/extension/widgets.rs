//! Renders data-defined widgets (`simple-json` panels and inspector slots).

use egui::{Color32, RichText, Ui};
use serde_json::Value as Json;

use super::model::Widget;
use crate::domain::Value;
use crate::domain::value::parse_hex;

/// What widgets can read and change. Implemented for panels (whole editor) and for
/// component inspectors (one component plus the shared store).
pub trait WidgetHost {
    fn text(&self, s: &str) -> String;
    /// Resolve a value reference: `prop.<name>`, `store.<key>`, or a literal number.
    fn resolve(&self, r: &str) -> Json;
    fn set_store(&mut self, key: &str, v: Json);
    fn post(&mut self, message: &str, args: Json);
    /// Draw a component property (only meaningful inside an inspector).
    fn property(&mut self, ui: &mut Ui, name: &str);
}

pub fn color(s: &str) -> Option<Color32> {
    parse_hex(s).map(|c| Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a))
}

pub fn show(ui: &mut Ui, widgets: &[Widget], host: &mut dyn WidgetHost) {
    for (i, w) in widgets.iter().enumerate() {
        ui.push_id(i, |ui| show_one(ui, w, host));
    }
}

fn number(j: &Json) -> f64 {
    match j {
        Json::Number(n) => n.as_f64().unwrap_or(0.0),
        Json::Bool(b) => *b as i32 as f64,
        Json::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn show_one(ui: &mut Ui, w: &Widget, host: &mut dyn WidgetHost) {
    match w {
        Widget::Label { text, strong, color: c } => {
            let mut t = RichText::new(host.text(text));
            if *strong {
                t = t.strong();
            }
            if let Some(c) = c.as_deref().and_then(color) {
                t = t.color(c);
            }
            ui.label(t);
        }
        Widget::Help { text } => {
            ui.label(RichText::new(host.text(text)).small().weak());
        }
        Widget::Separator => {
            ui.separator();
        }
        Widget::Button { label, message, args, tooltip } => {
            let mut r = ui.button(host.text(label));
            if let Some(t) = tooltip {
                r = r.on_hover_text(host.text(t));
            }
            if r.clicked() {
                host.post(message, args.clone());
            }
        }
        Widget::Progress { value, max, label, color: c } => {
            let v = number(&host.resolve(value));
            let m = number(&host.resolve(max)).max(1e-9);
            let frac = (v / m).clamp(0.0, 1.0) as f32;
            let text = label.as_deref().map(|l| host.text(l)).unwrap_or_else(|| format!("{v:.0} / {m:.0}"));
            let mut bar = egui::ProgressBar::new(frac).text(text);
            if let Some(c) = c.as_deref().and_then(color) {
                bar = bar.fill(c);
            }
            ui.add(bar);
        }
        Widget::Property { name } => host.property(ui, name),
        Widget::StoreNumber { key, label, min, max, slider } => {
            let mut v = number(&host.resolve(&format!("store.{key}")));
            let lo = min.unwrap_or(f64::MIN);
            let hi = max.unwrap_or(f64::MAX);
            let changed = ui
                .horizontal(|ui| {
                    ui.label(host.text(label));
                    if *slider && min.is_some() && max.is_some() {
                        ui.add(egui::Slider::new(&mut v, lo..=hi)).changed()
                    } else {
                        ui.add(egui::DragValue::new(&mut v).range(lo..=hi)).changed()
                    }
                })
                .inner;
            if changed {
                host.set_store(key, Json::from(v));
            }
        }
        Widget::StoreToggle { key, label } => {
            let mut b = host.resolve(&format!("store.{key}")).as_bool().unwrap_or(false);
            if ui.checkbox(&mut b, host.text(label)).changed() {
                host.set_store(key, Json::from(b));
            }
        }
        Widget::StoreText { key, label } => {
            let mut s = match host.resolve(&format!("store.{key}")) {
                Json::String(s) => s,
                Json::Null => String::new(),
                v => v.to_string(),
            };
            let changed = ui.horizontal(|ui| {
                ui.label(host.text(label));
                ui.text_edit_singleline(&mut s).changed()
            });
            if changed.inner {
                host.set_store(key, Json::from(s));
            }
        }
        Widget::Swatch { source } => {
            let c = match host.resolve(source) {
                Json::Array(a) => {
                    let g = |i: usize| a.get(i).and_then(Json::as_u64).unwrap_or(255) as u8;
                    Some(Color32::from_rgba_unmultiplied(g(0), g(1), g(2), g(3)))
                }
                Json::String(s) => color(&s),
                _ => None,
            };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(220.0), 18.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 3.0, c.unwrap_or(Color32::GRAY));
        }
        Widget::Row { children } => {
            ui.horizontal_wrapped(|ui| show(ui, children, host));
        }
        Widget::Group { title, children, collapsed } => {
            egui::CollapsingHeader::new(host.text(title)).default_open(!collapsed).show(ui, |ui| show(ui, children, host));
        }
        Widget::If { value, equals, children } => {
            let v = host.resolve(value);
            let same = match (v.as_f64(), equals.as_f64()) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                _ => &v == equals,
            };
            if same {
                show(ui, children, host);
            }
        }
    }
}

/// Shared resolution of `store.` and literal references.
pub fn resolve_common(r: &str, store: &std::collections::BTreeMap<String, Json>, prop: impl Fn(&str) -> Option<Value>) -> Json {
    if let Some(k) = r.strip_prefix("store.") {
        return store.get(k).cloned().unwrap_or(Json::Null);
    }
    if let Some(p) = r.strip_prefix("prop.") {
        return prop(p).map(|v| v.to_json()).unwrap_or(Json::Null);
    }
    r.parse::<f64>().map(Json::from).unwrap_or_else(|_| Json::from(r))
}

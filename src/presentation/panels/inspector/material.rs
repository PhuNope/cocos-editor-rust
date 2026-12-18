use super::{DrawEnv, PanelEnv, Ui, Value, ValueKind, gesture, schema};
use crate::domain::material::Material;

#[derive(Default)]
pub(super) struct MaterialEditor {
    url: String,
    version: u64,
    source: String,
    document: Option<Material>,
    error: Option<String>,
    pass: usize,
}

impl MaterialEditor {
    fn load(&mut self, env: &PanelEnv, url: &str) {
        if self.url != url { self.pass = 0; }
        self.url = url.into();
        self.version = env.ctx.history.version();
        self.document = None;
        self.error = None;
        match env.ctx.assets_repo().read_text(url) {
            Ok(text) => self.replace(env, text),
            Err(error) => self.error = Some(error),
        }
    }

    fn replace(&mut self, env: &PanelEnv, text: String) {
        match env.ctx.inspect_material(&text) {
            Ok(doc) => {
                self.pass = self.pass.min(doc.passes.len() - 1);
                self.source = text;
                self.document = Some(doc);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv, url: &str) {
        let reload = ui.horizontal(|ui| {
            ui.strong("Material");
            ui.small_button("Reload").clicked()
        }).inner;
        if self.url != url || self.version != env.ctx.history.version() || reload {
            self.load(env, url);
        }
        if let Some(message) = &self.error {
            ui.colored_label(crate::presentation::theme::palette(ui).warn, message.as_str());
        }
        let Some(doc) = &self.document else { return };
        ui.weak(format!("Technique {} · {} passes", doc.technique, doc.passes.len()));
        ui.label(egui::RichText::new(format!("Effect {}", doc.effect)).small());
        ui.horizontal_wrapped(|ui| {
            for i in 0..doc.passes.len() {
                ui.selectable_value(&mut self.pass, i, format!("Pass {i}"));
            }
        });
        ui.separator();
        let draw = DrawEnv {
            assets: &env.ctx.assets, asset_types: &env.ctx.asset_types, scene: &env.ctx.scene,
            label_width: env.ctx.profile.theme.label_width, schemas: &env.ctx.schemas,
            reg: env.reg, emphasis: false,
        };
        let mut edit = None;
        for field in &doc.passes[self.pass] {
            let name = &field.name;
            let mut value = field.value.clone();
            let changed = ui.push_id((url, self.pass, name), |ui| {
                let mut prop = match &mut value {
                    Value::Float(n) => return ui.horizontal(|ui| {
                        ui.label(name.as_str());
                        match field.range {
                            Some((min, max)) => ui.add(egui::Slider::new(n, min..=max)).changed(),
                            None => ui.add(egui::DragValue::new(n).speed(0.01)).changed(),
                        }
                    }).inner,
                    Value::Array(items) => return ui.vertical(|ui| {
                        ui.label(name.as_str());
                        ui.horizontal_wrapped(|ui| {
                            let mut changed = false;
                            for (v, axis) in items.iter_mut().zip(["X ", "Y ", "Z ", "W "]) {
                                if let Value::Float(n) = v {
                                    changed |= ui.add(egui::DragValue::new(n).speed(0.01).prefix(axis)).changed();
                                }
                            }
                            changed
                        }).inner
                    }).inner,
                    Value::Bool(b) => return ui.checkbox(b, name.as_str()).changed(),
                    Value::Color(_) => schema(name, ValueKind::Color),
                    Value::Asset(_) => schema(name, ValueKind::Asset),
                    Value::Int(_) => schema(name, ValueKind::Int),
                    _ => return false,
                };
                match prop.kind {
                    ValueKind::Int => {
                        prop.min = Some(-32768.);
                        prop.max = Some(32767.);
                        prop.display_name = Some(name.clone());
                    }
                    ValueKind::Asset => prop.asset_type = Some("texture".into()),
                    _ => {}
                }
                env.reg.draw_property(ui, &prop, &mut value, &draw)
            }).inner;
            if changed { edit = Some((name.clone(), value)); }
        }
        ui.weak("Edits save automatically. Restart Play Camera V2 to see changes.");
        if let Some((name, value)) = edit {
            let group = matches!(value, Value::Color(_) | Value::Int(_) | Value::Float(_) | Value::Array(_))
                .then(|| gesture(("material", url, self.pass, &name)));
            match env.ctx.edit_material(url, &self.source, self.pass, &name, &value, group) {
                Ok(text) => {
                    self.version = env.ctx.history.version();
                    self.replace(env, text);
                }
                Err(error) => self.error = Some(error),
            }
        }
    }
}

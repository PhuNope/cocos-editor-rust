use super::{DrawEnv, PanelEnv, Ui, Value, ValueKind, gesture, schema};
use crate::{domain::{material::Material,Color,NodeId,ComponentId},application::{material_preview as preview,scene3d::Stamp,UiRequest}};

#[derive(Default)]
pub(super) struct MaterialEditor {
    url: String,
    version: u64,
    source: String,
    document: Option<Material>,
    error: Option<String>,
    pass: usize,
    carrier: Option<String>,
    background: Option<Color>,
    target: Option<(NodeId,ComponentId)>,
    target_epoch: u64,
    dependencies: Option<(usize,Result<(String,Vec<String>),String>)>,
}

impl MaterialEditor {
    fn load(&mut self, env: &PanelEnv, url: &str) {
        if self.url != url { self.pass = 0; }
        self.target=None;
        self.dependencies=None;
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
        self.dependencies=None;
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
        if self.dependencies.as_ref().is_none_or(|(pass,_)|*pass!=self.pass){
            self.dependencies=Some((self.pass,preview::dependencies(env.ctx,doc,self.pass)));
        }
        let deps=self.dependencies.as_ref().unwrap();
        ui.collapsing("Material dependencies",|ui|match &deps.1{
            Ok((effect,textures))=>{
                ui.label(effect);
                if ui.small_button("Locate Effect").clicked(){env.ctx.selection.set(crate::application::Selection::Asset(effect.clone()));crate::presentation::ping::ping_asset(ui.ctx(),effect);}
                for texture in textures{ui.label(texture);if ui.small_button(format!("Locate {texture}")).clicked(){env.ctx.selection.set(crate::application::Selection::Asset(texture.clone()));crate::presentation::ping::ping_asset(ui.ctx(),texture);}}
            }
            Err(e)=>{ui.colored_label(crate::presentation::theme::palette(ui).warn,e);},
        });
        let epoch=env.ctx.scene_document_epoch();
        if self.target_epoch!=epoch{self.target=None;self.target_epoch=epoch;}
        let ready=deps.1.is_ok()&&!env.ctx.runtime_reserved()&&!env.ctx.playing&&!env.ctx.build_busy()&&env.ctx.prefab_edit_url().is_none();
        let id=env.ctx.asset(url).filter(|a|!a.editor_only&&!a.is_dir).map(|a|a.uuid.clone());
        let mut start=false;let mut assign=false;
        ui.collapsing("Preview & assign pass",|ui|{
            let textures=preview::textures(&env.ctx.assets);
            if self.carrier.as_ref().is_none_or(|id|!textures.iter().any(|a|&a.uuid==id)){self.carrier=textures.first().map(|a|a.uuid.clone());}
            let selected=textures.iter().find(|a|Some(&a.uuid)==self.carrier.as_ref()).map_or("Choose PNG",|a|a.url.as_str());
            egui::ComboBox::from_id_salt("material-preview-carrier").selected_text(selected).show_ui(ui,|ui|{
                for a in textures{ui.selectable_value(&mut self.carrier,Some(a.uuid.clone()),&a.url);}
            });
            ui.horizontal(|ui|{
                ui.label("Background");
                let color=self.background.get_or_insert(Color::rgba(36,42,51,255));
                let mut c=egui::Color32::from_rgb(color.r,color.g,color.b);
                if egui::color_picker::color_edit_button_srgba(ui,&mut c,egui::color_picker::Alpha::Opaque).changed(){*color=Color::rgba(c.r(),c.g(),c.b(),255);}
            });
            start=ui.add_enabled(ready&&id.is_some()&&self.carrier.is_some(),egui::Button::new("Preview in Game View")).clicked();
            ui.weak("Actual V2 Sprite pass, original left / override right. Stop to refresh.");
            let targets=preview::targets(env.ctx);
            if self.target.is_some_and(|(n,c)|!targets.iter().any(|(tn,tc,_)|(*tn,*tc)==(n,c))){self.target=None;}
            let label=targets.iter().find(|(n,c,_)|Some((*n,*c))==self.target).map_or("Choose inline Render Objects",|(_,_,label)|label.as_str());
            egui::ComboBox::from_id_salt("assign-material-pass").selected_text(label).show_ui(ui,|ui|{
                for (n,c,label) in targets{ui.selectable_value(&mut self.target,Some((n,c)),label);}
            });
            assign=ui.add_enabled(ready&&id.is_some()&&self.target.is_some(),egui::Button::new("Assign selected pass")).clicked();
            ui.weak("Changes only Material / pass / override mode. One Undo; Save Scene explicitly.");
        });
        if start&&let (Some(id),Some(texture))=(&id,&self.carrier){
            let stamp=Stamp::capture(env.ctx);
            env.ctx.ui_requests.push(UiRequest::PreviewMaterial(preview::Request{url:url.into(),material:id.clone(),source:self.source.clone(),pass:self.pass,texture:texture.clone(),background:self.background.unwrap_or(Color::rgba(36,42,51,255)),stamp}));
            ui.ctx().request_repaint();
        }
        if assign&&let (Some(id),Some(target))=(&id,self.target){
            if let Err(e)=preview::assign(env.ctx,url,id,&self.source,self.pass,target){self.error=Some(e);}else{self.version=env.ctx.history.version();}
        }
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
            let changed = ui.add_enabled_ui(!env.ctx.runtime_reserved()&&!env.ctx.build_busy(),|ui|ui.push_id((url, self.pass, name), |ui| {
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
            }).inner).inner;
            if changed && !env.ctx.runtime_reserved() && !env.ctx.build_busy() { edit = Some((name.clone(), value)); }
        }
        ui.weak("Edits save automatically. Stop and restart preview to see changes.");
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

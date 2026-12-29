use super::{DrawEnv, PanelEnv, Ui, ValueKind, schema};
use crate::application::render_features::AssignRendererAsset;
use crate::domain::{Node, Value, render_objects as ro, renderer_asset::{self, Feature, RendererAsset}};

pub(super) fn camera(ui: &mut Ui, env: &mut PanelEnv, node: &Node) {
    let Some(camera) = node.component("cc.Camera") else { return; };
    let ctx = &mut *env.ctx;
    let draw = DrawEnv { assets: &ctx.assets, asset_types: &ctx.asset_types, scene: &ctx.scene,
        label_width: ctx.profile.theme.label_width, schemas: &ctx.schemas, reg: env.reg, emphasis: false };
    let mut property = schema(renderer_asset::PROPERTY, ValueKind::Asset);
    property.display_name = Some("Renderer Asset".into());
    property.asset_type = Some(renderer_asset::KIND.into());
    let mut value = camera.get(renderer_asset::PROPERTY).cloned().unwrap_or(Value::Asset(None));
    if env.reg.draw_property(ui, &property, &mut value, &draw)
        && let Value::Asset(selected) = value {
        let valid=selected.as_deref().map(|id|crate::application::resource_picker::check_asset_assignment(ctx,id,Some("renderer"))).unwrap_or(Ok(()));
        match valid{Ok(())=>{ctx.execute(Box::new(AssignRendererAsset::new(node.id,camera.id,selected)));},Err(e)=>ctx.console.warn(e)}

    }
    if ui.small_button("Renderer Resource…").clicked(){
        super::resource_dialog::request(ui,crate::application::resource_picker::ResourceRequest::CameraRenderer{owner:node.id,camera:camera.id});
    }
    if let Some(Value::Asset(Some(id))) = camera.get(renderer_asset::PROPERTY) {
        if let Some(asset) = ctx.asset(id).filter(|a| a.asset_type == renderer_asset::KIND && !a.editor_only) {
            let url = asset.url.clone();
            ui.horizontal_wrapped(|ui| {
                ui.weak("Play uses the Renderer Asset. Clear its slot to restore the inline stack.");
                if ui.small_button("Inspect Renderer Asset").clicked() {
                    ctx.selection.set(crate::application::selection::Selection::Asset(url));
                }
            });
        } else {
            ui.colored_label(super::theme::palette(ui).warn, "Renderer Asset missing or editor-only; Play will not fall back.");
        }
    }
    if ro::features(node).next().is_some() && ui.small_button("Save inline stack as Renderer Asset").clicked() {
        let result = RendererAsset::from_camera(node).encode().and_then(|text| {
            let name = (0..).map(|i| if i == 0 { "Renderer.renderer".into() } else { format!("Renderer-{i:03}.renderer") })
                .find(|name| ctx.asset(&format!("db://assets/{name}")).is_none()).unwrap();
            ctx.assets_repo().create_file("db://assets", &name, text.as_bytes())
        });
        match result {
            Ok(url) => {
                ctx.refresh_assets();
                ctx.console.info(format!("Created {url}. Assign it in Camera > Renderer Asset."));
            }
            Err(error) => ctx.console.error(error),
        }
    }
}

#[derive(Default)]
pub(super) struct AssetEditor {
    url: String,
    version: u64,
    source: String,
    document: Option<RendererAsset>,
    selected: usize,
    dirty: bool,
    error: Option<String>,
}

impl AssetEditor {
    fn load(&mut self, env: &PanelEnv, url: &str) {
        self.url = url.into();
        self.version = env.ctx.history.version();
        self.selected = 0;
        self.dirty = false;
        self.document = None;
        self.error = None;
        let result = env.ctx.asset(url).filter(|a| a.size <= renderer_asset::MAX_BYTES)
            .ok_or_else(|| "Renderer Asset missing or larger than 64 KiB".to_owned())
            .and_then(|_| env.ctx.assets_repo().read_text(url))
            .and_then(|text| RendererAsset::parse(text.as_bytes()).map(|doc| (doc, text)));
        match result {
            Ok((doc, text)) => { self.document = Some(doc); self.source = text; }
            Err(error) => self.error = Some(error),
        }
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv, url: &str) {
        let reload = ui.small_button("Reload Renderer Asset").clicked();
        if self.url != url || reload || (!self.dirty && self.version != env.ctx.history.version()) {
            self.load(env, url);
        }
        let Some(doc) = &mut self.document else {
            if let Some(error) = &self.error { ui.colored_label(super::theme::palette(ui).warn, error); }
            return;
        };
        let Some(schema) = env.ctx.schemas.get(ro::TYPE) else { return; };
        super::render_features::order_preview(
            ui, "Configured Sprite pass order", doc.features.iter().map(|f| (f.enabled, &f.props)),
        );
        ui.weak("Apply changes for the next Play.");
        let count = doc.features.len();
        self.selected = self.selected.min(count - 1);
        ui.horizontal_wrapped(|ui| {
            for (index, row) in doc.features.iter().enumerate() {
                let label = match row.props.get("featureName") { Some(Value::String(s)) => s.as_str(), _ => "Render Objects" };
                ui.selectable_value(&mut self.selected, index, format!("{}. {label}", index + 1));
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut i = self.selected;
            if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                doc.features.swap(i, i - 1); i -= 1; self.dirty = true;
            }
            if ui.add_enabled(i + 1 < count, egui::Button::new("Down")).clicked() {
                doc.features.swap(i, i + 1); i += 1; self.dirty = true;
            }
            if ui.add_enabled(count < ro::LIMIT, egui::Button::new("Add")).clicked() {
                i = doc.features.len();
                doc.features.push(Feature { enabled: true, props: schema.default_props() });
                self.dirty = true;
            }
            if ui.add_enabled(doc.features.len() < ro::LIMIT, egui::Button::new("Duplicate")).clicked() {
                doc.features.insert(i+1, doc.features[i].clone()); i += 1; self.dirty = true;
            }
            if ui.add_enabled(doc.features.len() > 1, egui::Button::new("Remove")).clicked() {
                doc.features.remove(i); i = i.min(doc.features.len()-1); self.dirty = true;
            }
            self.selected = i;
        });
        let feature = &mut doc.features[self.selected];
        self.dirty |= ui.checkbox(&mut feature.enabled, "Enabled").changed();
        let draw = DrawEnv { assets: &env.ctx.assets, asset_types: &env.ctx.asset_types, scene: &env.ctx.scene,
            label_width: env.ctx.profile.theme.label_width, schemas: &env.ctx.schemas, reg: env.reg, emphasis: false };
        ui.push_id((url, self.selected), |ui| {
            for p in schema.ordered_properties() {
                if p.hidden || p.visible_if.as_ref().is_some_and(|cond| !cond.holds(feature.props.get(&cond.property))) { continue; }
                let mut value = feature.props.get(&p.name).cloned().unwrap_or_else(|| p.default_value());
                if ui.add_enabled_ui(!p.readonly, |ui| env.reg.draw_property(ui, p, &mut value, &draw)).inner {
                    feature.props.insert(p.name.clone(), value);
                    self.dirty = true;
                }
            }
        });
        super::render_features::attachment_preview(
            ui,
            feature.enabled,
            feature.props.get("filterLayers"),
            feature.props.get("stencil"),
        );
        if ui.add_enabled(self.dirty, egui::Button::new("Apply Renderer Asset")).clicked() {
            match doc.encode() {
                Ok(text) if env.ctx.save_renderer_asset(url, &self.source, text.clone()) => {
                    self.source = text;
                    self.version = env.ctx.history.version();
                    self.error = None;
                    self.dirty = false;
                }
                Ok(_) => self.error = Some("Could not save. See Console; reload if the file changed.".into()),
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(error) = &self.error { ui.colored_label(super::theme::palette(ui).warn, error); }
    }
}

//! Inspector panel: node header and transform, then each component with its custom editors
//! (header / body / footer slots), "Add Component", and asset inspectors for assets.

mod material;
mod render_features;
mod renderer_asset;
mod schema_view;
mod migration_dialog;
mod managed_dialog;
mod event_drawer;
pub(crate) mod resource_dialog;
pub(crate) mod complex_dialog;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};

use egui::{RichText, Ui};
use serde_json::Value as Json;

use crate::application::commands::{
    Batch, Command, MoveComponent, NodeField, SetComponentEnabled, SetNodeField, SetProperty,
};
use crate::application::{EditorContext, Selection};
use crate::domain::prefab::PrefabField;
use crate::domain::schema::EnumItem;
use crate::domain::{Component, ComponentId, NodeId, PropertySchema, Value, ValueKind};
use crate::extension::api::{ComponentView, DrawEnv, Panel, PanelEnv};
use crate::presentation::theme;

#[derive(Default)]
pub struct InspectorPanel {
    pinned: Option<Selection>,
    material: material::MaterialEditor,
    renderer_asset: renderer_asset::AssetEditor,
    add_filter: String,
    property_filter: String,
    fold_command: Option<bool>,
    resource_dialog: resource_dialog::ResourceDialog,
    complex_dialog: complex_dialog::ComplexDialog,
    migration_dialog: migration_dialog::MigrationDialog,
    managed_dialog: managed_dialog::ManagedDialog,
    /// The Add Component search box takes focus on the frame the popup opens.
    add_focus: bool,
    component_clipboard: Option<(String, BTreeMap<String, Value>)>,
    textures: HashMap<String, egui::TextureHandle>,
    /// Open ScriptableObject assets (url -> data), saved on every edit.
    scriptables: HashMap<String, crate::domain::scriptable::ScriptableAsset>,
    /// History version the cache was read at; undo/redo invalidates it.
    scriptables_version: u64,
    /// Debug mode (Unity's Inspector "Debug"): raw node data, ids and links.
    debug: bool,
    /// (root, history version) -> overrides, so the prefab file isn't read every frame.
    prefab_overrides: Option<((u64, u64), Option<usize>)>,
    prefab_base_cache: Option<((u64, u64), Option<String>)>,
    /// Resolved prefab by uuid, cached for one history version (override marks).
    prefab_resolved: HashMap<String, (u64, crate::domain::prefab::PrefabAsset)>,
}

fn gesture(parts: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

impl Panel for InspectorPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        let sel = self
            .pinned
            .clone()
            .unwrap_or_else(|| env.ctx.selection.current().clone());
        ui.horizontal(|ui| {
            if ui
                .add_enabled(env.ctx.selection.can_go_back(), egui::Button::new("◀"))
                .on_hover_text("Backward selection")
                .clicked()
            {
                env.ctx.selection.go_back();
                env.ctx.normalize_editor_selection();
            }
            if ui
                .add_enabled(env.ctx.selection.can_go_forward(), egui::Button::new("▶"))
                .on_hover_text("Forward selection")
                .clicked()
            {
                env.ctx.selection.go_forward();
                env.ctx.normalize_editor_selection();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pinned = self.pinned.is_some();
                let tip = if pinned {
                    "Inspect any selected object"
                } else {
                    "Pin to inspect the current object"
                };
                if ui
                    .selectable_label(pinned, "📌")
                    .on_hover_text(tip)
                    .clicked()
                {
                    self.pinned = if pinned {
                        None
                    } else {
                        Some(env.ctx.selection.current().clone())
                    };
                }
                ui.toggle_value(&mut self.debug, "Debug")
                    .on_hover_text("Show raw data, ids and prefab links");
            });
        });
        ui.horizontal_wrapped(|ui|{
            if ui.add(egui::TextEdit::singleline(&mut self.property_filter).hint_text("Search properties").desired_width(145.0)).changed(){self.fold_command=Some(true);}
            if ui.small_button("Clear").clicked(){self.property_filter.clear();}
            if ui.small_button("Expand All").clicked(){self.fold_command=Some(true);}
            if ui.small_button("Collapse All").clicked(){self.fold_command=Some(false);}
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match sel {
                Selection::None => {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Select a node or an asset to inspect it").weak())
                    });
                }
                Selection::Nodes(nodes) => {
                    if nodes.iter().any(|n|!env.ctx.scene.contains(*n)){
                        ui.weak("Inspector selection is stale; select the nodes again.");return;
                    }
                    if !nodes.is_empty() {
                        if nodes.iter().any(|id|!env.ctx.editor_can_select(*id)){
                            ui.label("Inspector read-only: selection is hidden, locked, isolated out or filtered. Restore its editor state to edit.");
                        }else if nodes.len()>1||!self.property_filter.trim().is_empty(){self.schema_node_ui(ui,env,&nodes);}else{self.node_ui(ui, env, &nodes);}
                    }
                }
                Selection::Asset(url) => self.asset_ui(ui, env, &url),
            });
        if let Some(request)=resource_dialog::take(ui){self.resource_dialog.open(env.ctx,request);}
        self.resource_dialog.ui(ui,env.ctx);
        if let Some(request)=complex_dialog::take(ui){self.complex_dialog.open(env.ctx,request);}
        self.complex_dialog.ui(ui,env.ctx,env.reg);
        self.migration_dialog.ui(ui,env.ctx);
        self.managed_dialog.ui(ui,env.ctx);
        self.fold_command=None;
        if ui.input(|i|i.pointer.any_released()||i.key_pressed(egui::Key::Enter)||i.key_pressed(egui::Key::Escape)||i.key_pressed(egui::Key::Tab)){env.ctx.history.end_gesture();}
    }
}

impl InspectorPanel {
    fn node_ui(&mut self, ui: &mut Ui, env: &mut PanelEnv, nodes: &[NodeId]) {
        let first = env.ctx.scene.node(nodes[0]).cloned().expect("filtered");
        let is_scene_root = first.id == env.ctx.scene.root && env.ctx.prefab_edit_url().is_none();
        if nodes.len()==1 && first.components.iter().any(|c|c.type_id=="cc.Button"&&!c.props.contains_key(crate::domain::semantic::managed_authoring::SLOT)){
            if ui.small_button("Legacy Signals · Button Click (migration)").on_hover_text("Open persistent connections for the selected Button").clicked(){
                env.ctx.post("open-panel",serde_json::json!({"panel":"signals"}));
            }
        }

        if env.ctx.stage_is_variant(){
            ui.horizontal_wrapped(|ui|{
                ui.label(RichText::new(if env.ctx.stage_node_inherited(first.id){"Inherited from base · property edits become overrides"}else{"Variant-local node"}).small().strong());
                if ui.small_button("Overrides").clicked(){env.ctx.post("open-panel",serde_json::json!({"panel":"reusable-content"}));}
            });
        }
        let over_active = self.field_overridden(env.ctx, first.id, &PrefabField::Active);
        let over_name = self.field_overridden(env.ctx, first.id, &PrefabField::Name);
        let mut header_menus: Vec<(egui::Response, PrefabField)> = Vec::new();
        // Header: active toggle + name.
        ui.horizontal(|ui| {
            let mut active = first.active;
            if !is_scene_root {
                if over_active {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(4.0, 14.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 1.0, egui::Color32::from_rgb(140, 190, 255));
                }
                let r = ui
                    .checkbox(&mut active, "")
                    .on_hover_text("Enable or disable node");
                if r.changed() {
                    let cmds = nodes
                        .iter()
                        .map(|n| {
                            Box::new(SetNodeField::new(*n, NodeField::Active(active)))
                                as Box<dyn Command>
                        })
                        .collect();
                    env.ctx.execute(Box::new(Batch::new("Toggle active", cmds)));
                }
                if over_active {
                    header_menus.push((r, PrefabField::Active));
                }
            }
            let mut name = first.name.clone();
            let mut edit = egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY);
            if over_name {
                edit = edit.text_color(egui::Color32::from_rgb(236, 242, 255));
            }
            let r = ui.add(edit);
            if r.changed() && nodes.len() == 1 {
                env.ctx.execute_gesture(
                    Box::new(SetNodeField::new(first.id, NodeField::Name(name))),
                    Some(gesture(("name", first.id))),
                );
            }
            if over_name {
                header_menus.push((r, PrefabField::Name));
            }
        });
        for (r, field) in header_menus {
            prefab_field_menu(r, env.ctx, first.id, field);
        }
        if nodes.len() > 1 {
            ui.label(
                RichText::new(format!(
                    "{} nodes selected — edits apply to all of them",
                    nodes.len()
                ))
                .weak(),
            );
        }
        if let Some(root) = env.ctx.prefab_root_of(first.id) {
            self.prefab_bar(ui, env, root);
        }
        if is_scene_root {
            ui.label(RichText::new("Scene root").weak());
            return;
        }

        // Node section: transform and layer, drawn with the same drawers as components.
        let over_pos = self.field_overridden(env.ctx, first.id, &PrefabField::Position);
        let over_rot = self.field_overridden(env.ctx, first.id, &PrefabField::Rotation);
        let over_scale = self.field_overridden(env.ctx, first.id, &PrefabField::Scale);
        let over_layer = self.field_overridden(env.ctx, first.id, &PrefabField::Layer);
        let over_tag = self.field_overridden(env.ctx, first.id, &PrefabField::Tag);
        let layers_enum: Vec<EnumItem> = env
            .ctx
            .profile
            .project
            .layers
            .iter()
            .map(|l| EnumItem {
                name: l.name.clone(),
                value: l.value,
            })
            .collect();
        let tags = env.ctx.profile.project.tags.clone();
        let reg = env.reg;
        let mut node_menus: Vec<(egui::Response, PrefabField)> = Vec::new();
        let mut node_edits: Vec<NodeField> = Vec::new();
        {
            let mut draw_env = DrawEnv {
                assets: &env.ctx.assets,
                asset_types: &env.ctx.asset_types,
                scene: &env.ctx.scene,
                label_width: env.ctx.profile.theme.label_width,
                schemas: &env.ctx.schemas,
                reg,
                emphasis: false,
            };
            egui::CollapsingHeader::new(RichText::new("Node").strong())
                .default_open(true).open(self.fold_command)
                .show(ui, |ui| {
                    let vec_prop = |name: &str| PropertySchema {
                        step: Some(1.0),
                        ..schema(name, ValueKind::Vec3)
                    };
                    let mut pos = Value::Vec3(first.position);
                    draw_env.emphasis = over_pos;
                    let pos_row = ui.scope(|ui| {
                        if reg.draw_property(ui, &vec_prop("position"), &mut pos, &draw_env)
                            && let Value::Vec3(v) = pos
                        {
                            node_edits.push(NodeField::Position(v));
                        }
                    });
                    if over_pos {
                        node_menus.push((pos_row.response, PrefabField::Position));
                    }
                    let mut rot = Value::Vec3(first.rotation);
                    draw_env.emphasis = over_rot;
                    let rot_row = ui.scope(|ui| {
                        if reg.draw_property(
                            ui,
                            &PropertySchema {
                                unit: Some("°".into()),
                                ..vec_prop("rotation")
                            },
                            &mut rot,
                            &draw_env,
                        ) && let Value::Vec3(v) = rot
                        {
                            node_edits.push(NodeField::Rotation(v));
                        }
                    });
                    if over_rot {
                        node_menus.push((rot_row.response, PrefabField::Rotation));
                    }
                    let mut sc = Value::Vec3(first.scale);
                    draw_env.emphasis = over_scale;
                    let scale_row = ui.scope(|ui| {
                        if reg.draw_property(
                            ui,
                            &PropertySchema {
                                step: Some(0.01),
                                ..schema("scale", ValueKind::Vec3)
                            },
                            &mut sc,
                            &draw_env,
                        ) && let Value::Vec3(v) = sc
                        {
                            node_edits.push(NodeField::Scale(v));
                        }
                    });
                    if over_scale {
                        node_menus.push((scale_row.response, PrefabField::Scale));
                    }
                    let layers = PropertySchema {
                        enum_list: layers_enum.clone(),
                        ..schema("layer", ValueKind::Enum)
                    };
                    let mut layer = Value::Enum(first.layer);
                    draw_env.emphasis = over_layer;
                    let layer_row = ui.scope(|ui| {
                        if reg.draw_property(ui, &layers, &mut layer, &draw_env)
                            && let Value::Enum(l) = layer
                        {
                            node_edits.push(NodeField::Layer(l));
                        }
                    });
                    if over_layer {
                        node_menus.push((layer_row.response, PrefabField::Layer));
                    }
                    draw_env.emphasis = over_tag;
                    let tag_row = ui.scope(|ui| {
                        ui.horizontal(|ui| {
                            let w =
                                (ui.available_width() * draw_env.label_width).clamp(60.0, 220.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(w, 18.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(w);
                                    let color = if over_tag {
                                        egui::Color32::from_rgb(236, 242, 255)
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    ui.label(RichText::new("Tag").color(color));
                                },
                            );
                            let mut tag = first.tag.clone();
                            egui::ComboBox::from_id_salt("node-tag")
                                .selected_text(if tag.is_empty() {
                                    "Untagged".to_owned()
                                } else {
                                    tag.clone()
                                })
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut tag, String::new(), "Untagged");
                                    for t in &tags {
                                        ui.selectable_value(&mut tag, t.clone(), t);
                                    }
                                });
                            if tag != first.tag {
                                node_edits.push(NodeField::Tag(tag));
                            }
                        });
                    });
                    if over_tag {
                        node_menus.push((tag_row.response, PrefabField::Tag));
                    }
                });
        }
        for (r, field) in node_menus {
            prefab_field_menu(r, env.ctx, first.id, field);
        }
        for e in node_edits {
            let slot = format!("{e:?}")
                .split('(')
                .next()
                .unwrap_or_default()
                .to_owned();
            let cmds = nodes
                .iter()
                .map(|n| Box::new(SetNodeField::new(*n, e.clone())) as Box<dyn Command>)
                .collect();
            env.ctx.execute_gesture(
                Box::new(Batch::new("Edit transform", cmds)),
                Some(gesture((slot, nodes))),
            );
        }

        // Components. Configuration is refreshed outside the render loop.
        if let Err(error)=&env.ctx.physics_backend {
            ui.label(RichText::new(format!("Physics Web configuration: {error}")).color(theme::palette(ui).warn));
        }
        if nodes.len() == 1 && first.component("cc.Camera").is_some() {
            render_features::add_button(ui, env.ctx, &first);
            renderer_asset::camera(ui, env, &first);
        }
        let comps = first.components.clone();
        for (idx, comp) in comps.iter().enumerate() {
            ui.push_id(comp.id.0, |ui| {
                let nth = comps
                    .iter()
                    .take(idx)
                    .filter(|c| c.type_id == comp.type_id)
                    .count();
                self.component_ui(ui, env, nodes, &first.id, comp, idx, comps.len(), nth)
            });
        }

        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            let btn = ui.add(
                egui::Button::new(RichText::new("Add Component").strong())
                    .min_size(egui::vec2(ui.available_width().clamp(160.0, 260.0), 24.0)),
            );
            if btn.clicked() {
                self.add_filter.clear();
                self.add_focus = true;
            }
            // Clicks inside (the search box, category headers) keep it open; only a click
            // elsewhere, Escape or a choice closes it.
            let popup_id = egui::Popup::default_response_id(&btn);
            let chosen = egui::Popup::from_toggle_button_response(&btn)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .width(btn.rect.width().max(260.0))
                .show(|ui| self.add_component_menu(ui, env.ctx, nodes))
                .is_some_and(|r| r.inner);
            if chosen {
                egui::Popup::close_id(ui.ctx(), popup_id);
            }
        });
        if self.debug {
            egui::CollapsingHeader::new(RichText::new("Debug").strong())
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "node id {}   parent {:?}",
                            first.id.0,
                            first.parent.map(|p| p.0)
                        ))
                        .monospace()
                        .small(),
                    );
                    if let Some(l) = &first.prefab {
                        ui.label(
                            RichText::new(format!(
                                "prefab {} (file id {}, root {})",
                                l.url, l.file_id, l.root
                            ))
                            .monospace()
                            .small(),
                        );
                    }
                    let mut raw =
                        serde_json::to_string_pretty(env.ctx.scene.node(first.id).expect("exists"))
                            .unwrap_or_default();
                    ui.add(
                        egui::TextEdit::multiline(&mut raw)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
        }
        ui.add_space(12.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn component_ui(
        &mut self,
        ui: &mut Ui,
        env: &mut PanelEnv,
        nodes: &[NodeId],
        node_id: &NodeId,
        comp: &Component,
        idx: usize,
        count: usize,
        nth: usize,
    ) {
        let mut schema = env.ctx.schemas.get(&comp.type_id).cloned();
        if let Some(schema) = &mut schema {
            let matrix = env.ctx.physics_backend.as_ref().ok().and_then(Option::as_ref)
                .and_then(|backend| backend.collision_matrix.as_ref());
            crate::application::physics_inspection::project_group_choices(
                schema, &env.ctx.profile.project.physics_group_names, matrix);
        }
        let overridden = self.overridden_component_props(env.ctx, *node_id, &comp.type_id, nth);
        let title = schema
            .as_ref()
            .map(|s| s.label())
            .unwrap_or_else(|| comp.type_id.clone());
        let title = if comp.type_id == crate::domain::render_objects::TYPE {
            render_features::title(comp, nth)
        } else {
            title
        };
        let pal = theme::palette(ui);
        let id = ui.make_persistent_id(("comp", comp.id.0));
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        if let Some(open)=self.fold_command{state.set_open(open);}
        let header = ui.horizontal(|ui| {
            state.show_toggle_button(ui, egui::collapsing_header::paint_default_icon);
            let mut enabled = comp.enabled;
            if ui
                .checkbox(&mut enabled, "")
                .on_hover_text("Enable or disable component")
                .changed()
            {
                env.ctx.execute(Box::new(SetComponentEnabled {
                    node: *node_id,
                    component: comp.id,
                    enabled,
                }));
            }
            let t = if schema.is_none() {
                RichText::new(format!("{title} (missing script)")).color(pal.warn)
            } else {
                RichText::new(title).strong()
            };
            if ui
                .add(egui::Label::new(t).sense(egui::Sense::click()))
                .clicked()
            {
                state.toggle(ui);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("⚙", |ui| {
                    self.component_menu(
                        ui,
                        env.ctx,
                        *node_id,
                        comp,
                        idx,
                        count,
                        schema.as_ref().and_then(|s| s.help.clone()),
                    )
                });
                if let Some(s) = &schema
                    && !s.source.is_empty()
                    && s.source != "builtin"
                {
                    ui.label(RichText::new(&s.source).small().weak())
                        .on_hover_text("Declared by this extension");
                }
            });
        });
        let _ = header;
        if let Ok(Some(config))=&env.ctx.physics_backend {
            let backend=config.descriptor;
            let warning=crate::application::physics_inspection::component_warning(backend,comp,schema.as_ref())
                .or_else(||crate::application::physics_inspection::graph_warning(backend,&env.ctx.scene,*node_id,comp,schema.as_ref()))
                .or_else(||config.collision_matrix.as_ref().and_then(|matrix|
                    crate::application::physics_inspection::collision_warning(matrix,&env.ctx.scene,*node_id,comp,schema.as_ref())));
            if let Some(warning)=warning {
                ui.label(RichText::new(format!("{}: {warning}",backend.label)).small().color(pal.warn))
                    .on_hover_text("Authoring check for configured Web backend. Build preflight and package verification remain mandatory.");
            }
        }
        state.show_body_unindented(ui, |ui| {
            if nodes.len()==1 && managed_dialog::eligible(env.ctx,&comp.type_id,&comp.props){
                if ui.button(if crate::domain::signals::event_authoring::builtin_host(&comp.type_id){"Serializable Events…"}else{"Managed Graph · Events / Reference / Record / Map…"}).clicked(){self.managed_dialog.open(env.ctx,crate::application::managed_inspector::Request::Components(vec![(*node_id,comp.id)]));}
            }
            if comp.props.contains_key(crate::domain::semantic::managed_authoring::SLOT){
                ui.weak("Managed document owns these fields. Legacy values retained unchanged for recovery.");
                if let Some(raw)=managed_dialog::slot_raw(&comp.props){if ui.small_button("Copy managed raw").clicked(){ui.ctx().copy_text(raw.to_string());}}
                return;
            }
            if ui.small_button("Schema Diagnostics…").clicked(){
                self.migration_dialog.open(env.ctx,crate::application::schema_migration::MigrationRequest::Component{nodes:nodes.to_vec(),type_id:comp.type_id.clone(),nth});
            }
            if comp.type_id == crate::domain::render_objects::TYPE && nodes.len() == 1 {
                render_features::toolbar(ui, env.ctx, *node_id, comp);
            }
            if let Some(label) = crate::application::physics_inspection::authored_group_label(
                &env.ctx.profile.project.physics_group_names, comp, schema.as_ref()) {
                ui.label(RichText::new(label).small());
            }
            let editors = env.reg.editors_for(&comp.type_id).to_vec();
            let (edits, posts, writes) = {
                let ctx_ref: &EditorContext = env.ctx;
                let interp = |s: &str| ctx_ref.interpolate(s);
                let mut view = ComponentView {
                    node: ctx_ref.scene.node(*node_id).expect("exists"),
                    component: comp,
                    schema: schema.as_ref(),
                    env: DrawEnv {
                        assets: &ctx_ref.assets,
                        asset_types: &ctx_ref.asset_types,
                        scene: &ctx_ref.scene,
                        label_width: ctx_ref.profile.theme.label_width,
                        schemas: &ctx_ref.schemas,
                        reg: env.reg,
                        emphasis: false,
                    },
                    reg: env.reg,
                    edits: Vec::new(),
                    posts: Vec::new(),
                    store_writes: Vec::new(),
                    store: &ctx_ref.store,
                    interpolate: &interp,
                    overridden: &overridden,
                    component_nth: nth,
                };
                ui.indent("body", |ui| {
                    for (_, e) in &editors {
                        e.header(ui, &mut view);
                    }
                    let custom = editors.iter().rev().any(|(_, e)| e.body(ui, &mut view));
                    if !custom {
                        match &schema {
                            Some(s) => {
                                let mut current_group: Option<String> = None;
                                for p in s.ordered_properties() {
                                    if p.group != current_group {
                                        if let Some(g) = &p.group {
                                            ui.add_space(2.0);
                                            ui.label(RichText::new(g).small().color(pal.text_weak));
                                        }
                                        current_group = p.group.clone();
                                    }
                                    if !p.hidden&&p.visible_if.as_ref().is_none_or(|c|c.holds(view.value(&c.property).as_ref()))
                                        &&comp.props.get(&p.name).is_some_and(|v|!crate::application::schema_migration::kind_matches(p,v)){
                                        ui.colored_label(pal.warn,format!("{}: stored type differs from schema. Open Schema Diagnostics.",p.label()));
                                        continue;
                                    }
                                    view.property(ui, &p.name);
                                    if !p.hidden&&!p.readonly&&crate::application::inspector_properties::simple_kind(p)
                                        &&p.visible_if.as_ref().is_none_or(|c|c.holds(view.value(&c.property).as_ref())){
                                        let default=p.default_value();
                                        if view.value(&p.name).as_ref()!=Some(&default)
                                            &&crate::application::inspector_properties::validate_value(ctx_ref,p,&default).is_ok()
                                            &&ui.small_button("Reset Default").on_hover_text("Schema default; distinct from Revert prefab override").clicked(){
                                            view.set(&p.name,default);
                                        }
                                    }
                                }
                                if s.properties.is_empty() {
                                    ui.label(RichText::new("No editable properties").weak());
                                }
                            }
                            None => {
                                for (k, v) in &comp.props {
                                    ui.label(format!("{k}: {}", v.to_json()));
                                }
                            }
                        }
                    }
                    for (_, e) in &editors {
                        e.footer(ui, &mut view);
                    }
                });
                (view.edits, view.posts, view.store_writes)
            };
            // Apply after drawing: one command per property, across the whole selection.
            for (prop, value) in edits {
                if matches!(value,Value::Array(_)|Value::Object{..})&&let Some(schema)=env.ctx.schemas.get(&comp.type_id)
                    &&let Some(p)=schema.property(&prop){
                    let old=env.ctx.scene.node(*node_id).and_then(|n|n.component_by_id(comp.id)).and_then(|c|c.props.get(&prop)).cloned().unwrap_or_else(||p.default_value());
                    if let Err(e)=crate::application::complex_properties::validate_edit(env.ctx,p,&old,&value){env.ctx.console.warn(e);continue;}
                }
                if let Value::Asset(Some(id))=&value{
                    let wanted=env.ctx.schemas.get(&comp.type_id).and_then(|s|s.property(&prop)).and_then(|p|p.asset_type.as_deref());
                    if let Err(e)=crate::application::resource_picker::check_asset_assignment(env.ctx,id,wanted){env.ctx.console.warn(e);continue}
                }
                let mut cmds: Vec<Box<dyn Command>> = Vec::new();
                for n in nodes {
                    let target = if n == node_id {
                        Some(comp.id)
                    } else {
                        env.ctx
                            .scene
                            .node(*n)
                            .and_then(|x| x.components.iter().filter(|c| c.type_id == comp.type_id).nth(nth))
                            .map(|c| c.id)
                    };
                    if let Some(cid) = target {
                        cmds.push(Box::new(SetProperty::new(*n, cid, &prop, value.clone())));
                    }
                }
                let g = gesture((comp.id, &prop, nodes));
                env.ctx
                    .execute_gesture(Box::new(Batch::new(&format!("Set {prop}"), cmds)), Some(g));
            }
            for (k, v) in writes {
                env.ctx.store_set(&k, v);
            }
            for (m, a) in posts {
                let args = if a.is_null() {
                    serde_json::json!({ "node": node_id.0, "component": comp.id.0 })
                } else {
                    a
                };
                env.ctx.post(&m, args);
            }
        });
        ui.separator();
    }

    #[allow(clippy::too_many_arguments)]
    fn component_menu(
        &mut self,
        ui: &mut Ui,
        ctx: &mut EditorContext,
        node: NodeId,
        comp: &Component,
        idx: usize,
        count: usize,
        help: Option<String>,
    ) {
        if ui.button("Remove").clicked() {
            ctx.remove_component(node, comp.id);
            ui.close();
        }
        let managed=comp.props.contains_key(crate::domain::semantic::managed_authoring::SLOT);
        if ui.add_enabled(!managed,egui::Button::new("Reset")).clicked() {
            let defaults = ctx
                .schemas
                .get(&comp.type_id)
                .map(|s| s.default_props())
                .unwrap_or_default();
            let cmds = defaults
                .into_iter()
                .map(|(k, v)| Box::new(SetProperty::new(node, comp.id, &k, v)) as Box<dyn Command>)
                .collect();
            ctx.execute(Box::new(Batch::new("Reset component", cmds)));
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(idx > 0, egui::Button::new("Move Up"))
            .clicked()
        {
            ctx.execute(Box::new(MoveComponent::new(node, comp.id, -1)));
            ui.close();
        }
        if ui
            .add_enabled(idx + 1 < count, egui::Button::new("Move Down"))
            .clicked()
        {
            ctx.execute(Box::new(MoveComponent::new(node, comp.id, 1)));
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(!managed,egui::Button::new("Copy Component")).clicked() {
            self.component_clipboard = Some((comp.type_id.clone(), comp.props.clone()));
            ui.close();
        }
        let can_paste = self
            .component_clipboard
            .as_ref()
            .is_some_and(|(t,p)| !managed&&*t == comp.type_id&&!p.contains_key(crate::domain::semantic::managed_authoring::SLOT));
        if ui
            .add_enabled(can_paste, egui::Button::new("Paste Component Values"))
            .clicked()
        {
            if let Some((_, props)) = &self.component_clipboard {
                let cmds = props
                    .iter()
                    .map(|(k, v)| {
                        Box::new(SetProperty::new(node, comp.id, k, v.clone())) as Box<dyn Command>
                    })
                    .collect();
                ctx.execute(Box::new(Batch::new("Paste component values", cmds)));
            }
            ui.close();
        }
        if ui
            .add_enabled(
                self.component_clipboard.as_ref().is_some_and(|(_,p)|!p.contains_key(crate::domain::semantic::managed_authoring::SLOT)),
                egui::Button::new("Paste Component As New"),
            )
            .clicked()
        {
            if let Some((t, props)) = self.component_clipboard.clone() {
                let cid = ComponentId(ctx.scene.alloc_id());
                ctx.execute(Box::new(crate::application::commands::AddComponent {
                    node,
                    component: Component {
                        id: cid,
                        type_id: t,
                        enabled: true,
                        props,
                    },
                }));
            }
            ui.close();
        }
        if let Some(h) = help {
            ui.separator();
            ui.hyperlink_to("Help Document", h);
        }
    }

    /// Searchable component list (Unity's Add Component window): categories when the search
    /// is empty, a flat list of matches otherwise; Enter adds the first match. Returns true
    /// when a component was added.
    fn add_component_menu(
        &mut self,
        ui: &mut Ui,
        ctx: &mut EditorContext,
        nodes: &[NodeId],
    ) -> bool {
        let pal = theme::palette(ui);
        let te = ui.add(
            egui::TextEdit::singleline(&mut self.add_filter)
                .hint_text("Search components")
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.add_focus) {
            te.request_focus();
        }
        let f = self.add_filter.trim().to_lowercase();
        let mut cats: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for s in ctx.schemas.components() {
            if s.category == "hidden" {
                continue;
            }
            if !f.is_empty()
                && !s.label().to_lowercase().contains(&f)
                && !s.id.to_lowercase().contains(&f)
            {
                continue;
            }
            cats.entry(if s.category.is_empty() {
                "Other".into()
            } else {
                s.category.clone()
            })
            .or_default()
            .push((s.id.clone(), s.label()));
        }
        for items in cats.values_mut() {
            items.sort_by(|a, b| a.1.cmp(&b.1));
        }
        let mut chosen = None;
        if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            chosen = cats.values().flatten().next().map(|(id, _)| id.clone());
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let row = |ui: &mut Ui, id: &str, label: &str, cat: Option<&str>| {
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 22.0),
                        egui::Sense::click(),
                    );
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 2.0, pal.selection);
                    }
                    let y = rect.center().y;
                    ui.painter().text(
                        egui::pos2(rect.left() + 8.0, y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(12.5),
                        pal.text,
                    );
                    if let Some(c) = cat {
                        ui.painter().text(
                            egui::pos2(rect.right() - 6.0, y),
                            egui::Align2::RIGHT_CENTER,
                            c,
                            egui::FontId::proportional(10.5),
                            pal.text_weak,
                        );
                    }
                    resp.on_hover_text(id).clicked()
                };
                if cats.is_empty() {
                    ui.label(RichText::new("No component matches").weak());
                } else if f.is_empty() {
                    for (cat, items) in &cats {
                        egui::CollapsingHeader::new(RichText::new(cat).strong())
                            .id_salt(("add-cat", cat))
                            .default_open(false)
                            .show(ui, |ui| {
                                for (id, label) in items {
                                    if row(ui, id, label, None) {
                                        chosen = Some(id.clone());
                                    }
                                }
                            });
                    }
                } else {
                    for (cat, items) in &cats {
                        for (id, label) in items {
                            if row(ui, id, label, Some(cat)) {
                                chosen = Some(id.clone());
                            }
                        }
                    }
                }
            });
        match chosen {
            Some(t) => {
                for n in nodes {
                    ctx.add_component(*n, &t);
                }
                true
            }
            None => false,
        }
    }

    fn asset_ui(&mut self, ui: &mut Ui, env: &mut PanelEnv, url: &str) {
        let Some(asset) = env.ctx.asset(url).cloned() else {
            ui.label(RichText::new("Asset no longer exists").weak());
            return;
        };
        let label = env
            .ctx
            .asset_types
            .decl(&asset.asset_type)
            .map(|d| d.label.clone())
            .unwrap_or_else(|| asset.asset_type.clone());
        ui.heading(&asset.name);
        egui::Grid::new("asset-info")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (k, v) in [
                    ("Type", label),
                    ("Url", asset.url.clone()),
                    ("Uuid", asset.uuid.clone()),
                    ("Size", format!("{} bytes", asset.size)),
                ] {
                    ui.label(RichText::new(k).weak());
                    ui.label(v);
                    ui.end_row();
                }
            });
        ui.separator();
        let inspectors = env
            .reg
            .asset_inspectors
            .get(&asset.asset_type)
            .cloned()
            .unwrap_or_default();
        for (_, i) in &inspectors {
            i.ui(ui, &asset, env.ctx);
        }
        match asset.asset_type.as_str() {
            "material" => self.material.ui(ui, env, &asset.url),
            "renderer" => self.renderer_asset.ui(ui, env, &asset.url),
            "scriptable" => self.scriptable_ui(ui, env, &asset.url),
            "texture" => self.image_preview(ui, env.ctx, &asset.url),
            "script" | "json" | "text" | "effect" => {
                if let Ok(t) = env.ctx.assets_repo().read_text(&asset.url) {
                    egui::CollapsingHeader::new("Preview")
                        .default_open(true)
                        .show(ui, |ui| {
                            let mut s = t.chars().take(6000).collect::<String>();
                            ui.add(
                                egui::TextEdit::multiline(&mut s)
                                    .code_editor()
                                    .desired_width(f32::INFINITY)
                                    .interactive(false),
                            );
                        });
                }
            }
            "prefab" => {
                if let Some(base) = env.ctx.prefab_base(&asset.url) {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Prefab Variant of")
                                .color(egui::Color32::from_rgb(140, 190, 255)),
                        );
                        if ui
                            .link(&base.name)
                            .on_hover_text("Locate the base prefab")
                            .clicked()
                        {
                            crate::presentation::ping::ping_asset(ui.ctx(), &base.url);
                        }
                    });
                    self.variant_overrides(ui, env, &asset.url);
                    ui.separator();
                }
                if let Ok((_, p)) = env.ctx.load_prefab(&asset.url) {
                    ui.label(format!("{} node(s)", p.nodes.len()));
                    for n in p.nodes.iter().take(30) {
                        ui.label(
                            RichText::new(format!(
                                "• {}  [{}]",
                                n.name,
                                n.components
                                    .iter()
                                    .map(|c| c.type_id.trim_start_matches("cc."))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ))
                            .small(),
                        );
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Edit Prefab").clicked() {
                        env.ctx.post(
                            "edit-prefab",
                            Json::from(serde_json::json!({ "url": asset.url })),
                        );
                    }
                    if ui.button("Instantiate in Scene").clicked() {
                        env.ctx.instantiate_prefab(&asset.url, None, None);
                    }
                    if ui
                        .button("Create Variant")
                        .on_hover_text(
                            "A prefab that inherits this one and keeps only its own changes",
                        )
                        .clicked()
                        && let Some(url) = env.ctx.create_prefab_variant(&asset.url, None)
                    {
                        env.ctx.selection.set(Selection::Asset(url));
                    }
                });
            }
            "scene" => {
                if ui.button("Open Scene").clicked() {
                    env.ctx.post(
                        "open-scene",
                        Json::from(serde_json::json!({ "url": asset.url })),
                    );
                }
            }
            _ => {}
        }
    }

    /// Overrides stored in a prefab variant: node, component, field. Revert drops that one
    /// entry; the file stays a diff against the base.
    fn variant_overrides(&mut self, ui: &mut Ui, env: &mut PanelEnv, url: &str) {
        let Ok((_, crate::domain::prefab::PrefabFile::Variant(v))) = env.ctx.prefab_file(url)
        else {
            return;
        };
        let Ok((_, base)) = env.ctx.load_prefab(&v.base).or_else(|_|env.ctx.load_prefab(&v.base_url)) else {
            ui.label(RichText::new("Base prefab is missing").color(theme::palette(ui).warn));
            return;
        };
        let rows = crate::domain::prefab::list_overrides(&base, &v.overrides);
        ui.label(RichText::new(format!("Overrides ({})", rows.len())).strong());
        if rows.is_empty() {
            ui.label(
                RichText::new("No overrides — matches the base")
                    .small()
                    .weak(),
            );
            return;
        }
        for row in rows {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&row.node).strong());
                if !row.component.is_empty() {
                    ui.label(RichText::new(&row.component).small());
                }
                ui.label(RichText::new(&row.field).small());
                if !row.detail.is_empty() {
                    ui.label(RichText::new(&row.detail).weak().small());
                }
                if ui
                    .small_button("Revert")
                    .on_hover_text("Drop this override. The variant follows the base again")
                    .clicked()
                {
                    env.ctx.revert_variant_override(url, row.target.clone());
                }
            });
        }
    }

    /// ScriptableObject: its fields drawn with the same drawers as components, saved on change.
    fn scriptable_ui(&mut self, ui: &mut Ui, env: &mut PanelEnv, url: &str) {
        if env.ctx.history.version() != self.scriptables_version {
            self.scriptables.clear();
            self.scriptables_version = env.ctx.history.version();
        }
        if !self.scriptables.contains_key(url) {
            match env.ctx.load_scriptable(url) {
                Ok(a) => {
                    self.scriptables.insert(url.to_owned(), a);
                }
                Err(e) => {
                    ui.colored_label(theme::palette(ui).error, e);
                    return;
                }
            }
        }
        let original_asset = self.scriptables[url].clone();
        let mut asset = original_asset.clone();
        if managed_dialog::eligible(env.ctx,&asset.type_id,&asset.props){
            if ui.button("Managed Graph · SerializeReference / Record / Map…").clicked(){self.managed_dialog.open(env.ctx,crate::application::managed_inspector::Request::Scriptable(url.into()));}
        }
        if asset.props.contains_key(crate::domain::semantic::managed_authoring::SLOT){
            ui.weak("Managed document owns these fields; legacy data preserved.");
            if let Some(raw)=managed_dialog::slot_raw(&asset.props){if ui.small_button("Copy managed raw").clicked(){ui.ctx().copy_text(raw.to_string());}}
            return;
        }
        if ui.small_button("Schema Diagnostics…").clicked(){
            self.migration_dialog.open(env.ctx,crate::application::schema_migration::MigrationRequest::Scriptable{url:url.into()});
        }
        let Some(schema) = env.ctx.schemas.get(&asset.type_id).cloned() else {
            ui.colored_label(
                theme::palette(ui).warn,
                format!(
                    "Type '{}' is not declared by any script or extension",
                    asset.type_id
                ),
            );
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(schema.label()).strong());
            ui.label(
                RichText::new(format!("ScriptableObject · {}", schema.source))
                    .small()
                    .weak(),
            );
        });
        ui.separator();
        let env_draw = DrawEnv {
            assets: &env.ctx.assets,
            asset_types: &env.ctx.asset_types,
            scene: &env.ctx.scene,
            label_width: env.ctx.profile.theme.label_width,
            schemas: &env.ctx.schemas,
            reg: env.reg,
            emphasis: false,
        };
        let mut changed = false;
        let mut field = String::new();
        let mut current_group: Option<String> = None;
        let query=crate::application::inspector_properties::PropertyQuery::new(&self.property_filter);
        for p in schema.ordered_properties() {
            if !query.matches(&schema.label(),p)||p.hidden {
                continue;
            }
            crate::extension::api::draw_attributes(ui, p);
            if let Some(cond) = &p.visible_if
                && !cond.holds(asset.get(Some(&schema), &cond.property).as_ref())
            {
                continue;
            }
            if p.group != current_group {
                if let Some(g) = &p.group {
                    ui.label(RichText::new(g).small().weak());
                }
                current_group = p.group.clone();
            }
            if asset.props.get(&p.name).is_some_and(|v|!crate::application::schema_migration::kind_matches(p,v)){
                ui.colored_label(egui::Color32::YELLOW,format!("{}: stored type differs from schema. Open Schema Diagnostics.",p.label()));
                continue;
            }
            let mut v = asset
                .get(Some(&schema), &p.name)
                .unwrap_or_else(|| p.default_value());
            let c = ui
                .add_enabled_ui(!p.readonly, |ui| {
                    env.reg.draw_property(ui, p, &mut v, &env_draw)
                })
                .inner;
            if !p.readonly&&matches!(p.kind,ValueKind::Array|ValueKind::Object)&&ui.small_button("Edit Draft…").clicked(){
                complex_dialog::request(ui,crate::application::complex_properties::ComplexRequest::Scriptable{url:url.into(),property:p.name.clone()});
            }
            if p.kind==ValueKind::Asset&&!p.readonly&&ui.small_button("Resource…").clicked(){
                resource_dialog::request(ui,crate::application::resource_picker::ResourceRequest::Scriptable{url:url.into(),property:p.name.clone()});
            }
            let default=p.default_value();
            let reset=!p.readonly&&crate::application::inspector_properties::simple_kind(p)&&v!=default
                &&crate::application::inspector_properties::validate_value(env.ctx,p,&default).is_ok()&&ui.small_button("Reset Default").clicked();
            if reset{v=default;}
            if c||reset {
                if matches!(p.kind,ValueKind::Array|ValueKind::Object){
                    let old=asset.get(Some(&schema),&p.name).unwrap_or_else(||p.default_value());
                    if let Err(e)=crate::application::complex_properties::validate_edit(env.ctx,p,&old,&v){ui.colored_label(egui::Color32::YELLOW,e);continue;}
                }
                if let Value::Asset(Some(id))=&v{
                    if let Err(e)=crate::application::resource_picker::check_asset_assignment(env.ctx,id,p.asset_type.as_deref()){
                        // The DrawEnv borrows ctx fields, so report with UI rather than mutating its console.
                        ui.colored_label(egui::Color32::YELLOW,e);continue;
                    }
                }
                asset.props.insert(p.name.clone(), v);
                changed = true;
                field = p.name.clone();
            }
        }
        if ui.button("Reset editable scalar fields to defaults").on_hover_text("Preserves unknown, protected, complex and incompatible fields").clicked() {
            let original=asset.clone();
            for p in &schema.properties{
                if p.hidden||p.readonly||p.visible_if.is_some()||!crate::application::inspector_properties::simple_kind(p){continue;}
                let Some(old)=original.props.get(&p.name)else{continue};
                let default=p.default_value();
                if !matches!(old,Value::Null)&&crate::application::schema_migration::kind_matches(p,old)
                    &&crate::application::inspector_properties::validate_value(env.ctx,p,&default).is_ok()&&old!=&default{
                    asset.props.insert(p.name.clone(),default);changed=true;
                }
            }
        }
        if changed
            && env
                .ctx
                .save_scriptable_inspector(url, &original_asset, &asset, Some(gesture(("so", url, &field))))
        {
            self.scriptables.insert(url.to_owned(), asset);
            self.scriptables_version = env.ctx.history.version();
        }
    }

    fn prefab_of<'a>(
        &'a mut self,
        ctx: &EditorContext,
        uuid: &str,
    ) -> Option<&'a crate::domain::prefab::PrefabAsset> {
        let version = ctx.history.version();
        let stale = self
            .prefab_resolved
            .get(uuid)
            .is_none_or(|(v, _)| *v != version);
        if stale {
            match ctx.load_prefab(uuid) {
                Ok((_, p)) => {
                    self.prefab_resolved.insert(uuid.to_owned(), (version, p));
                }
                Err(_) => {
                    self.prefab_resolved.remove(uuid);
                    return None;
                }
            }
        }
        self.prefab_resolved.get(uuid).map(|(_, p)| p)
    }

    fn field_overridden(&mut self, ctx: &EditorContext, node: NodeId, field: &PrefabField) -> bool {
        let Some(n) = ctx.scene.node(node).cloned() else {
            return false;
        };
        let Some(link) = n.prefab.clone() else {
            return false;
        };
        let Some(prefab) = self.prefab_of(ctx, &link.asset) else {
            return false;
        };
        let Some(base) = prefab.nodes.iter().find(|p| p.id.0 == link.file_id) else {
            return false;
        };
        ctx.prefab_field_to_instance(node,base,field).map_or(true,|local|crate::domain::prefab::field_is_override(&n,&local,field))
    }

    fn overridden_component_props(
        &mut self,
        ctx: &EditorContext,
        node: NodeId,
        type_id: &str,
        nth: usize,
    ) -> std::collections::BTreeSet<String> {
        let mut out = std::collections::BTreeSet::new();
        let Some(n) = ctx.scene.node(node).cloned() else {
            return out;
        };
        let Some(link) = n.prefab.clone() else {
            return out;
        };
        let Some(prefab) = self.prefab_of(ctx, &link.asset) else {
            return out;
        };
        let Some(base) = prefab
            .nodes
            .iter()
            .find(|p| p.id.0 == link.file_id)
            .cloned()
        else {
            return out;
        };
        let names: Vec<String> = ctx
            .schemas
            .get(type_id)
            .map(|s| s.properties.iter().map(|p| p.name.clone()).collect())
            .unwrap_or_else(|| {
                crate::domain::prefab::nth_component(&n, type_id, nth)
                    .map(|c| c.props.keys().cloned().collect())
                    .unwrap_or_default()
            });
        for name in names {
            let field = PrefabField::ComponentProp {
                type_id: type_id.to_owned(),
                nth,
                name: name.clone(),
            };
            if ctx.prefab_field_to_instance(node,&base,&field).map_or(true,|local|crate::domain::prefab::field_is_override(&n,&local,&field)) {
                out.insert(name);
            }
        }
        out
    }

    /// Unity-style prefab bar: which prefab, how many overrides, Select / Apply / Revert / Unlink.
    fn prefab_bar(&mut self, ui: &mut Ui, env: &mut PanelEnv, root: NodeId) {
        let key = (root.0, env.ctx.history.version());
        let overrides = match self.prefab_overrides {
            Some((k, v)) if k == key => v,
            _ => {
                let v = env.ctx.prefab_overrides(root);
                self.prefab_overrides = Some((key, v));
                v
            }
        };
        let name = env
            .ctx
            .scene
            .node(root)
            .and_then(|n| n.prefab.as_ref())
            .map(|l| {
                env.ctx
                    .asset(&l.asset)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| format!("{} (missing)", l.url))
            })
            .unwrap_or_default();
        // Variants say which prefab they inherit (cached with the override count).
        let base = match &self.prefab_base_cache {
            Some((k, b)) if *k == key => b.clone(),
            _ => {
                let b = env
                    .ctx
                    .scene
                    .node(root)
                    .and_then(|n| n.prefab.as_ref())
                    .and_then(|l| env.ctx.prefab_base(&l.asset))
                    .map(|a| a.name);
                self.prefab_base_cache = Some((key, b.clone()));
                b
            }
        };
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(34, 52, 78))
            .inner_margin(4.0)
            .corner_radius(3.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let title = match &base {
                        Some(b) => format!("Prefab Variant  {name}  (of {b})"),
                        None => format!("Prefab  {name}"),
                    };
                    ui.label(RichText::new(title).color(egui::Color32::from_rgb(140, 190, 255)));
                    match overrides {
                        Some(0) => ui.label(RichText::new("no overrides").small().weak()),
                        Some(n) => {
                            ui.label(RichText::new(format!("{n} override(s)")).small().strong())
                        }
                        None => ui.label(RichText::new("asset missing").small().weak()),
                    };
                });
                ui.horizontal(|ui| {
                    if ui.small_button("Select").clicked()
                        && let Some(l) = env.ctx.scene.node(root).and_then(|n| n.prefab.clone())
                    {
                        let url = env
                            .ctx
                            .asset(&l.asset)
                            .map(|a| a.url.clone())
                            .unwrap_or(l.url);
                        crate::presentation::ping::ping_asset(ui.ctx(), &url);
                    }
                    if ui
                        .add_enabled(
                            overrides.is_some_and(|n| n > 0),
                            egui::Button::new("Apply").small(),
                        )
                        .clicked()
                    {
                        env.ctx.apply_prefab(root);
                    }
                    if ui
                        .add_enabled(
                            overrides.is_some_and(|n| n > 0),
                            egui::Button::new("Revert").small(),
                        )
                        .clicked()
                    {
                        env.ctx.revert_prefab(root);
                    }
                    if ui.small_button("Unlink").clicked() {
                        env.ctx.unlink_prefab(root);
                    }
                });
            });
    }

    fn image_preview(&mut self, ui: &mut Ui, ctx: &EditorContext, url: &str) {
        if !self.textures.contains_key(url)
            && let Some(path) = ctx.assets_repo().absolute_path(url)
            && let Ok(img) = image::open(&path)
        {
            let rgba = img.thumbnail(512, 512).to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let ci = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.textures.insert(
                url.to_owned(),
                ui.ctx().load_texture(url, ci, egui::TextureOptions::LINEAR),
            );
        }
        match self.textures.get(url) {
            Some(t) => {
                let s = t.size_vec2();
                let w = ui.available_width().min(s.x);
                ui.label(RichText::new(format!("{} × {} px (preview)", s.x, s.y)).weak());
                ui.add(
                    egui::Image::new(t).fit_to_exact_size(egui::vec2(w, w * s.y / s.x.max(1.0))),
                );
            }
            None => {
                ui.label(RichText::new("No preview").weak());
            }
        }
    }
}

fn prefab_field_menu(
    resp: egui::Response,
    ctx: &mut EditorContext,
    node: NodeId,
    field: PrefabField,
) {
    resp.context_menu(|ui| {
        if ui.button("Apply property").clicked() {
            ctx.apply_prefab_field(node, field.clone());
            ui.close();
        }
        if ui.button("Revert property").clicked() {
            ctx.revert_prefab_field(node, field.clone());
            ui.close();
        }
    });
}

fn schema(name: &str, kind: ValueKind) -> PropertySchema {
    PropertySchema {
        name: name.into(),
        kind,
        default: None,
        display_name: None,
        tooltip: None,
        min: None,
        max: None,
        step: None,
        slide: false,
        unit: None,
        multiline: false,
        enum_list: Vec::new(),
        asset_type: None,
        element_kind: None,
        readonly: false,
        visible_if: None,
        group: None,
        display_order: 0,
        ui: None,
        object_type: None,
        header: None,
        space: None,
        hidden: false,
        component_type: None,
    }
}

#[cfg(test)]
mod collision_group_input_tests {
    use super::*;
    use crate::application::{messages::MessageRouter, profile::EditorProfile};
    use crate::domain::{ComponentSchema, physics::{CollisionMatrix, ConfiguredPhysicsBackend}};
    use crate::extension::registry::{EditorExtension, ExtensionHost, Registries};
    use crate::infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths};
    use crate::presentation::{core_extension::CoreExtension, drawers::collision_group_hits};
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
    use serde_json::json;

    struct Harness {
        gui: egui::Context,
        ctx: EditorContext,
        reg: Registries,
        panel: InspectorPanel,
        targets: Vec<(NodeId, ComponentId)>,
    }

    impl Harness {
        fn new(class: &str, values: &[i64]) -> Self {
            let paths = ProjectPaths { root: std::env::temp_dir() };
            let mut ctx = EditorContext::new(EditorProfile::default(),
                Box::new(FsSceneRepository { paths: paths.clone() }),
                Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
            let mut reg = Registries::default();
            let mut router = MessageRouter::default();
            CoreExtension.activate(&mut ExtensionHost {
                owner: "core".into(), reg: &mut reg, router: &mut router,
                ctx: &mut ctx, contributed: Vec::new(),
            });
            let builtin: Json = serde_json::from_str(include_str!("../../../data/builtin/package.json")).unwrap();
            let schema: ComponentSchema = serde_json::from_value(builtin["contributions"]["components"]
                .as_array().unwrap().iter().find(|s| s["id"].as_str() == Some(class)).unwrap().clone()).unwrap();
            let defaults = schema.default_props();
            ctx.schemas.register(schema);
            ctx.profile.project.physics_group_names.rename(1, Some("Player")).unwrap();
            ctx.profile.project.physics_group_names.rename(31, Some("Environment")).unwrap();
            let matrix = CollisionMatrix::parse(&json!({"0":1,"1":2,"31":0})).unwrap();
            ctx.physics_backend = Ok(Some(ConfiguredPhysicsBackend::box2d_web(Some(matrix))));
            let mut targets = Vec::new();
            for (index, value) in values.iter().enumerate() {
                let node = ctx.scene.create_node(ctx.scene.root, &format!("Body {index}"), None).unwrap();
                let component = ComponentId(ctx.scene.alloc_id());
                let mut props = defaults.clone();
                props.insert("group".into(), Value::Int(*value));
                ctx.scene.node_mut(node).unwrap().components.push(Component {
                    id: component, type_id: class.into(), enabled: true, props,
                });
                if index == 0 { ctx.selection.select_node(node); } else { ctx.selection.toggle_node(node); }
                targets.push((node, component));
            }
            ctx.history.mark_saved();
            let mut h = Self { gui: egui::Context::default(), ctx, reg,
                panel: InspectorPanel::default(), targets };
            h.frame(vec![]);
            h.frame(vec![]);
            h
        }

        fn frame(&mut self, events: Vec<Event>) {
            collision_group_hits::clear();
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 1400.0))),
                events, focused: true, ..Default::default()
            };
            let (panel, ctx, reg) = (&mut self.panel, &mut self.ctx, &self.reg);
            let mut output = self.gui.run_ui(input, |ui| {
                panel.ui(ui, &mut PanelEnv { ctx, reg, focused: true });
            });
            output.textures_delta.clear();
        }

        fn click(&mut self, key: &str) {
            self.frame(vec![]);
            self.frame(vec![]);
            let pos = collision_group_hits::get(key)
                .unwrap_or_else(|| panic!("Missing visible collision group widget {key}")).center();
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary,
                    pressed, modifiers: Default::default() }]);
            }
            self.frame(vec![]);
        }

        fn choose(&mut self, bit: usize) {
            self.click("combo");
            self.click(&format!("bit:{bit}"));
        }

        fn groups(&self) -> Vec<Value> {
            self.targets.iter().map(|(node, component)| {
                self.ctx.scene.node(*node).unwrap().component_by_id(*component)
                    .unwrap().get("group").unwrap().clone()
            }).collect()
        }

        fn assert_registered_schema_unchanged(&self, class: &str) {
            let property = self.ctx.schemas.get(class).unwrap().property("group").unwrap();
            assert_eq!(property.kind, ValueKind::Int);
            assert!(property.ui.is_none() && property.enum_list.is_empty());
        }
    }

    #[test]
    fn named_group_pointer_multi_edit_is_one_undoable_integer_batch() {
        let mut h = Harness::new("cc.RigidBody2D", &[2147483648, 1]);
        let before = h.groups();
        assert_eq!(before, vec![Value::Int(2147483648), Value::Int(1)]);
        assert!(!h.ctx.history.is_dirty());
        h.choose(1);
        assert_eq!(h.groups(), vec![Value::Int(2), Value::Int(2)]);
        assert_eq!(h.ctx.history.len(), 1);
        assert!(h.ctx.history.is_dirty());
        h.ctx.undo();
        assert_eq!(h.groups(), before);
        assert!(!h.ctx.history.is_dirty());
        assert!(h.ctx.history.can_redo());
        h.ctx.redo();
        assert_eq!(h.groups(), vec![Value::Int(2), Value::Int(2)]);
        assert_eq!(h.ctx.history.len(), 1);
        h.assert_registered_schema_unchanged("cc.RigidBody2D");
    }

    #[test]
    fn named_group_pointer_repairs_imported_collider_without_declaring_matrix_rows() {
        let mut h = Harness::new("cc.CircleCollider2D", &[3]);
        let original_matrix = h.ctx.physics_backend.as_ref().unwrap().as_ref().unwrap()
            .collision_matrix.as_ref().unwrap().authored_settings();
        assert_eq!(h.groups(), vec![Value::Int(3)]);
        h.choose(2);
        assert_eq!(h.groups(), vec![Value::Int(4)]);
        assert_eq!(h.ctx.history.len(), 1);
        assert_eq!(h.ctx.physics_backend.as_ref().unwrap().as_ref().unwrap()
            .collision_matrix.as_ref().unwrap().authored_settings(), original_matrix);
        h.ctx.undo();
        assert_eq!(h.groups(), vec![Value::Int(3)]);
        assert!(!h.ctx.history.is_dirty());
        h.ctx.redo();
        assert_eq!(h.groups(), vec![Value::Int(4)]);
        h.assert_registered_schema_unchanged("cc.CircleCollider2D");
    }

    #[test]
    fn named_group_pointer_same_category_is_noop() {
        let mut h = Harness::new("cc.BoxCollider2D", &[1]);
        let before = h.groups();
        h.choose(0);
        assert_eq!(h.groups(), before);
        assert_eq!(h.ctx.history.len(), 0);
        assert!(!h.ctx.history.is_dirty());
        h.assert_registered_schema_unchanged("cc.BoxCollider2D");
    }

    #[test]
    fn mixed_search_filter_reset_and_fold_are_read_only_until_explicit_apply(){
        let mut h=Harness::new("cc.RigidBody2D",&[2,4]);
        h.panel.property_filter="not-a-field".into();
        h.frame(vec![]);h.frame(vec![]);
        assert!(collision_group_hits::get("combo").is_none());
        assert_eq!(h.groups(),vec![Value::Int(2),Value::Int(4)]);
        h.panel.property_filter="group".into();h.panel.fold_command=Some(false);
        // Egui continues drawing the body while a collapse animation shrinks it.
        // Advance enough frames to assert the settled closed state.
        for _ in 0..40{h.frame(vec![]);}
        assert!(collision_group_hits::get("combo").is_none());
        h.panel.fold_command=Some(true);for _ in 0..40{h.frame(vec![]);}
        let pos=h.gui.data(|d|d.get_temp::<Rect>(egui::Id::new("schema-reset-group"))).unwrap().center();
        h.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{h.frame(vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Default::default()}]);}
        assert_eq!(h.groups(),vec![Value::Int(1),Value::Int(1)]);
        assert_eq!(h.ctx.history.len(),1);
        h.ctx.undo();assert_eq!(h.groups(),vec![Value::Int(2),Value::Int(4)]);
    }
}

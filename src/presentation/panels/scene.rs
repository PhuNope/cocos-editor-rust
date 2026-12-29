//! Scene panel: a 2D view of the scene (the original's 2D mode) with grid, origin axes,
//! pan/zoom, click and box selection, and Move / Rotate / Scale / Rect tools.
//! What each component looks like is up to the registered scene drawers.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::application::camera_bookmarks::{BookmarkEdit, CameraView};
use crate::application::commands::{Batch, Command, NodeField, SetNodeField, SetProperty};
use crate::application::{Selection, UiRequest};
use crate::domain::{Affine2, NodeId, Value, Vec2, Vec3};
use crate::extension::api::{Panel, PanelEnv, SceneDraw};
use crate::presentation::panels::assets::AssetDrag;
use crate::presentation::theme::{self, c32};
use super::physics_gizmos::{self,PhysicsGizmoMode};
use super::physics_edit::PhysicsEdit;
use super::shape_edit::ShapeEdit;
use super::scene_helpers2d::Helpers2D;
use super::scene_snap;
use crate::application::scene_guides::{Guide,GuideAxis,SceneGuides};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Move,
    Rotate,
    Scale,
    Rect,
}

impl Tool {
    const ALL: [(Tool, &'static str, &'static str, egui::Key); 4] = [
        (Tool::Move, "Move", "Move tool (W)", egui::Key::W),
        (Tool::Rotate, "Rotate", "Rotate tool (E)", egui::Key::E),
        (Tool::Scale, "Scale", "Scale tool (R)", egui::Key::R),
        (Tool::Rect, "Rect", "Rect tool (T)", egui::Key::T),
    ];
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Handle {
    Free,
    AxisX,
    AxisY,
    Rotate,
    ScaleX,
    ScaleY,
    ScaleXY,
    Corner(f64, f64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PivotMode {
    #[default]
    Pivot,
    Center,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TransformSpace {
    #[default]
    Global,
    Local,
}

/// Orthonormal 2D gizmo frame. Local X follows the first selected root's
/// transformed X direction; Y is perpendicular (no sheared gizmo).
#[derive(Clone, Copy, Debug)]
struct GizmoAxes {
    x: Vec2,
    y: Vec2,
}

impl GizmoAxes {
    const GLOBAL: Self = Self { x: Vec2::new(1.0, 0.0), y: Vec2::new(0.0, 1.0) };

    fn from_world(world: Affine2) -> Self {
        let x_length = world.a.hypot(world.b);
        let y_length = world.c.hypot(world.d);
        let x = if x_length.is_finite() && x_length > 1e-9 {
            Vec2::new(world.a / x_length, world.b / x_length)
        } else if y_length.is_finite() && y_length > 1e-9 {
            Vec2::new(world.d / y_length, -world.c / y_length)
        } else {
            return Self::GLOBAL;
        };
        Self { x, y: Vec2::new(-x.y, x.x) }
    }

    fn coordinates(self, world: Vec2) -> Vec2 {
        Vec2::new(dot(world, self.x), dot(world, self.y))
    }

    fn world(self, coordinates: Vec2) -> Vec2 {
        Vec2::new(self.x.x * coordinates.x + self.y.x * coordinates.y,
                  self.x.y * coordinates.x + self.y.y * coordinates.y)
    }

    fn screen(self) -> (egui::Vec2, egui::Vec2) {
        (vec2(self.x.x as f32, -self.x.y as f32), vec2(self.y.x as f32, -self.y.y as f32))
    }

    fn constrain(self, handle: Handle, delta: Vec2) -> Vec2 {
        let mut v = self.coordinates(delta);
        match handle {
            Handle::AxisX => v.y = 0.0,
            Handle::AxisY => v.x = 0.0,
            _ => return delta,
        }
        self.world(v)
    }

    fn scale_vector(self, vector: Vec2, factors: Vec2) -> Vec2 {
        let v = self.coordinates(vector);
        self.world(Vec2::new(v.x * factors.x, v.y * factors.y))
    }
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

const VERTEX_SNAP_RADIUS: f32 = 24.0;

struct DragState {
    handle: Handle,
    start_world: Vec2,
    nodes: Vec<(NodeId, Vec3, Vec3, Vec3, Option<(crate::domain::ComponentId, Vec2)>)>,
    pivot_world: Vec2,
    axes: GizmoAxes,
    /// World-space source vertices captured before any gesture command changes the scene.
    vertices: Vec<Vec2>,
    moving_nodes: std::collections::BTreeSet<NodeId>,
    baseline: crate::domain::Scene,
    preview: Option<crate::domain::Scene>,
    epoch:u64,
    history:u64,
    selection:Selection,
    editor_revision:u64,
}
impl DragState{
    fn current(&self,ctx:&crate::application::EditorContext)->bool{
        !ctx.asset_identity_busy()&&ctx.scene_document_epoch()==self.epoch&&ctx.history.version()==self.history
            &&ctx.selection.current()==&self.selection&&ctx.editor_node_state_revision()==self.editor_revision
    }
}
#[derive(Clone,Copy)]
struct GuideDrag{axis:GuideAxis,id:Option<u64>,value:f64}


pub struct ScenePanel {
    pan: egui::Vec2,
    zoom: f32,
    tool: Tool,
    pivot_mode: PivotMode,
    transform_space: TransformSpace,
    drag: Option<DragState>,
    box_select: Option<Pos2>,
    guide_drag: Option<GuideDrag>,
    initialized: bool,
    editor_state_revision: Option<u64>,
    show_grid: bool,
    bookmarks_open: bool,
    selection_layout: super::selection_layout::SelectionLayoutTools,
    bookmark_name: String,
    bookmark_error: Option<String>,
    /// Component types whose gizmos / editor icons are hidden.
    hidden_gizmos: std::collections::BTreeSet<String>,
    physics_gizmos: PhysicsGizmoMode,
    physics_edit: PhysicsEdit,
    shape_edit: ShapeEdit,
    helpers2d: Helpers2D,
    runtime_debugger: Option<crate::presentation::physics_debug_session_owner::SharedPhysicsDebugger>,
    runtime_overlay: bool,
    #[cfg(test)]
    viewport_rect: Option<Rect>,
    #[cfg(test)]
    runtime_drawn: usize,
    #[cfg(test)]
    runtime_menu_rect: Option<Rect>,
    #[cfg(test)]
    runtime_toggle_rect: Option<Rect>,
}

impl Default for ScenePanel {
    fn default() -> Self {
        Self { pan: egui::Vec2::ZERO, zoom: 0.5, tool: Tool::Move, pivot_mode: PivotMode::default(), transform_space: TransformSpace::default(), drag: None, box_select: None, guide_drag:None, initialized: false, editor_state_revision:None, show_grid: true, bookmarks_open: false, selection_layout: Default::default(), bookmark_name: String::new(), bookmark_error: None, hidden_gizmos: Default::default(), physics_gizmos: PhysicsGizmoMode::default(), physics_edit: PhysicsEdit::default(), shape_edit: ShapeEdit::default(), helpers2d: Helpers2D::default(), runtime_debugger: None, runtime_overlay: false,
            #[cfg(test)] viewport_rect:None,
            #[cfg(test)] runtime_drawn: 0,
            #[cfg(test)] runtime_menu_rect: None,
            #[cfg(test)] runtime_toggle_rect: None,
        }
    }
}

impl ScenePanel {
    pub fn with_runtime_debugger(session: Option<crate::presentation::physics_debug_session_owner::SharedPhysicsDebugger>) -> Self {
        Self { runtime_debugger: session, ..Self::default() }
    }
}

/// Screen <-> scene mapping for one frame. Scene y goes up, screen y goes down.
#[derive(Clone, Copy)]
struct View {
    center: Pos2,
    pan: egui::Vec2,
    zoom: f32,
}

impl View {
    fn to_screen(&self, p: Vec2) -> Pos2 {
        pos2(self.center.x + self.pan.x + p.x as f32 * self.zoom, self.center.y + self.pan.y - p.y as f32 * self.zoom)
    }
    fn to_world(&self, s: Pos2) -> Vec2 {
        Vec2::new(((s.x - self.center.x - self.pan.x) / self.zoom) as f64, (-(s.y - self.center.y - self.pan.y) / self.zoom) as f64)
    }
}

impl Panel for ScenePanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        env.ctx.normalize_editor_selection();
        let revision=env.ctx.editor_node_state_revision();
        if self.editor_state_revision.replace(revision).is_some_and(|old|old!=revision){
            self.drag=None;self.box_select=None;self.guide_drag=None;
            self.physics_edit.cancel_authoring_gesture();self.shape_edit.cancel();
            self.selection_layout.invalidate_editor_state();
            egui::DragAndDrop::clear_payload(ui.ctx());
        }
        if self.drag.as_ref().is_some_and(|d|!d.current(env.ctx)||d.baseline!=env.ctx.scene) {self.drag=None;}
        env.ctx.refresh_layout_import_preview();
        let prof = env.ctx.profile.scene.clone();
        if !self.initialized {
            self.show_grid = prof.grid_visible;
            self.initialized = true;
            if env.ctx.scene_document_view().is_none_or(|view| self.restore_camera(view, env).is_err()) {
                if env.ctx.prefab_edit_url().is_some(){
                    self.frame_selection(env,ui.available_rect_before_wrap());
                }else{self.frame_all(env, ui.available_rect_before_wrap());}
            }
        }
        self.toolbar(ui, env);
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        // Snapshot current canvas geometry for integration tests and viewport consumers.
        ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("cocos.scene.canvas.rect"),rect.intersect(ui.clip_rect())));
        #[cfg(test)] {self.viewport_rect=Some(rect);}
        let painter = ui.painter_at(rect);
        let pal = theme::palette(ui);
        if self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging() && let Some(i) = env.ctx.ui_requests.iter().position(|r| *r == UiRequest::FrameSelection) {
            env.ctx.ui_requests.remove(i);
            self.frame_selection(env, rect);
        }
        if self.drag.is_none() && !self.physics_edit.dragging()&&!self.shape_edit.dragging()
            && let Some(i) = env.ctx.ui_requests.iter().position(|r| *r == UiRequest::FrameLayoutImportPreview)
        {
            env.ctx.ui_requests.remove(i);
            if let Some(plan) = env.ctx.layout_import_preview().filter(|p| p.is_current(env.ctx))
                && let Some((zoom, pan)) = super::layout_ghost::frame(plan.changes(), rect)
            {
                self.zoom = zoom;
                self.pan = pan;
            }
        }
        if self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging()&&self.selection_layout.take_frame_request()
            && let Some(plan) = self.selection_layout.current(env.ctx)
        {
            let framed = if plan.bounds().is_empty() {
                super::layout_ghost::frame(plan.changes(), rect)
            } else { super::layout_ghost::frame_bounds(plan.bounds(), rect) };
            if let Some((zoom, pan)) = framed {
                self.zoom = zoom;
                self.pan = pan;
            }
        }
        if self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging()
            &&let Some(frame)=self.helpers2d.take_frame(env.ctx)
            &&let Some((lo,hi))=scene_snap::bounds(&frame.corners(1.)){
            let w=(hi.x-lo.x).max(1.) as f32;let h=(hi.y-lo.y).max(1.) as f32;
            let z=((rect.width()*0.8/w).min(rect.height()*0.8/h)).clamp(prof.min_zoom,prof.max_zoom);
            if z.is_finite()&&z>0.{self.zoom=z;self.pan=vec2(-frame.center.x as f32*z,frame.center.y as f32*z);}
        }
        let view = View { center: rect.center(), pan: self.pan, zoom: self.zoom };

        // Background, grid and origin axes (colours from the profile).
        painter.rect_filled(rect, 0.0, c32(prof.camera_color));
        if self.show_grid {
            self.draw_grid(&painter, rect, &view, c32(prof.grid_color), prof.grid_step);
        }
        let o = view.to_screen(Vec2::new(0.0, 0.0));
        if prof.origin_axis_x_visible {
            painter.line_segment([pos2(rect.left(), o.y), pos2(rect.right(), o.y)], Stroke::new(1.0, Color32::from_rgb(190, 70, 70)));
        }
        if prof.origin_axis_y_visible {
            painter.line_segment([pos2(o.x, rect.top()), pos2(o.x, rect.bottom())], Stroke::new(1.0, Color32::from_rgb(80, 170, 70)));
        }

        // A prefab root is authored content, unlike the scene document shell.
        let order: Vec<NodeId> = env.ctx.scene.descendants(env.ctx.scene.root).into_iter()
            .skip(usize::from(env.ctx.prefab_edit_url().is_none()))
            .filter(|id|env.ctx.editor_node_visible(*id)).collect();
        let to_screen = |p: Vec2| view.to_screen(p);
        let ctx_ref = &*env.ctx;
        let display_scene=self.drag.as_ref().and_then(|d|d.preview.as_ref()).unwrap_or(&ctx_ref.scene);
        let asset_path = |uuid: &str| ctx_ref.asset(uuid).and_then(|a| ctx_ref.assets_repo().absolute_path(&a.url));
        for id in &order {
            let Some(node) = display_scene.node(*id) else { continue };
            let active = display_scene.active_in_hierarchy(*id);
            let selected = env.ctx.selection.is_node_selected(*id);
            let world = Self::authoring_world_affine(display_scene,*id,env.ctx.prefab_edit_url().is_some());
            for comp in node.components.iter().filter(|c| c.enabled) {
                for (_, drawer) in env.reg.scene_drawers.get(&comp.type_id).map(Vec::as_slice).unwrap_or(&[]) {
                    if (drawer.only_when_selected() && !selected) || (!active && !drawer.only_when_selected()) {
                        continue;
                    }
                    if (drawer.only_when_selected() || drawer.editor_only()) && self.hidden_gizmos.contains(&comp.type_id) {
                        continue;
                    }
                    let d = SceneDraw {
                        node,
                        component: comp,
                        schema: env.ctx.schemas.get(&comp.type_id),
                        world,
                        to_screen: &to_screen,
                        zoom: self.zoom,
                        selected,
                        active,
                        asset_path: &asset_path,
                    };
                    drawer.draw(&painter, &d);
                }
            }
        }

        // Read-only additive scene composition, above content but below handles.
        // These outlines never enter active hit testing, selection or builds.
        if !env.ctx.editor_isolated(){self.draw_reference_stages(&painter,rect,&view,env);}
        // Scene-only authoring overlay, above content and below handles.
        physics_gizmos::draw(&painter,display_scene,&env.ctx.schemas,&order,
            |id|env.ctx.selection.is_node_selected(id),self.physics_gizmos,&to_screen,self.zoom);
        #[cfg(test)]
        { self.runtime_drawn = 0; }
        if self.runtime_overlay {
            if let Some(session) = &self.runtime_debugger {
                let session = session.borrow();
                let access = session.scene_access(env.ctx);
                let _drawn = if access.permits_geometry() {
                    super::physics_debugger::draw_scene_runtime_overlay(&painter, rect,
                        session.model(), view.center + view.pan, f64::from(view.zoom))
                } else {
                    painter.text(rect.left_top() + egui::vec2(8., 8.), egui::Align2::LEFT_TOP,
                        access.label(), egui::FontId::proportional(11.), egui::Color32::from_rgb(240, 190, 80));
                    0
                };
                #[cfg(test)]
                { self.runtime_drawn = _drawn; }
            }
        }

        // Read-only import ghost: the normal authored nodes are still drawn
        // and picked at their original transforms.
        if let Some(plan) = env.ctx.layout_import_preview().filter(|p| p.is_current(env.ctx)) {
            super::layout_ghost::draw(&painter, rect, view.center + view.pan, view.zoom, plan.changes());
        }

        if let Some(plan) = self.selection_layout.current(env.ctx) {
            super::layout_ghost::draw_bounds(&painter, rect, view.center + view.pan, view.zoom, plan.bounds());
            super::layout_ghost::draw_named(&painter, rect, view.center + view.pan, view.zoom,
                plan.changes(), "Selection preview", "proposed");
        }

        // Selection outlines and the transform gizmo.
        let roots = Self::transform_roots(env);
        for id in env.ctx.selection.nodes().iter().filter(|id|env.ctx.editor_can_select(**id)) {
            if let Some(c)=Self::world_corners_in(display_scene,*id,self.zoom,env.ctx.prefab_edit_url().is_some()){
                painter.add(egui::Shape::closed_line(c.map(|p|view.to_screen(p)).to_vec(),Stroke::new(1.5,pal.focus)));
            }
        }
        self.draw_selection_overlay(&painter,env,display_scene,&roots,&view);
        // Hold the gesture origin during rotation/scale instead of recomputing
        // it from changing axis-aligned bounds.
        let origin=self.drag.as_ref().map(|d|{
            if matches!(d.handle,Handle::Free|Handle::AxisX|Handle::AxisY){
                if let Some((id,..))=d.nodes.first(){
                    let before=Self::stage_world_affine(env,*id).apply(Vec2::default());
                    let after=Self::authoring_world_affine(display_scene,*id,env.ctx.prefab_edit_url().is_some()).apply(Vec2::default());
                    return Vec2::new(d.pivot_world.x+after.x-before.x,d.pivot_world.y+after.y-before.y);
                }
            }
            d.pivot_world
        }).or_else(||self.selection_origin(env,&roots));
        let gizmo_at = origin.filter(|_| !roots.is_empty()).map(|p| view.to_screen(p));
        if !self.physics_edit.enabled && !self.shape_edit.enabled {
            if let Some(g) = gizmo_at { self.draw_gizmo(&painter, g, env, roots[0], &view); }
        }
        self.physics_edit.paint(&painter,&env.ctx,&to_screen);
        self.shape_edit.paint(&painter,&env.ctx,&to_screen);
        self.helpers2d.paint(&painter,&env.ctx,display_scene,&to_screen);
        self.draw_guides(&painter,rect,&view,env.ctx.scene_guides());

        self.handle_input(ui, &resp, rect, &view, env, gizmo_at, &order);

        // Asset drops: an image becomes a Sprite node at the drop point; scripts attach.
        if !self.shape_edit.enabled && let Some(p) = crate::presentation::dnd::released::<AssetDrag>(&resp)
            && let Some(pos) = ui.ctx().pointer_interact_pos()
            && !Self::in_ruler(rect,pos,env.ctx.scene_guides())
            && self.guide_drag.is_none()&&self.drag.is_none()
        {
            if env.ctx.asset(&p.0).is_some_and(|a| a.asset_type == "script") {
                // A script on a node adds its component; on empty space it makes a new node.
                let hit = self.pick(env, &order, pos, &view);
                env.ctx.drop_script(&p.0, hit);
            } else {
                self.drop_asset(env, &p.0, view.to_world(pos));
            }
        }

        if let Ok(view) = self.camera_view() { env.ctx.set_scene_document_view(view); }
        // Overlay text: zoom and design size.
        let info = format!("{:.0}%   {}×{}", self.zoom * 100.0, env.ctx.profile.project.design_width, env.ctx.profile.project.design_height);
        painter.text(rect.right_bottom() - vec2(8.0, 6.0), Align2::RIGHT_BOTTOM, info, FontId::monospace(11.0), pal.text_weak);
        if env.ctx.scene.len() <= 1 && env.ctx.prefab_edit_url().is_none() {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Empty scene — right-click in the Hierarchy to create nodes", FontId::proportional(13.0), pal.text_weak);
        }
    }
}

impl ScenePanel {
    fn draw_reference_stages(&self,painter:&egui::Painter,rect:Rect,view:&View,env:&PanelEnv){
        let stages=env.ctx.reference_scene_stages();
        if stages.is_empty(){return;}
        let color=Color32::from_rgb(102,181,199);
        for (index,(owner,scene)) in stages.iter().enumerate(){
            painter.text(rect.left_top()+vec2(8.,8.+index as f32*15.),Align2::LEFT_TOP,
                format!("REF {} · {} (read-only)",owner.0,scene.name),FontId::proportional(11.),color);
            // Keep reference display bounded. No scene drawer or hit callbacks
            // run on foreign local IDs. Only authored transforms/rectangles.
            for node in scene.nodes().filter(|n|n.id!=scene.root).take(1024){
                if !scene.active_in_hierarchy(node.id){continue;}
                let Some(corners)=Self::world_corners_in(scene,node.id,self.zoom,false) else{continue};
                let corners=corners.map(|p|view.to_screen(p));
                if corners.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()){continue;}
                let bounds=Rect::from_points(&corners);
                if !rect.intersects(bounds){continue;}
                painter.add(egui::Shape::closed_line(corners.to_vec(),Stroke::new(1.,color.gamma_multiply(0.65))));
                let label=format!("{}: {}",owner.0,node.name);
                painter.text(bounds.min,Align2::LEFT_BOTTOM,label,FontId::proportional(10.),color);
            }
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.horizontal_wrapped(|ui| {
            for (t, icon, tip, _) in Tool::ALL {
                if ui.add_enabled(self.drag.is_none(), egui::Button::selectable(self.tool == t, icon)).on_hover_text(tip).clicked() {
                    self.tool = t;
                }
            }
            ui.separator();
            ui.label(egui::RichText::new("2D").strong());
            ui.add_enabled_ui(self.drag.is_none() && self.tool != Tool::Rect, |ui| {
                ui.selectable_value(&mut self.pivot_mode, PivotMode::Pivot, "Pivot")
                    .on_hover_text("Use the first selected root's transform origin");
                ui.selectable_value(&mut self.pivot_mode, PivotMode::Center, "Center")
                    .on_hover_text("Use the center of the selection's world bounds");
            });
            ui.add_enabled_ui(self.drag.is_none() && self.tool != Tool::Rect, |ui| {
                ui.selectable_value(&mut self.transform_space, TransformSpace::Global, "Global")
                    .on_hover_text("Use scene/world X and Y axes");
                ui.selectable_value(&mut self.transform_space, TransformSpace::Local, "Local")
                    .on_hover_text("Use the first selected root's orientation");
            });
            ui.checkbox(&mut self.show_grid, "Grid");
            ui.add_enabled_ui(self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging(),|ui|{
                ui.menu_button("Snap / Guides",|ui|Self::guide_menu(ui,env.ctx.scene_guides_mut()));
            });
            let was_physics=self.physics_edit.enabled;
            self.physics_edit.toolbar(ui,&env.ctx,self.drag.is_some()||self.box_select.is_some()||self.shape_edit.dragging());
            if !was_physics&&self.physics_edit.enabled{self.shape_edit.enabled=false;self.shape_edit.cancel();}
            let was_shape=self.shape_edit.enabled;
            self.shape_edit.toolbar(ui,env.ctx,self.drag.is_some()||self.box_select.is_some()||self.guide_drag.is_some()||self.physics_edit.dragging());
            if !was_shape&&self.shape_edit.enabled{self.physics_edit.enabled=false;self.physics_edit.cancel_authoring_gesture();}
            self.helpers2d.toolbar(ui,env.ctx,self.drag.is_some()||self.box_select.is_some()||self.guide_drag.is_some()||self.physics_edit.dragging()||self.shape_edit.dragging());

            if self.tool == Tool::Move {
                ui.label(egui::RichText::new("V: vertex snap").small().weak())
                    .on_hover_text("Hold V while moving to snap a vertex to another node");
            }
            #[cfg(test)]
            { self.runtime_toggle_rect = None; }
            let _gizmos = ui.menu_button("Gizmos", |ui| {
                if self.runtime_debugger.is_some() {
                    let _toggle = ui.checkbox(&mut self.runtime_overlay, "Runtime physics overlay")
                        .on_hover_text("Only associated matching authored snapshots render here. External runtimes and compiled fixtures remain in Physics Debugger. Shares layer filters.");
                    #[cfg(test)]
                    { self.runtime_toggle_rect = Some(_toggle.rect); }
                    ui.separator();
                }
                ui.label("Physics authoring overlays");
                for mode in [PhysicsGizmoMode::Off,PhysicsGizmoMode::Selected,PhysicsGizmoMode::All] {
                    ui.selectable_value(&mut self.physics_gizmos,mode,mode.label());
                }
                ui.separator();
                ui.label(egui::RichText::new("Show gizmos and icons for").small().weak());
                let types: Vec<String> = env
                    .reg
                    .scene_drawers
                    .iter()
                    .filter(|(_, ds)| ds.iter().any(|(_, d)| d.only_when_selected() || d.editor_only()))
                    .map(|(t, _)| t.clone())
                    .collect();
                for t in types {
                    let mut on = !self.hidden_gizmos.contains(&t);
                    if ui.checkbox(&mut on, t.trim_start_matches("cc.")).changed() {
                        if on {
                            self.hidden_gizmos.remove(&t);
                        } else {
                            self.hidden_gizmos.insert(t);
                        }
                    }
                }
            });
            #[cfg(test)]
            { self.runtime_menu_rect = Some(_gizmos.response.rect); }
            ui.separator();
            if ui.add_enabled(self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging(),egui::Button::new("Frame")).on_hover_text("Frame selected (Alt+Shift+F)").clicked() {
                env.ctx.ui_requests.push(UiRequest::FrameSelection);
            }
            if ui.add_enabled(self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging(),egui::Button::new("1:1")).on_hover_text("Reset zoom").clicked() {
                self.zoom = 1.0;
            }
            self.selection_layout.toggle(ui);
            super::node_authoring::toolbar(ui,env.ctx,false);
            if ui.selectable_label(self.bookmarks_open, "Bookmarks").on_hover_text("Save or restore named project camera views").clicked() {
                self.bookmarks_open = !self.bookmarks_open;
                self.bookmark_error = None;
            }
        });
        if self.bookmarks_open {
            ui.add_enabled_ui(self.drag.is_none() && self.box_select.is_none() && !self.physics_edit.dragging()&&!self.shape_edit.dragging(), |ui| {
                self.bookmark_panel(ui, env);
            });
        }
        self.selection_layout.ui(ui, env.ctx,
            self.drag.is_some() || self.box_select.is_some() || self.physics_edit.dragging() || self.shape_edit.dragging(), env.focused);
        if self.drag.is_none() && env.focused && !ui.ctx().egui_wants_keyboard_input() {
            for (t, _, _, key) in Tool::ALL {
                if ui.input(|i| i.key_pressed(key) && i.modifiers.is_none()) {
                    self.tool = t;
                }
            }
        }
    }

    fn camera_view(&self) -> Result<CameraView, String> {
        CameraView::from_pan(Vec2::new(f64::from(self.pan.x), f64::from(self.pan.y)), self.zoom)
    }

    fn restore_camera(&mut self, view: CameraView, env: &PanelEnv) -> Result<(), String> {
        let profile = &env.ctx.profile.scene;
        let (pan, zoom) = view.to_pan(profile.min_zoom, profile.max_zoom)?;
        self.pan = vec2(pan.x as f32, pan.y as f32);
        self.zoom = zoom;
        Ok(())
    }

    fn bookmark_panel(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.bookmark_name)
                .hint_text("Bookmark name").desired_width(140.0));
            if ui.button("Save new").clicked() {
                let result = self.camera_view().and_then(|view| env.ctx.edit_camera_bookmark(
                    BookmarkEdit::Add { name: self.bookmark_name.clone(), view }
                ));
                if result.is_ok() {
                    self.bookmark_name.clear();
                }
                self.bookmark_error = result.err();
            }
        });
        let bookmarks = env.ctx.camera_bookmarks().to_vec();
        if bookmarks.is_empty() {
            ui.label(egui::RichText::new("No camera bookmarks in this project").small().weak());
        }
        egui::ScrollArea::vertical().id_salt("scene-camera-bookmarks").max_height(140.0)
            .auto_shrink([false, true]).show(ui, |ui| {
                for bookmark in bookmarks {
                    ui.push_id(&bookmark.name, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(bookmark.name.as_str()).on_hover_text("Restore camera view").clicked() {
                                self.bookmark_error = self.restore_camera(bookmark.view, env).err();
                            }
                            ui.label(egui::RichText::new(format!("{:.0}%", bookmark.view.zoom * 100.0)).small().weak());
                            if ui.button("Update").on_hover_text("Replace this bookmark with the current view").clicked() {
                                self.bookmark_error = self.camera_view().and_then(|view| env.ctx.edit_camera_bookmark(
                                    BookmarkEdit::Update { name: bookmark.name.clone(), view }
                                )).err();
                            }
                            if ui.button("Delete").on_hover_text("Remove this bookmark from the project").clicked() {
                                self.bookmark_error = env.ctx.edit_camera_bookmark(
                                    BookmarkEdit::Remove { name: bookmark.name.clone() }
                                ).err();
                            }
                        });
                    });
                }
            });
        if let Some(error) = &self.bookmark_error {
            ui.colored_label(theme::palette(ui).error, error);
        }
        ui.separator();
    }

    fn guide_menu(ui:&mut Ui,guides:&mut SceneGuides){
        ui.checkbox(&mut guides.rulers,"Show rulers");
        ui.checkbox(&mut guides.visible,"Show guides");
        ui.separator();
        ui.checkbox(&mut guides.grid_snap,"Grid snap (Ctrl temporary)");
        ui.checkbox(&mut guides.vertex_snap,"Vertex snap (V temporary)");
        ui.checkbox(&mut guides.edge_snap,"Edge snap");
        ui.checkbox(&mut guides.guide_snap,"Guide snap");
        ui.checkbox(&mut guides.smart_snap,"Smart bounds / center");
        ui.horizontal(|ui|{ui.label("Snap radius");ui.add(egui::DragValue::new(&mut guides.radius).range(2.0..=40.0).suffix(" pt"));});
        ui.weak("Pull from a ruler; Alt+drag a guide. Drop outside to remove.");
        ui.horizontal(|ui|{
            if ui.small_button("+ Vertical").clicked(){guides.add(GuideAxis::X,0.);}
            if ui.small_button("+ Horizontal").clicked(){guides.add(GuideAxis::Y,0.);}
            if ui.small_button("Clear guides").clicked(){guides.clear();}
        });
        let lines=guides.lines().to_vec();
        egui::ScrollArea::vertical().max_height(170.).show(ui,|ui|{
            for guide in lines{
                ui.push_id(guide.id,|ui|ui.horizontal(|ui|{
                    ui.label(guide.axis.label());
                    let mut value=guide.value;
                    if ui.add(egui::DragValue::new(&mut value).range(-1.0e9..=1.0e9).speed(0.5)).changed(){guides.move_to(guide.id,value);}
                    if ui.small_button("Delete").clicked(){guides.remove(guide.id);}
                }));
            }
        });
    }

    const RULER:f32=25.;
    fn in_ruler(rect:Rect,pos:Pos2,guides:&SceneGuides)->bool{
        guides.rulers&&rect.contains(pos)&&(pos.x<rect.left()+Self::RULER||pos.y<rect.top()+Self::RULER)
    }
    fn guide_coordinate(axis:GuideAxis,pos:Pos2,view:&View)->f64{
        let world=view.to_world(pos);match axis{GuideAxis::X=>world.x,GuideAxis::Y=>world.y}
    }
    fn guide_at(guides:&SceneGuides,pos:Pos2,view:&View)->Option<Guide>{
        if !guides.visible{return None}
        guides.lines().iter().copied().filter_map(|g|{
            let distance=((Self::guide_coordinate(g.axis,pos,view)-g.value)*f64::from(view.zoom)).abs();
            (distance<=6.0).then_some((g,distance))
        }).min_by(|a,b|a.1.total_cmp(&b.1)).map(|p|p.0)
    }
    fn guide_input(&mut self,ui:&Ui,resp:&egui::Response,rect:Rect,view:&View,env:&mut PanelEnv)->bool{
        let Some(mp)=ui.ctx().pointer_interact_pos().or_else(||ui.input(|i|i.pointer.latest_pos()))else{
            if self.guide_drag.is_some(){self.guide_drag=None;return true;}return false;
        };
        if resp.drag_started_by(egui::PointerButton::Primary)&&!env.ctx.asset_identity_busy(){
            let start=ui.input(|i|i.pointer.press_origin()).unwrap_or(mp);
            let guides=env.ctx.scene_guides();
            let alt=ui.input(|i|i.modifiers.alt);
            let existing=if alt{Self::guide_at(guides,start,view)}else{None};
            if let Some(g)=existing{
                self.guide_drag=Some(GuideDrag{axis:g.axis,id:Some(g.id),value:g.value});
            }else if Self::in_ruler(rect,start,guides){
                // Top ruler pulls a horizontal line; left pulls a vertical line.
                if start.y<rect.top()+Self::RULER&&start.x>=rect.left()+Self::RULER{
                    self.guide_drag=Some(GuideDrag{axis:GuideAxis::Y,id:None,value:Self::guide_coordinate(GuideAxis::Y,mp,view)});
                }else if start.x<rect.left()+Self::RULER&&start.y>=rect.top()+Self::RULER{
                    self.guide_drag=Some(GuideDrag{axis:GuideAxis::X,id:None,value:Self::guide_coordinate(GuideAxis::X,mp,view)});
                }
            }
        }
        if let Some(mut d)=self.guide_drag.take(){
            d.value=Self::guide_coordinate(d.axis,mp,view);
            if resp.drag_stopped_by(egui::PointerButton::Primary){
                let inside=rect.contains(mp)&&!Self::in_ruler(rect,mp,env.ctx.scene_guides());
                if !env.ctx.asset_identity_busy(){
                    let g=env.ctx.scene_guides_mut();
                    match (d.id,inside){(Some(id),true)=>{g.move_to(id,d.value);},(Some(id),false)=>{g.remove(id);},(None,true)=>{g.add(d.axis,d.value);},(None,false)=>{}}
                }
            }else if ui.input(|i|i.pointer.primary_down()){self.guide_drag=Some(d);ui.ctx().request_repaint();}
            return true;
        }
        let press=ui.input(|i|i.pointer.press_origin()).unwrap_or(mp);
        // No selection or asset placement through a ruler strip.
        Self::in_ruler(rect,press,env.ctx.scene_guides())&&(resp.clicked()||resp.dragged_by(egui::PointerButton::Primary)||ui.input(|i|i.pointer.primary_down()))
    }

    fn draw_guides(&self,painter:&egui::Painter,rect:Rect,view:&View,guides:&SceneGuides){
        let line_color=Color32::from_rgb(90,200,218);
        let draw_line=|axis:GuideAxis,value:f64,active:bool|{
            let stroke=Stroke::new(if active{2.}else{1.},line_color.gamma_multiply(if active{1.}else{0.68}));
            let p=view.to_screen(match axis{GuideAxis::X=>Vec2::new(value,0.),GuideAxis::Y=>Vec2::new(0.,value)});
            match axis{
                GuideAxis::X if p.x.is_finite()&&p.x>=rect.left()&&p.x<=rect.right()=>{
                    painter.line_segment([pos2(p.x,rect.top()),pos2(p.x,rect.bottom())],stroke);
                    painter.text(pos2(p.x+3.,rect.top()+Self::RULER+3.),Align2::LEFT_TOP,format!("X {value:.2}"),FontId::monospace(10.),line_color);
                }
                GuideAxis::Y if p.y.is_finite()&&p.y>=rect.top()&&p.y<=rect.bottom()=>{
                    painter.line_segment([pos2(rect.left(),p.y),pos2(rect.right(),p.y)],stroke);
                    painter.text(pos2(rect.left()+Self::RULER+3.,p.y-2.),Align2::LEFT_BOTTOM,format!("Y {value:.2}"),FontId::monospace(10.),line_color);
                }
                _=>{}
            }
        };
        if guides.visible{
            for g in guides.lines(){if self.guide_drag.is_none_or(|d|d.id!=Some(g.id)){draw_line(g.axis,g.value,false);}}
        }
        if let Some(d)=self.guide_drag{draw_line(d.axis,d.value,true);}
        if !guides.rulers||rect.width()<Self::RULER*2.||rect.height()<Self::RULER*2.{return}
        let top=Rect::from_min_max(rect.min,pos2(rect.right(),rect.top()+Self::RULER));
        let left=Rect::from_min_max(rect.min,pos2(rect.left()+Self::RULER,rect.bottom()));
        painter.rect_filled(top,0.,Color32::from_rgb(32,42,56));painter.rect_filled(left,0.,Color32::from_rgb(32,42,56));
        let Some(step)=ruler_step(view.zoom)else{return};
        let tl=view.to_world(rect.left_top());let br=view.to_world(rect.right_bottom());
        let color=Color32::from_rgb(162,181,202);
        for (axis,lo,hi) in [(GuideAxis::X,tl.x,br.x),(GuideAxis::Y,br.y,tl.y)]{
            let mut tick=(lo/step).ceil()*step;
            for _ in 0..1024{
                if !tick.is_finite()||tick>hi{break}
                let p=view.to_screen(match axis{GuideAxis::X=>Vec2::new(tick,0.),GuideAxis::Y=>Vec2::new(0.,tick)});
                match axis{
                    GuideAxis::X if p.x>left.right()+3.=>{
                        painter.line_segment([pos2(p.x,top.bottom()-7.),pos2(p.x,top.bottom())],Stroke::new(1.,color));
                        painter.text(pos2(p.x+2.,top.top()+2.),Align2::LEFT_TOP,format_tick(tick),FontId::monospace(10.),color);
                    }
                    GuideAxis::Y if p.y>top.bottom()+3.=>{
                        painter.line_segment([pos2(left.right()-6.,p.y),pos2(left.right(),p.y)],Stroke::new(1.,color));
                        painter.with_clip_rect(left).text(pos2(left.right()-7.,p.y),Align2::RIGHT_CENTER,format_tick(tick),FontId::monospace(9.),color);
                    }
                    _=>{}
                }
                tick+=step;
            }
        }
        painter.text(rect.left_top()+vec2(4.,4.),Align2::LEFT_TOP,"XY",FontId::monospace(11.),color);
    }

    fn draw_selection_overlay(&self,painter:&egui::Painter,env:&PanelEnv,scene:&crate::domain::Scene,roots:&[NodeId],view:&View){
        if roots.is_empty(){return}
        let prefab=env.ctx.prefab_edit_url().is_some();
        let mut points=vec![];
        for root in roots{
            let before=points.len();
            for id in scene.descendants(*root){
                if env.ctx.editor_node_visible(id)&&scene.active_in_hierarchy(id)&&scene.node(id).is_some_and(|n|n.component("cc.UITransform").is_some()){
                    if let Some(c)=Self::world_corners_in(scene,id,self.zoom,prefab){points.extend(c);}
                }
            }
            if points.len()==before{points.push(Self::authoring_world_affine(scene,*root,prefab).apply(Vec2::default()));}
        }
        let Some((lo,hi))=scene_snap::bounds(&points)else{return};
        let color=Color32::from_rgb(105,196,252);
        let bounds=Rect::from_two_pos(view.to_screen(lo),view.to_screen(hi));
        if bounds.min.x.is_finite()&&bounds.min.y.is_finite()&&bounds.max.x.is_finite()&&bounds.max.y.is_finite(){
            painter.rect_stroke(bounds,0.,Stroke::new(1.,color.gamma_multiply(0.65)),egui::StrokeKind::Inside);
            painter.text(bounds.center_bottom()+vec2(0.,5.),Align2::CENTER_TOP,format!("{:.2} × {:.2}",hi.x-lo.x,hi.y-lo.y),FontId::monospace(11.),color);
        }
        let pivot=Self::authoring_world_affine(scene,roots[0],prefab).apply(Vec2::default());
        let p=view.to_screen(pivot);
        if p.x.is_finite()&&p.y.is_finite(){painter.circle_stroke(p,4.,Stroke::new(1.,color));}
    }

    fn snap_pointer(&self,ui:&Ui,rect:Rect,view:&View,env:&PanelEnv,order:&[NodeId],d:&DragState,mp:Pos2)->(Vec2,bool){
        let settings=env.ctx.scene_guides();
        let ctrl=ui.input(|i|i.modifiers.ctrl);
        let mut now=view.to_world(mp);
        let move_handle=matches!(d.handle,Handle::Free|Handle::AxisX|Handle::AxisY);
        if !move_handle{return (now,ctrl||settings.grid_snap)}
        let v=ui.input(|i|i.key_down(egui::Key::V));
        let delta=d.axes.constrain(d.handle,Vec2::new(now.x-d.start_world.x,now.y-d.start_world.y));
        let direction=match d.handle{Handle::AxisX=>Some(d.axes.x),Handle::AxisY=>Some(d.axes.y),_=>None};
        let radius=f64::from(if settings.radius.is_finite(){settings.radius.clamp(2.,40.)}else{12.})/f64::from(view.zoom);
        let color=theme::palette(ui).focus;let painter=ui.painter().with_clip_rect(rect);
        if v||settings.vertex_snap{
            if let Some(hit)=self.nearest_vertex(env,d,view,order,delta){
                now=Vec2::new(now.x+hit.correction.x,now.y+hit.correction.y);
                painter.circle_stroke(view.to_screen(hit.target),7.,Stroke::new(2.,color));
                painter.circle_filled(view.to_screen(hit.snapped),3.,color);
                return (now,false);
            }
            if v{return (now,false);}
        }
        if d.vertices.len()>4096{return (now,ctrl||settings.grid_snap);}
        let mut targets:Vec<[Vec2;4]>=if settings.smart_snap||settings.edge_snap{
            order.iter().copied().filter(|id|!d.moving_nodes.contains(id)&&env.ctx.editor_node_visible(*id)&&env.ctx.scene.active_in_hierarchy(*id))
                .filter(|id|env.ctx.scene.node(*id).is_some_and(|n|n.component("cc.UITransform").is_some()))
                .filter_map(|id|self.world_corners(env,id)).take(1025).collect()
        }else{vec![]};
        if targets.len()>1024{targets.clear();}

        let Some((source_lo,source_hi))=scene_snap::bounds(&d.vertices)else{return (now,ctrl||settings.grid_snap)};
        let source_bounds=[source_lo,source_hi];
        let mut candidates=vec![];
        if settings.visible&&settings.guide_snap{
            for guide in settings.lines(){scene_snap::add_guide_candidates(&mut candidates,&source_bounds,guide.axis,guide.value,delta,direction,radius);}
        }
        if settings.smart_snap{
            for target in &targets{scene_snap::add_bounds_candidates(&mut candidates,&source_bounds,target,delta,direction,radius);}
        }
        let aligned=scene_snap::choose_alignment(&candidates,direction,radius);
        let edge=if settings.edge_snap&&d.vertices.len()<=1024{scene_snap::nearest_edge(&d.vertices,&targets,delta,direction,radius)}else{None};
        if let Some(hit)=edge.filter(|hit|aligned.as_ref().is_none_or(|a|scene_snap::length(hit.correction)<scene_snap::length(a.correction))){
            painter.line_segment([view.to_screen(hit.a),view.to_screen(hit.b)],Stroke::new(2.,color));
            painter.circle_filled(view.to_screen(hit.snapped),3.,color);
            return (Vec2::new(now.x+hit.correction.x,now.y+hit.correction.y),false);
        }
        if let Some(hit)=aligned{
            for line in hit.lines{
                let p=view.to_screen(match line.axis{GuideAxis::X=>Vec2::new(line.value,0.),GuideAxis::Y=>Vec2::new(0.,line.value)});
                match line.axis{
                    GuideAxis::X=>{painter.line_segment([pos2(p.x,rect.top()),pos2(p.x,rect.bottom())],Stroke::new(2.,color));}
                    GuideAxis::Y=>{painter.line_segment([pos2(rect.left(),p.y),pos2(rect.right(),p.y)],Stroke::new(2.,color));}
                }
            }
            return (Vec2::new(now.x+hit.correction.x,now.y+hit.correction.y),false);
        }
        (now,ctrl||settings.grid_snap)
    }

    fn draw_grid(&self, painter: &egui::Painter, rect: Rect, view: &View, color: Color32, base: f32) {
        // Keep lines 8..80 px apart by switching between 1-5-10 multiples.
        if !base.is_finite()||base<=0.||!self.zoom.is_finite()||self.zoom<=0.{return;}
        let mut step = base;
        while step * self.zoom < 8.0 {
            step *= 5.0;
        }
        while step * self.zoom > 80.0 {
            step /= 5.0;
        }
        let tl = view.to_world(rect.left_top());
        let br = view.to_world(rect.right_bottom());
        let minor = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22);
        let major = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 55);
        let s = step as f64;
        let mut x = (tl.x / s).floor() * s;
        for _ in 0..2048 {
            if x>br.x||!x.is_finite(){break;}
            let sx = view.to_screen(Vec2::new(x, 0.0)).x;
            let c = if ((x / s).round() as i64) % 5 == 0 { major } else { minor };
            painter.line_segment([pos2(sx, rect.top()), pos2(sx, rect.bottom())], Stroke::new(1.0, c));
            x += s;
        }
        let mut y = (br.y / s).floor() * s;
        for _ in 0..2048 {
            if y>tl.y||!y.is_finite(){break;}
            let sy = view.to_screen(Vec2::new(0.0, y)).y;
            let c = if ((y / s).round() as i64) % 5 == 0 { major } else { minor };
            painter.line_segment([pos2(rect.left(), sy), pos2(rect.right(), sy)], Stroke::new(1.0, c));
            y += s;
        }
    }

    /// Screen corners of a node: its UITransform box, or a small square for bare nodes.
    fn node_corners(&self, env: &PanelEnv, id: NodeId, view: &View) -> Option<[Pos2; 4]> {
        self.world_corners(env, id).map(|corners| corners.map(|p| view.to_screen(p)))
    }

    fn world_corners(&self, env: &PanelEnv, id: NodeId) -> Option<[Vec2; 4]> {
        Self::world_corners_in(&env.ctx.scene,id,self.zoom,env.ctx.prefab_edit_url().is_some())
    }

    fn world_corners_in(scene:&crate::domain::Scene,id:NodeId,zoom:f32,prefab:bool)->Option<[Vec2;4]>{
        let node = scene.node(id)?;
        let world = Self::authoring_world_affine(scene,id,prefab);
        let ut = node.component("cc.UITransform");
        let (size, anchor) = match ut {
            Some(c) => (
                c.get("contentSize").and_then(Value::as_vec2).unwrap_or(Vec2::new(100.0, 100.0)),
                c.get("anchorPoint").and_then(Value::as_vec2).unwrap_or(Vec2::new(0.5, 0.5)),
            ),
            None => {
                let s = 16.0 / zoom as f64;
                (Vec2::new(s, s), Vec2::new(0.5, 0.5))
            }
        };
        let x0 = -anchor.x * size.x;
        let y0 = -anchor.y * size.y;
        let pts = [Vec2::new(x0, y0), Vec2::new(x0 + size.x, y0), Vec2::new(x0 + size.x, y0 + size.y), Vec2::new(x0, y0 + size.y)];
        Some(pts.map(|p| world.apply(p)))
    }

    fn authoring_world_affine(scene:&crate::domain::Scene,id:NodeId,prefab:bool)->Affine2{
        let world=scene.world_affine(id);
        if prefab {
            if let Some(root)=scene.node(scene.root){return root.local_affine().mul(&world);}
        }
        world
    }

    fn stage_world_affine(env:&PanelEnv,id:NodeId)->Affine2{
        Self::authoring_world_affine(&env.ctx.scene,id,env.ctx.prefab_edit_url().is_some())
    }

    // The prefab root is transformable but still cannot be deleted/reparented.
    // Keep the general selected_roots contract for destructive commands.
    fn transform_roots(env:&PanelEnv)->Vec<NodeId>{
        let ids=if env.ctx.prefab_edit_url().is_some()&&env.ctx.selection.is_node_selected(env.ctx.scene.root){
            vec![env.ctx.scene.root]
        }else{env.ctx.selected_roots()};
        if ids.iter().any(|id|!env.ctx.editor_can_select(*id)||env.ctx.editor_subtree_locked(*id)){return Vec::new();}
        ids
    }

    /// Bounds include active UITransform descendants; a root without geometry
    /// contributes its transform origin instead.
    fn selection_origin(&self, env: &PanelEnv, roots: &[NodeId]) -> Option<Vec2> {
        let first = *roots.first()?;
        let pivot = Self::stage_world_affine(env,first).apply(Vec2::new(0.0, 0.0));
        if self.pivot_mode == PivotMode::Pivot || self.tool == Tool::Rect {
            return Some(pivot);
        }
        let mut points = Vec::new();
        for root in roots {
            let before = points.len();
            for id in env.ctx.scene.descendants(*root) {
                if env.ctx.editor_node_visible(id)&&env.ctx.scene.active_in_hierarchy(id)
                    && env.ctx.scene.node(id).is_some_and(|n| n.component("cc.UITransform").is_some())
                    && let Some(corners) = self.world_corners(env, id)
                {
                    points.extend(corners);
                }
            }
            if points.len() == before {
                points.push(Self::stage_world_affine(env,*root).apply(Vec2::new(0.0, 0.0)));
            }
        }
        bounds_center(points).or(Some(pivot))
    }

    fn selection_axes(&self, env: &PanelEnv, root: NodeId) -> GizmoAxes {
        match self.transform_space {
            TransformSpace::Global => GizmoAxes::GLOBAL,
            TransformSpace::Local => GizmoAxes::from_world(Self::stage_world_affine(env,root)),
        }
    }

    fn draw_gizmo(&self, painter: &egui::Painter, g: Pos2, env: &PanelEnv, root: NodeId, view: &View) {
        let axes = self.drag.as_ref()
            .filter(|d| !matches!(d.handle, Handle::Rotate))
            .map(|d| d.axes)
            .unwrap_or_else(|| self.selection_axes(env, root));
        let (x, y) = axes.screen();
        let red = Color32::from_rgb(235, 80, 80);
        let green = Color32::from_rgb(110, 210, 90);
        let blue = Color32::from_rgb(80, 150, 240);
        let len = 70.0;
        match self.tool {
            Tool::Move => {
                painter.arrow(g, x * len, Stroke::new(2.0, red));
                painter.arrow(g, y * len, Stroke::new(2.0, green));
                painter.add(egui::Shape::convex_polygon(
                    vec![g + x * 4.0 + y * 4.0, g + x * 16.0 + y * 4.0,
                         g + x * 16.0 + y * 16.0, g + x * 4.0 + y * 16.0],
                    Color32::from_rgba_unmultiplied(80, 150, 240, 160), Stroke::NONE,
                ));
            }
            Tool::Rotate => {
                painter.circle_stroke(g, len * 0.8, Stroke::new(2.0, blue));
                // Both spaces rotate about Z in 2D; the reference ray shows the chosen X axis.
                painter.line_segment([g, g + x * len * 0.8], Stroke::new(1.5, blue));
            }
            Tool::Scale => {
                painter.line_segment([g, g + x * len], Stroke::new(2.0, red));
                painter.rect_filled(Rect::from_center_size(g + x * len, vec2(9.0, 9.0)), 0.0, red);
                painter.line_segment([g, g + y * len], Stroke::new(2.0, green));
                painter.rect_filled(Rect::from_center_size(g + y * len, vec2(9.0, 9.0)), 0.0, green);
                painter.rect_filled(Rect::from_center_size(g, vec2(11.0, 11.0)), 0.0, Color32::LIGHT_GRAY);
            }
            Tool::Rect => {
                let scene=self.drag.as_ref().and_then(|d|d.preview.as_ref()).unwrap_or(&env.ctx.scene);
                if let Some(c)=Self::world_corners_in(scene,root,self.zoom,env.ctx.prefab_edit_url().is_some()).map(|q|q.map(|p|view.to_screen(p))){
                    for p in c {
                        painter.circle_filled(p, 4.5, blue);
                        painter.circle_stroke(p, 4.5, Stroke::new(1.0, Color32::WHITE));
                    }
                }
                painter.circle_stroke(g, 4.0, Stroke::new(1.5, blue));
            }
        }
    }

    fn hit_handle(&self, p: Pos2, g: Pos2, env: &PanelEnv, view: &View) -> Option<Handle> {
        let screen_delta = p - g;
        let root = *Self::transform_roots(env).first()?;
        let (x, y) = self.selection_axes(env, root).screen();
        let d = vec2(screen_delta.dot(x), screen_delta.dot(y));
        let len = 70.0;
        match self.tool {
            Tool::Move => {
                if (2.0..=18.0).contains(&d.x) && (2.0..=18.0).contains(&d.y) || d.length() < 7.0 {
                    Some(Handle::Free)
                } else if d.y.abs() < 6.0 && d.x > 0.0 && d.x < len + 8.0 {
                    Some(Handle::AxisX)
                } else if d.x.abs() < 6.0 && d.y > 0.0 && d.y < len + 8.0 {
                    Some(Handle::AxisY)
                } else {
                    None
                }
            }
            Tool::Rotate => ((d.length() - len * 0.8).abs() < 8.0).then_some(Handle::Rotate),
            Tool::Scale => {
                if d.length() < 9.0 {
                    Some(Handle::ScaleXY)
                } else if d.y.abs() < 6.0 && d.x > 0.0 && d.x < len + 8.0 {
                    Some(Handle::ScaleX)
                } else if d.x.abs() < 6.0 && d.y > 0.0 && d.y < len + 8.0 {
                    Some(Handle::ScaleY)
                } else {
                    None
                }
            }
            Tool::Rect => {
                let roots=Self::transform_roots(env);
                if roots.len()!=1{return None;}
                let root=roots[0];
                env.ctx.scene.node(root)?.component("cc.UITransform")?;
                let c = self.node_corners(env, root, view)?;
                let signs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                for (i, q) in c.iter().enumerate() {
                    if q.distance(p) < 8.0 {
                        return Some(Handle::Corner(signs[i].0, signs[i].1));
                    }
                }
                let inside = point_in_quad(p,&c);
                inside.then_some(Handle::Free)
            }
        }
    }

    fn pick(&self, env: &PanelEnv, order: &[NodeId], p: Pos2, view: &View) -> Option<NodeId> {
        order.iter().rev().copied().find(|id| {
            let has_visual = env.ctx.scene.node(*id).is_some_and(|n| n.components.iter().any(|c| env.reg.scene_drawers.contains_key(&c.type_id)));
            if !has_visual || !env.ctx.editor_can_select(*id) || !env.ctx.scene.active_in_hierarchy(*id) {
                return false;
            }
            self.node_corners(env, *id, view).is_some_and(|c| point_in_quad(p, &c))
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_input(&mut self, ui: &mut Ui, resp: &egui::Response, rect: Rect, view: &View, env: &mut PanelEnv, gizmo_at: Option<Pos2>, order: &[NodeId]) {
        let prof = env.ctx.profile.scene.clone();
        if ui.input(|i|!i.focused||i.key_pressed(egui::Key::Escape)){
            self.drag=None;self.box_select=None;self.guide_drag=None;self.physics_edit.cancel_authoring_gesture();self.shape_edit.cancel();return;
        }
        if self.drag.is_none()&&self.box_select.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging()
            &&self.guide_input(ui,resp,rect,view,env){return;}
        // Camera navigation cannot change the mapping midway through a transform.
        if self.drag.is_none()&&self.guide_drag.is_none()&&!self.physics_edit.dragging()&&!self.shape_edit.dragging(){
            if resp.hovered(){
                let scroll=ui.input(|i|i.smooth_scroll_delta.y);
                if scroll!=0.0&&let Some(mp)=ui.ctx().pointer_hover_pos(){
                    let before=view.to_world(mp);let factor=(1.0+prof.wheel_speed).powf(scroll/4.0);
                    self.zoom=(self.zoom*factor).clamp(prof.min_zoom,prof.max_zoom);
                    let after=View{zoom:self.zoom,..*view}.to_screen(before);self.pan+=mp-after;
                }
            }
            if resp.dragged_by(egui::PointerButton::Secondary)||resp.dragged_by(egui::PointerButton::Middle){self.pan+=resp.drag_delta();}
        }
        if self.drag.is_none()&&self.shape_edit.input(ui,resp,env.ctx,&|p|view.to_screen(p),&|p|view.to_world(p)){return;}
        if self.drag.is_none()&&self.physics_edit.input(ui,resp,env.ctx,&|p|view.to_screen(p),&|p|view.to_world(p)){return;}
        let Some(mp)=ui.ctx().pointer_interact_pos().or_else(||ui.input(|i|i.pointer.latest_pos()))else{return};
        if resp.drag_started_by(egui::PointerButton::Primary){
            let start=ui.input(|i|i.pointer.press_origin()).unwrap_or(mp);
            let handle=gizmo_at.and_then(|g|self.hit_handle(start,g,env,view));
            let handle=handle.or_else(||{
                let hit=self.pick(env,order,start,view)?;
                if !env.ctx.selection.is_node_selected(hit){env.ctx.selection.select_node(hit);}
                Some(Handle::Free)
            });
            match handle{Some(h)=>self.begin_drag(env,h,view.to_world(start)),None=>self.box_select=Some(start)}
        }
        let released=resp.drag_stopped_by(egui::PointerButton::Primary);
        if !released&&!ui.input(|i|i.pointer.primary_down())&&(self.drag.is_some()||self.box_select.is_some()){
            self.drag=None;self.box_select=None;return;
        }
        if resp.dragged_by(egui::PointerButton::Primary)||released{
            if let Some(mut d)=self.drag.take(){
                if d.current(env.ctx)&&env.ctx.scene==d.baseline{
                    let (now,snap)=self.snap_pointer(ui,rect,view,env,order,&d,mp);
                    if let Some(mut command)=self.drag_command(env,&d,now,snap,prof.snap_step as f64){
                        let mut preview=d.baseline.clone();
                        if command.apply(&mut preview).is_ok()&&preview!=d.baseline&&finite_transform_preview(&preview,&d.nodes){
                            if released{env.ctx.execute(command);}
                            else{d.preview=Some(preview);}
                        }else{d.preview=None;}
                    }
                    if !released{self.drag=Some(d);ui.ctx().request_repaint();}
                }
            }else if let Some(s)=self.box_select{
                let r=Rect::from_two_pos(s,mp);
                ui.painter().rect(r,0.0,theme::palette(ui).selection.gamma_multiply(0.4),Stroke::new(1.0,theme::palette(ui).focus),egui::StrokeKind::Inside);
            }
        }
        if released{
            self.drag=None;
            if let Some(s)=self.box_select.take(){
                let r=Rect::from_two_pos(s,mp);
                let hits:Vec<NodeId>=order.iter().copied().filter(|id|env.ctx.editor_can_select(*id))
                    .filter(|id|self.node_corners(env,*id,view).is_some_and(|c|c.iter().all(|p|r.contains(*p))))
                    .filter(|id|env.ctx.scene.node(*id).is_some_and(|n|!n.components.is_empty())).collect();
                env.ctx.selection.set(if hits.is_empty(){Selection::None}else{Selection::Nodes(hits)});
            }
            return;
        }
        if resp.clicked() {
            let hit = self.pick(env, order, mp, view);
            let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
            match (hit, ctrl) {
                (Some(h), true) => env.ctx.selection.toggle_node(h),
                (Some(h), false) => env.ctx.selection.select_node(h),
                (None, false) => env.ctx.selection.clear(),
                (None, true) => {}
            }
        }
        if resp.double_clicked()
            && let Some(h) = self.pick(env, order, mp, view)
        {
            env.ctx.selection.select_node(h);
            self.frame_selection(env, rect);
        }
    }

    fn begin_drag(&mut self, env: &PanelEnv, handle: Handle, start_world: Vec2) {
        if env.ctx.asset_identity_busy(){return;}
        let roots = Self::transform_roots(env);
        let nodes = roots
            .iter()
            .filter_map(|id| env.ctx.scene.node(*id))
            .map(|n| {
                let ut = n.component("cc.UITransform").map(|c| (c.id, c.get("contentSize").and_then(Value::as_vec2).unwrap_or(Vec2::new(100.0, 100.0))));
                (n.id, n.position, n.rotation, n.scale, ut)
            })
            .collect::<Vec<_>>();
        if nodes.is_empty() || matches!(handle,Handle::Corner(..))&&nodes.len()!=1 {
            return;
        }
        let Some(pivot_world) = self.selection_origin(env, &roots) else { return };
        let axes = self.selection_axes(env, nodes[0].0);
        let moving_nodes: std::collections::BTreeSet<NodeId> = roots.iter()
            .flat_map(|id| std::iter::once(*id).chain(env.ctx.scene.descendants(*id)))
            .collect();
        let mut vertices: Vec<Vec2> = moving_nodes.iter().copied()
            .filter(|id| env.ctx.editor_node_visible(*id)&&env.ctx.scene.active_in_hierarchy(*id))
            .filter(|id| env.ctx.scene.node(*id).is_some_and(|n| n.component("cc.UITransform").is_some()))
            .filter_map(|id| self.world_corners(env, id))
            .flatten()
            .collect();
        if vertices.is_empty() {
            vertices.push(pivot_world);
        }
        self.drag = Some(DragState{handle,start_world,nodes,pivot_world,axes,vertices,moving_nodes,
            baseline:env.ctx.scene.clone(),preview:None,epoch:env.ctx.scene_document_epoch(),history:env.ctx.history.version(),
            selection:env.ctx.selection.current().clone(),editor_revision:env.ctx.editor_node_state_revision()});
    }

    fn nearest_vertex(&self, env: &PanelEnv, drag: &DragState, view: &View, order: &[NodeId], delta: Vec2) -> Option<VertexHit> {
        let targets = order.iter().copied()
            .filter(|id| !drag.moving_nodes.contains(id))
            .filter(|id| env.ctx.editor_node_visible(*id)&&env.ctx.scene.active_in_hierarchy(*id))
            .filter(|id| env.ctx.scene.node(*id).is_some_and(|n| n.component("cc.UITransform").is_some()))
            .filter_map(|id| self.world_corners(env, id))
            .take(1024).flatten();
        if drag.vertices.len()>4096{return None;}
        nearest_vertex_pair(&drag.vertices, targets, delta, drag.handle, drag.axes, if env.ctx.scene_guides().vertex_snap{f64::from(env.ctx.scene_guides().radius.clamp(2.,40.))/f64::from(view.zoom)}else{VERTEX_SNAP_RADIUS as f64 / view.zoom as f64})
    }

    fn drag_command(&self, env: &PanelEnv, d: &DragState, now: Vec2, snap: bool, snap_step: f64) -> Option<Box<dyn Command>> {
        let dw = Vec2::new(now.x - d.start_world.x, now.y - d.start_world.y);
        let mut cmds: Vec<Box<dyn Command>> = Vec::new();
        if d.nodes.iter().any(|(id,..)|!env.ctx.editor_can_select(*id)||env.ctx.editor_subtree_locked(*id)){return None;}
        for (id, pos, rot, scale, ut) in &d.nodes {
            let parent_world = env.ctx.scene.node(*id).and_then(|n| n.parent)
                .map(|parent|Self::stage_world_affine(env,parent)).unwrap_or(Affine2::IDENTITY);
            // Singular parent transforms cannot be converted into local coordinates.
            let inv=parent_world.inverse()?;
            // Direction only: drop the translation part.
            let local = |v: Vec2| Vec2::new(inv.a * v.x + inv.c * v.y, inv.b * v.x + inv.d * v.y);
            let snapf=|v:f64|if snap&&snap_step.is_finite()&&snap_step>0.{(v/snap_step).round()*snap_step}else{v};
            match d.handle {
                Handle::Free | Handle::AxisX | Handle::AxisY => {
                    // Snap the shared displacement in gizmo coordinates, not each
                    // node's local position: this preserves the selected axis and spacing.
                    let w = move_delta(d.axes, d.handle, dw, snap.then_some(snap_step));
                    let l = local(w);
                    let p = Vec3::new(pos.x + l.x, pos.y + l.y, pos.z);
                    cmds.push(Box::new(SetNodeField::new(*id, NodeField::Position(p))));
                }
                Handle::Rotate => {
                    let a0 = (d.start_world.y - d.pivot_world.y).atan2(d.start_world.x - d.pivot_world.x);
                    let a1 = (now.y - d.pivot_world.y).atan2(now.x - d.pivot_world.x);
                    let mut delta = (a1 - a0).to_degrees();
                    if snap {
                        delta = (delta / 15.0).round() * 15.0;
                    }
                    // Reflections invert the sense of rotation in parent space.
                    let local_delta = if parent_world.a * parent_world.d - parent_world.b * parent_world.c < 0.0 {
                        -delta
                    } else {
                        delta
                    };
                    let start = Vec2::new(pos.x, pos.y);
                    let next = if d.nodes.len() == 1 {
                        rotate_about(start, inv.apply(d.pivot_world), local_delta)
                    } else {
                        inv.apply(rotate_about(parent_world.apply(start), d.pivot_world, delta))
                    };
                    cmds.push(Box::new(SetNodeField::new(*id, NodeField::Position(Vec3::new(next.x, next.y, pos.z)))));
                    cmds.push(Box::new(SetNodeField::new(*id, NodeField::Rotation(Vec3::new(rot.x, rot.y, rot.z + local_delta)))));
                }
                Handle::ScaleX | Handle::ScaleY | Handle::ScaleXY => {
                    let k = 1.0 / (70.0 / self.zoom as f64);
                    let drag = d.axes.coordinates(dw);
                    let fx = 1.0 + drag.x * k;
                    let fy = 1.0 + drag.y * k;
                    let mut factors = match d.handle {
                        Handle::ScaleX => Vec2::new(fx, 1.0),
                        Handle::ScaleY => Vec2::new(1.0, fy),
                        _ => {
                            let factor = 1.0 + (drag.x + drag.y) * 0.5 * k;
                            Vec2::new(factor, factor)
                        }
                    };
                    if snap{
                        let round=|v:f64|(v*10.).round()/10.;
                        match d.handle{Handle::ScaleX=>factors.x=round(factors.x),Handle::ScaleY=>factors.y=round(factors.y),_=>{factors.x=round(factors.x);factors.y=round(factors.y);}}
                    }
                    let start = parent_world.apply(Vec2::new(pos.x, pos.y));
                    let next = inv.apply(scale_in_frame(start, d.pivot_world, d.axes, factors));
                    // Transform local basis vectors through the world scale, then
                    // project back onto the original local rotation. TRS cannot
                    // express shear, so off-axis non-uniform scaling is approximate.
                    let scaled = projected_local_scale(parent_world, inv, rot.z,
                        Vec2::new(scale.x, scale.y), d.axes, factors);
                    let s = Vec3::new(scaled.x, scaled.y, scale.z);
                    cmds.push(Box::new(SetNodeField::new(*id, NodeField::Position(Vec3::new(next.x, next.y, pos.z)))));
                    cmds.push(Box::new(SetNodeField::new(*id, NodeField::Scale(s))));
                }
                Handle::Corner(sx,sy)=>{
                    let (cid,size)=ut.as_ref()?;
                    let anchor=env.ctx.scene.node(*id)?.component("cc.UITransform")?.get("anchorPoint")
                        .and_then(Value::as_vec2).unwrap_or(Vec2::new(0.5,0.5));
                    let world=Self::stage_world_affine(env,*id);
                    let (next_size,shift)=resize_opposite_corner(world,parent_world,*size,anchor,Vec2::new(sx,sy),dw,snapf)?;
                    cmds.push(Box::new(SetProperty::new(*id,*cid,"contentSize",Value::Vec2(next_size))));
                    cmds.push(Box::new(SetNodeField::new(*id,NodeField::Position(Vec3::new(pos.x+shift.x,pos.y+shift.y,pos.z)))));
                }
            }
        }
        (!cmds.is_empty()).then(|| Box::new(Batch::new("Transform", cmds)) as Box<dyn Command>)
    }

    fn frame_all(&mut self, env: &PanelEnv, rect: Rect) {
        let p = &env.ctx.profile.project;
        let w = p.design_width as f32;
        let h = p.design_height as f32;
        self.zoom = ((rect.width() - 40.0) / w).min((rect.height() - 60.0) / h).clamp(0.05, 4.0);
        if !self.zoom.is_finite() || self.zoom <= 0.0 {
            self.zoom = 0.5;
        }
        self.pan = vec2(-(w / 2.0) * self.zoom, (h / 2.0) * self.zoom);
    }

    fn frame_selection(&mut self, env: &PanelEnv, rect: Rect) {
        let view = View { center: rect.center(), pan: self.pan, zoom: self.zoom };
        let pts: Vec<Vec2> = env
            .ctx
            .selection
            .nodes()
            .iter()
            .filter(|id|env.ctx.editor_can_select(**id))
            .filter_map(|id| self.node_corners(env, *id, &view))
            .flatten()
            .map(|p| view.to_world(p))
            .collect();
        if pts.is_empty() {
            self.frame_all(env, rect);
            return;
        }
        let (mut lo, mut hi) = (pts[0], pts[0]);
        for p in &pts {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let w = (hi.x - lo.x).max(50.0) as f32;
        let h = (hi.y - lo.y).max(50.0) as f32;
        self.zoom = ((rect.width() * 0.6) / w).min((rect.height() * 0.6) / h).clamp(0.05, 8.0);
        let c = Vec2::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        self.pan = vec2(-(c.x as f32) * self.zoom, (c.y as f32) * self.zoom);
    }

    fn drop_asset(&mut self, env: &mut PanelEnv, uuid: &str, at: Vec2) {
        let Some(asset) = env.ctx.asset(uuid).cloned() else { return };
        match asset.asset_type.as_str() {
            "texture" => {
                if let Some(id) = env.ctx.create_from_template("sprite", None) {
                    let world_parent = env.ctx.scene.node(id).and_then(|n| n.parent).map(|p| Self::stage_world_affine(env,p)).unwrap_or(Affine2::IDENTITY);
                    let local = world_parent.inverse().unwrap_or(Affine2::IDENTITY).apply(at);
                    let sprite = env.ctx.scene.node(id).and_then(|n| n.component("cc.Sprite")).map(|c| c.id);
                    let mut cmds: Vec<Box<dyn Command>> = vec![
                        Box::new(SetNodeField::new(id, NodeField::Position(Vec3::new(local.x, local.y, 0.0)))),
                        Box::new(SetNodeField::new(id, NodeField::Name(asset.name.rsplit_once('.').map(|x| x.0).unwrap_or(&asset.name).to_owned()))),
                    ];
                    if let Some(s) = sprite {
                        cmds.push(Box::new(SetProperty::new(id, s, "spriteFrame", Value::Asset(Some(asset.uuid.clone())))));
                    }
                    env.ctx.execute(Box::new(Batch::new("Drop image", cmds)));
                }
            }
            "scene" => env.ctx.post("open-scene", serde_json::json!({ "url": asset.url })),
            "prefab" => {
                let parent = env.ctx.insertion_parent();
                let inv = Self::stage_world_affine(env,parent).inverse().unwrap_or(Affine2::IDENTITY);
                let local = inv.apply(at);
                env.ctx.instantiate_prefab(&asset.uuid, Some(parent), Some(Vec3::new(local.x, local.y, 0.0)));
            }
            other => env.ctx.console.log(format!("Can't place a '{other}' asset in the scene")),
        }
    }
}

fn ruler_step(zoom:f32)->Option<f64>{
    if !zoom.is_finite()||zoom<=0.{return None}
    let desired=65./f64::from(zoom);
    let power=10_f64.powf(desired.log10().floor());
    let scaled=desired/power;
    Some(power*if scaled<=1.{1.}else if scaled<=2.{2.}else if scaled<=5.{5.}else{10.})
}
fn format_tick(t:f64)->String{
    if t.abs()<1e-10{"0".into()}else if t.abs()>=10000.{format!("{:.1}k",t/1000.)}else if t.fract().abs()<1e-8{format!("{t:.0}")}else{format!("{t:.2}")}
}
fn resize_opposite_corner(world:Affine2,parent:Affine2,size:Vec2,anchor:Vec2,signs:Vec2,delta:Vec2,snap:impl Fn(f64)->f64)->Option<(Vec2,Vec2)>{
    let inv=world.inverse()?;let parent_inv=parent.inverse()?;
    if [size.x,size.y,anchor.x,anchor.y,delta.x,delta.y].iter().any(|v|!v.is_finite()){return None;}
    let local=direction(inv,delta);
    let next=Vec2::new(snap((size.x+signs.x*local.x).max(1.)).max(1.),snap((size.y+signs.y*local.y).max(1.)).max(1.));
    let offset=Vec2::new((next.x-size.x)*if signs.x>0.{anchor.x}else{anchor.x-1.},
        (next.y-size.y)*if signs.y>0.{anchor.y}else{anchor.y-1.});
    let shift=direction(parent_inv,direction(world,offset));
    [next.x,next.y,shift.x,shift.y].iter().all(|v|v.is_finite()).then_some((next,shift))
}
fn finite_transform_preview(scene:&crate::domain::Scene,nodes:&[(NodeId,Vec3,Vec3,Vec3,Option<(crate::domain::ComponentId,Vec2)>)])->bool{
    nodes.iter().all(|(id,..)|scene.node(*id).is_some_and(|n|{
        [n.position,n.rotation,n.scale].iter().all(|v|v.x.is_finite()&&v.y.is_finite()&&v.z.is_finite())
            &&n.component("cc.UITransform").and_then(|c|c.get("contentSize")).and_then(Value::as_vec2).is_none_or(|v|v.x.is_finite()&&v.y.is_finite())
    }))
}

fn point_in_quad(p: Pos2, q: &[Pos2; 4]) -> bool {
    let mut sign = 0.0f32;
    if !q.iter().all(|p|p.x.is_finite()&&p.y.is_finite()){return false;}
    let area=(q[1]-q[0]).x*(q[3]-q[0]).y-(q[1]-q[0]).y*(q[3]-q[0]).x;
    if !area.is_finite()||area.abs()<1e-6{return false;}
    for i in 0..4 {
        let a = q[i];
        let b = q[(i + 1) % 4];
        let c = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

fn move_delta(axes: GizmoAxes, handle: Handle, delta: Vec2, snap_step: Option<f64>) -> Vec2 {
    let constrained = axes.constrain(handle, delta);
    let Some(step) = snap_step.filter(|s| s.is_finite() && *s > 0.0) else {
        return constrained;
    };
    let v = axes.coordinates(constrained);
    axes.constrain(handle, axes.world(Vec2::new(
        (v.x / step).round() * step, (v.y / step).round() * step,
    )))
}

fn scale_in_frame(point: Vec2, center: Vec2, axes: GizmoAxes, factors: Vec2) -> Vec2 {
    let offset = axes.scale_vector(Vec2::new(point.x - center.x, point.y - center.y), factors);
    Vec2::new(center.x + offset.x, center.y + offset.y)
}

fn direction(m: Affine2, v: Vec2) -> Vec2 {
    Vec2::new(m.a * v.x + m.c * v.y, m.b * v.x + m.d * v.y)
}

fn projected_local_scale(parent: Affine2, inverse: Affine2, rotation: f64,
                         scale: Vec2, axes: GizmoAxes, factors: Vec2) -> Vec2 {
    let (sin, cos) = rotation.to_radians().sin_cos();
    let x = Vec2::new(cos, sin);
    let y = Vec2::new(-sin, cos);
    let project = |axis: Vec2| {
        dot(direction(inverse, axes.scale_vector(direction(parent, axis), factors)), axis)
    };
    Vec2::new(scale.x * project(x), scale.y * project(y))
}

struct VertexHit {
    correction: Vec2,
    target: Vec2,
    snapped: Vec2,
}

/// Find the closest source/target pair after the proposed translation.
/// Source vertices are immutable for the whole drag, avoiding accumulated corrections.
fn nearest_vertex_pair(
    sources: &[Vec2],
    targets: impl IntoIterator<Item = Vec2>,
    delta: Vec2,
    handle: Handle,
    axes: GizmoAxes,
    radius: f64,
) -> Option<VertexHit> {
    let mut best = None;
    let mut best_distance = radius * radius;
    for target in targets {
        for source in sources {
            let predicted = Vec2::new(source.x + delta.x, source.y + delta.y);
            let offset = Vec2::new(target.x - predicted.x, target.y - predicted.y);
            let distance = offset.x * offset.x + offset.y * offset.y;
            if !distance.is_finite() || distance > best_distance || (best.is_some() && distance == best_distance) {
                continue;
            }
            let correction = axes.constrain(handle, offset);
            best_distance = distance;
            best = Some(VertexHit {
                correction,
                target,
                snapped: Vec2::new(predicted.x + correction.x, predicted.y + correction.y),
            });
        }
    }
    best
}

#[cfg(test)]
#[test]
fn prefab_stage_preview_includes_authored_root_transform_without_affecting_scene_shell(){
    let mut scene=crate::domain::Scene::new("Root");
    let root=scene.root;
    let child=scene.create_node(root,"Child",None).unwrap();
    let root_node=scene.node_mut(root).unwrap();
    root_node.position=Vec3::new(10.,20.,0.);
    root_node.scale=Vec3::new(2.,3.,1.);
    scene.node_mut(child).unwrap().position=Vec3::new(4.,5.,0.);
    let origin=Vec2::new(0.,0.);
    assert_eq!(ScenePanel::authoring_world_affine(&scene,root,true).apply(origin),Vec2::new(10.,20.));
    assert_eq!(ScenePanel::authoring_world_affine(&scene,child,true).apply(origin),Vec2::new(18.,35.));
    assert_eq!(ScenePanel::authoring_world_affine(&scene,child,false).apply(origin),Vec2::new(4.,5.));
}

#[cfg(test)]
mod vertex_snap_tests {
    use super::*;

    #[test]
    fn chooses_nearest_pair_from_drag_start_vertices() {
        let sources = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0)];
        let hit = nearest_vertex_pair(
            &sources,
            [Vec2::new(28.0, 3.0), Vec2::new(31.0, 2.0)],
            Vec2::new(20.0, 0.0), Handle::Free, GizmoAxes::GLOBAL, 5.0,
        ).unwrap();
        assert_eq!((hit.correction.x, hit.correction.y), (1.0, 2.0));
        assert_eq!((hit.snapped.x, hit.snapped.y), (31.0, 2.0));
    }

    #[test]
    fn axis_snap_does_not_move_the_other_axis() {
        let sources = [Vec2::new(0.0, 0.0)];
        for (handle, expected) in [(Handle::AxisX, (3.0, 0.0)), (Handle::AxisY, (0.0, 4.0))] {
            let hit = nearest_vertex_pair(&sources, [Vec2::new(3.0, 4.0)],
                Vec2::new(0.0, 0.0), handle, GizmoAxes::GLOBAL, 5.0).unwrap();
            assert_eq!((hit.correction.x, hit.correction.y), expected);
        }
    }

    #[test]
    fn ignores_targets_outside_snap_radius() {
        assert!(nearest_vertex_pair(&[Vec2::new(0.0, 0.0)], [Vec2::new(8.0, 0.0)],
            Vec2::new(0.0, 0.0), Handle::Free, GizmoAxes::GLOBAL, 5.0).is_none());
    }
}

/// Center of an axis-aligned world bounding box, not the mean of node origins.
fn bounds_center(points: impl IntoIterator<Item = Vec2>) -> Option<Vec2> {
    let mut points = points.into_iter().filter(|p| p.x.is_finite() && p.y.is_finite());
    let first = points.next()?;
    let (min, max) = points.fold((first, first), |(min, max), p| (
        Vec2::new(min.x.min(p.x), min.y.min(p.y)),
        Vec2::new(max.x.max(p.x), max.y.max(p.y)),
    ));
    Some(Vec2::new(min.x * 0.5 + max.x * 0.5, min.y * 0.5 + max.y * 0.5))
}

fn rotate_about(point: Vec2, center: Vec2, degrees: f64) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let x = point.x - center.x;
    let y = point.y - center.y;
    Vec2::new(center.x + cos * x - sin * y, center.y + sin * x + cos * y)
}

#[cfg(test)]
fn scale_about(point: Vec2, center: Vec2, factors: Vec2) -> Vec2 {
    Vec2::new(center.x + (point.x - center.x) * factors.x,
              center.y + (point.y - center.y) * factors.y)
}

/// Local TRS scale preserves the chosen center in the node's rotated axes.
#[cfg(test)]
fn scale_about_local_axes(point: Vec2, center: Vec2, degrees: f64, factors: Vec2) -> Vec2 {
    let unrotated = rotate_about(point, center, -degrees);
    rotate_about(scale_about(unrotated, center, factors), center, degrees)
}

#[cfg(test)]
mod pivot_center_tests {
    use super::*;

    fn close(actual: Vec2, expected: Vec2) {
        assert!((actual.x - expected.x).abs() < 1e-8, "x: {:?}", actual);
        assert!((actual.y - expected.y).abs() < 1e-8, "y: {:?}", actual);
    }

    #[test]
    fn center_is_bounds_midpoint_not_average() {
        assert_eq!(bounds_center([]), None);
        assert_eq!(bounds_center([Vec2::new(-2.0, 2.0), Vec2::new(10.0, 6.0), Vec2::new(10.0, 6.0)]),
                   Some(Vec2::new(4.0, 4.0)));
    }

    #[test]
    fn rotate_group_preserves_distance_and_pivot() {
        let center = Vec2::new(5.0, 2.0);
        close(rotate_about(Vec2::new(9.0, 2.0), center, 90.0), Vec2::new(5.0, 6.0));
        close(rotate_about(center, center, 90.0), center);
    }

    #[test]
    fn group_scale_moves_origins_around_center() {
        let center = Vec2::new(5.0, 2.0);
        close(scale_about(Vec2::new(9.0, 5.0), center, Vec2::new(2.0, 1.0)), Vec2::new(13.0, 5.0));
        close(scale_about(center, center, Vec2::new(2.0, 1.0)), center);
    }

    #[test]
    fn rotated_off_anchor_scale_keeps_center_fixed() {
        let center = Vec2::new(3.0, 8.0);
        let origin = Vec2::new(3.0, 4.0);
        let next = scale_about_local_axes(origin, center, 90.0, Vec2::new(2.0, 1.0));
        close(next, Vec2::new(3.0, 0.0));
        let scaled_center = Affine2::from_trs(next, 90.0, Vec2::new(2.0, 1.0)).apply(Vec2::new(4.0, 0.0));
        close(scaled_center, center);
    }
}

#[cfg(test)]
mod transform_space_tests {
    use super::*;

    fn close(actual: Vec2, expected: Vec2) {
        assert!((actual.x - expected.x).abs() < 1e-8, "x: {:?}", actual);
        assert!((actual.y - expected.y).abs() < 1e-8, "y: {:?}", actual);
    }

    fn quarter_turn() -> GizmoAxes {
        GizmoAxes::from_world(Affine2::from_trs(Vec2::default(), 90.0, Vec2::new(2.0, 3.0)))
    }

    #[test]
    fn local_move_projects_onto_rotated_axis() {
        let axes = quarter_turn();
        close(axes.constrain(Handle::AxisX, Vec2::new(4.0, 7.0)), Vec2::new(0.0, 7.0));
        close(axes.constrain(Handle::AxisY, Vec2::new(4.0, 7.0)), Vec2::new(4.0, 0.0));
    }

    #[test]
    fn local_grid_snap_keeps_axis_constraint() {
        close(move_delta(quarter_turn(), Handle::AxisX, Vec2::new(4.0, 7.0), Some(5.0)),
              Vec2::new(0.0, 5.0));
    }

    #[test]
    fn local_vertex_snap_preserves_axis() {
        let hit = nearest_vertex_pair(&[Vec2::default()], [Vec2::new(2.0, 8.0)],
            Vec2::new(0.0, 5.0), Handle::AxisX, quarter_turn(), 5.0).unwrap();
        close(hit.correction, Vec2::new(0.0, 3.0));
        close(hit.snapped, Vec2::new(0.0, 8.0));
    }

    #[test]
    fn local_scale_moves_group_origins_in_chosen_frame() {
        close(scale_in_frame(Vec2::new(3.0, 4.0), Vec2::default(), quarter_turn(), Vec2::new(2.0, 1.0)),
              Vec2::new(3.0, 8.0));
    }

    #[test]
    fn global_and_local_scale_differ_for_rotated_node() {
        let parent = Affine2::IDENTITY;
        let scale = Vec2::new(1.0, 1.0);
        let factors = Vec2::new(2.0, 1.0);
        close(projected_local_scale(parent, parent, 90.0, scale, GizmoAxes::GLOBAL, factors), Vec2::new(1.0, 2.0));
        close(projected_local_scale(parent, parent, 90.0, scale, quarter_turn(), factors), Vec2::new(2.0, 1.0));
    }

    #[test]
    fn degenerate_basis_falls_back_to_world() {
        let axes = GizmoAxes::from_world(Affine2::from_trs(Vec2::default(), 30.0, Vec2::default()));
        close(axes.x, GizmoAxes::GLOBAL.x);
        close(axes.y, GizmoAxes::GLOBAL.y);
    }

    #[test]
    fn uniform_world_scale_is_exact_under_scaled_rotated_parent() {
        let parent = Affine2::from_trs(Vec2::new(3.0, 5.0), 35.0, Vec2::new(2.0, 4.0));
        close(projected_local_scale(parent, parent.inverse().unwrap(), 23.0, Vec2::new(-2.0, 3.0),
              GizmoAxes::GLOBAL, Vec2::new(2.0, 2.0)), Vec2::new(-4.0, 6.0));
    }
}

#[cfg(test)]
mod runtime_overlay_tests {
    use super::*;
    use crate::{
        application::{EditorContext, profile::EditorProfile, physics_debug_session::{DebugLine, DebugLineRole, DebugPoint},
            runtime_scene_identity::{AuthoredSceneIdentity, RuntimeSceneAssociation}},
        extension::registry::Registries,
        infrastructure::{fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths},
            physics_debug_worker::{DebugWorkerSnapshot, DebugWorkerStatus}},
        presentation::{physics_debug_session_owner::SharedPhysicsDebugger, physics_debugger::DebugLayer},
    };
    use egui::{Event, PointerButton, RawInput};
    use std::{fs, path::PathBuf, sync::Arc, time::{SystemTime, UNIX_EPOCH}};

    // Presentation-local test fixture; keep infrastructure process helpers private.
    struct Root(PathBuf);
    impl Drop for Root {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn actual_gizmos_pointer_toggle_shares_filters_and_never_edits_scene() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("cocos-runtime-overlay-{}-{stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let root = Root(path);
        fs::create_dir(root.0.join("assets")).unwrap();
        let paths = ProjectPaths { root: root.0.clone() };
        let mut ctx = EditorContext::new(EditorProfile::default(),
            Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
        let reg = Registries::default();
        let session = SharedPhysicsDebugger::default();
        session.borrow_mut().test_model_mut().update(Some(DebugWorkerSnapshot {
            status: DebugWorkerStatus::Connected, sequence: Some(1),
            lines: Arc::from([DebugLine { role: DebugLineRole::ColliderOutline,
                from: DebugPoint { x: -5., y: 0. }, to: DebugPoint { x: 5., y: 0. } }]),
        }));
        let gui = egui::Context::default();
        let mut scene = ScenePanel::with_runtime_debugger(Some(session.clone()));
        let before = (ctx.scene.len(), ctx.history.len());
        let frame = |scene: &mut ScenePanel, ctx: &mut EditorContext, events: Vec<Event>| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.,1000.))),
                events, focused: true, ..Default::default() };
            let mut output = gui.run_ui(input, |ui| scene.ui(ui, &mut PanelEnv { ctx, reg: &reg, focused: true }));
            // Headless test intentionally has no renderer to consume texture deltas.
            output.textures_delta.clear();
        };
        let click = |scene: &mut ScenePanel, ctx: &mut EditorContext, pos: Pos2| {
            frame(scene, ctx, vec![Event::PointerMoved(pos)]);
            for pressed in [true,false] {
                frame(scene, ctx, vec![Event::PointerButton { pos, button: PointerButton::Primary,
                    pressed, modifiers: Default::default() }]);
            }
            frame(scene, ctx, vec![]);
        };
        frame(&mut scene, &mut ctx, vec![]);
        frame(&mut scene, &mut ctx, vec![]);
        assert!(!scene.runtime_overlay);
        assert_eq!(scene.runtime_drawn, 0);
        let menu = scene.runtime_menu_rect.unwrap().center();
        click(&mut scene, &mut ctx, menu);
        let toggle = scene.runtime_toggle_rect.expect("Rendered runtime gizmo toggle").center();
        click(&mut scene, &mut ctx, toggle);
        assert!(scene.runtime_overlay);
        // The real current external and compiled fixture paths are denied.
        assert_eq!(scene.runtime_drawn, 0);
        assert_eq!(session.borrow().model().visible_count(), 1);
        session.borrow_mut().test_set_association(RuntimeSceneAssociation::CompiledFixture);
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 0);
        // Only a synthetic matching authored association for this UI test.
        // No current producer is allowed to create this association.
        let identity = AuthoredSceneIdentity::capture(&ctx.profile.project.name, ctx.scene_url.as_deref(),
            (ctx.profile.project.design_width, ctx.profile.project.design_height), &ctx.scene);
        session.borrow_mut().test_set_association(RuntimeSceneAssociation::AuthoredSnapshot(Box::new(identity)));
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 1);
        let original_name = ctx.scene.name.clone();
        ctx.scene.name.push_str(" edited");
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 0);
        assert_eq!(session.borrow().model().visible_count(), 1);
        ctx.scene.name = original_name;
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 1);
        session.borrow_mut().test_model_mut().settings_mut().set_visible(DebugLayer::Colliders, false);
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 0);
        session.borrow_mut().test_model_mut().settings_mut().set_visible(DebugLayer::Colliders, true);
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 1);
        session.borrow_mut().test_model_mut().clear();
        frame(&mut scene, &mut ctx, vec![]);
        assert_eq!(scene.runtime_drawn, 0);
        assert_eq!((ctx.scene.len(), ctx.history.len()), before);
        assert!(!session.borrow().busy());
    }
}

#[cfg(test)]
mod selection_layout_ui_tests {
    use super::*;
    use crate::{
        application::{EditorContext, profile::EditorProfile},
        extension::registry::Registries,
        infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths},
    };
    use egui::{Context, Event, PointerButton, RawInput};
    use std::path::PathBuf;

    fn frame(gui: &Context, panel: &mut ScenePanel, env: &mut PanelEnv, events: Vec<Event>) -> egui::FullOutput {
        let mut out = gui.run_ui(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600., 1000.))),
            events, focused: true, ..Default::default()
        }, |ui| panel.ui(ui, env));
        out.textures_delta.clear();
        out
    }

    fn find(shape: &egui::epaint::Shape, label: &str) -> Option<Pos2> {
        match shape {
            egui::epaint::Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() * 0.5),
            egui::epaint::Shape::Vec(items) => items.iter().find_map(|shape| find(shape, label)),
            _ => None
        }
    }

    fn click(gui: &Context, panel: &mut ScenePanel, env: &mut PanelEnv, label: &str) {
        let _ = frame(gui, panel, env, vec![]);
        let out = frame(gui, panel, env, vec![]);
        let pos = out.shapes.iter().find_map(|s| find(&s.shape, label)).unwrap_or_else(|| panic!("missing {label}"));
        frame(gui, panel, env, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(gui, panel, env, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        frame(gui, panel, env, vec![]);
    }

    #[test]
    fn gd6d_actual_camera_menu_frames_editor_without_scene_history(){
        let fixture=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();
        let mut ctx=fixture.open();let id=ctx.scene.create_node(ctx.scene.root,"Reference cam",None).unwrap();
        let c=crate::domain::ComponentId(ctx.scene.alloc_id());
        let n=ctx.scene.node_mut(id).unwrap();n.position=Vec3::new(321.,123.,400.);
        n.components.push(crate::domain::Component{id:c,type_id:"cc.Camera".into(),enabled:true,
            props:[("projection".into(),Value::Enum(0)),("orthoHeight".into(),Value::Float(90.))].into_iter().collect()});
        ctx.selection.select_node(id);let original=ctx.scene.clone();let version=ctx.history.version();
        let reg=Registries::default();let gui=Context::default();let mut panel=ScenePanel{initialized:true,..Default::default()};
        let mut env=PanelEnv{ctx:&mut ctx,reg:&reg,focused:true};
        click(&gui,&mut panel,&mut env,"Camera 2D");
        click(&gui,&mut panel,&mut env,"Frame Camera (view only)");
        assert_eq!(env.ctx.scene,original);assert_eq!(env.ctx.history.version(),version);
        assert!((panel.pan.x+321.*panel.zoom).abs()<1e-3&&(panel.pan.y-123.*panel.zoom).abs()<1e-3);
    }

    #[test]
    fn editor_visibility_filters_real_scene_draw_and_picking_independently_of_lock(){
        use crate::application::context::EditorSelectionFilter;
        use crate::extension::api::SceneDrawer;
        use std::{rc::Rc,cell::RefCell};
        struct Record(Rc<RefCell<Vec<NodeId>>>);
        impl SceneDrawer for Record{
            fn draw(&self,_:&egui::Painter,d:&SceneDraw){self.0.borrow_mut().push(d.node.id);}
        }
        let fixture=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();
        let mut ctx=fixture.open();
        let original=ctx.scene.clone();
        let mut reg=Registries::default();
        let recorded=Rc::new(RefCell::new(Vec::new()));
        reg.scene_drawers.insert("cc.MeshRenderer".into(),vec![("test".into(),Rc::new(Record(recorded.clone())))]);
        let gui=Context::default();let mut panel=ScenePanel::default();
        let mut env=PanelEnv{ctx:&mut ctx,reg:&reg,focused:true};
        frame(&gui,&mut panel,&mut env,vec![]);
        assert_eq!(recorded.borrow().as_slice(),&[NodeId(4),NodeId(6),NodeId(8)]);
        recorded.borrow_mut().clear();
        env.ctx.set_editor_node_hidden(NodeId(4),true);
        env.ctx.set_editor_node_locked(NodeId(6),true);
        frame(&gui,&mut panel,&mut env,vec![]);
        assert_eq!(recorded.borrow().as_slice(),&[NodeId(6),NodeId(8)]);
        let view=View{center:pos2(200.,200.),pan:vec2(0.,0.),zoom:10.};
        let order=vec![NodeId(4),NodeId(6),NodeId(8)];
        for id in [NodeId(4),NodeId(6)]{
            let position=env.ctx.scene.node(id).unwrap().position;
            let pointer=view.to_screen(Vec2::new(position.x,position.y));
            assert_eq!(panel.pick(&env,&order,pointer,&view),None);
        }
        env.ctx.unlock_all_editor_nodes();
        env.ctx.show_all_editor_nodes();
        env.ctx.set_editor_selection_filter(EditorSelectionFilter::CameraLight);
        recorded.borrow_mut().clear();
        frame(&gui,&mut panel,&mut env,vec![]);
        assert_eq!(recorded.borrow().as_slice(),&[NodeId(4),NodeId(6),NodeId(8)]);
        let position=env.ctx.scene.node(NodeId(4)).unwrap().position;
        let pointer=view.to_screen(Vec2::new(position.x,position.y));
        assert_eq!(panel.pick(&env,&order,pointer,&view),None);
        env.ctx.set_editor_selection_filter(EditorSelectionFilter::Mesh3D);
        assert_eq!(panel.pick(&env,&order,pointer,&view),Some(NodeId(4)));
        env.ctx.selection.select_node(NodeId(4));
        assert!(env.ctx.isolate_editor_selection());
        recorded.borrow_mut().clear();
        frame(&gui,&mut panel,&mut env,vec![]);
        assert_eq!(recorded.borrow().as_slice(),&[NodeId(4)]);
        assert_eq!(env.ctx.scene,original);
        assert!(!env.ctx.history.is_dirty());
    }

    #[test]
    fn scene_layout_controls_preview_frame_cancel_stale_and_apply_one_undo() {
        let paths = ProjectPaths { root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sample-project") };
        let types=crate::domain::asset::AssetTypeTable {types:[("scene","scene"),("model","mesh")].into_iter().map(|(id,ext)|
            crate::domain::asset::AssetTypeDecl {id:id.into(),label:id.into(),extensions:vec![ext.into()],icon:String::new(),color:None}).collect()};
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types, max_entries: 20000 }));
        ctx.refresh_assets();
        ctx.open_scene("db://assets/scenes/runtime-shared-mesh.scene");
        let original = ctx.scene.clone();
        let selected = Selection::Nodes(vec![NodeId(6),NodeId(4),NodeId(8)]);
        ctx.selection.set(selected.clone());
        let gui = Context::default();
        let mut panel = ScenePanel::default();
        let reg = Registries::default();
        let mut env = PanelEnv { ctx: &mut ctx, reg: &reg, focused: true };
        click(&gui, &mut panel, &mut env, "Layout");
        click(&gui, &mut panel, &mut env, "Align X");
        assert!(panel.selection_layout.current(env.ctx).is_some());
        click(&gui, &mut panel, &mut env, "Frame Layout");
        let out = frame(&gui, &mut panel, &mut env, vec![]);
        assert!(out.shapes.iter().any(|s| find(&s.shape, "Selection preview: 2 changes").is_some()));
        assert_eq!(env.ctx.scene, original);
        assert!(env.ctx.history.is_empty());
        click(&gui, &mut panel, &mut env, "Cancel Layout");
        assert!(panel.selection_layout.current(env.ctx).is_none());
        click(&gui, &mut panel, &mut env, "Align X");
        env.ctx.selection.set(Selection::Nodes(vec![NodeId(4),NodeId(8)]));
        frame(&gui, &mut panel, &mut env, vec![]);
        assert!(panel.selection_layout.current(env.ctx).is_none());
        env.ctx.selection.set(selected.clone());
        click(&gui, &mut panel, &mut env, "Align X");
        click(&gui, &mut panel, &mut env, "Apply Layout");
        assert!(panel.selection_layout.current(env.ctx).is_none());
        assert_eq!(env.ctx.history.len(), 1);
        assert_eq!(env.ctx.scene.node(NodeId(4)).unwrap().position.x, 0.);
        assert_eq!(env.ctx.scene.node(NodeId(8)).unwrap().position.x, 0.);
        assert_eq!(env.ctx.selection.current(), &selected);
        env.ctx.undo();
        assert_eq!(env.ctx.scene, original);
        click(&gui, &mut panel, &mut env, "Gap X");
        assert!(panel.selection_layout.current(env.ctx).is_some());
        click(&gui, &mut panel, &mut env, "Start");
        assert!(panel.selection_layout.current(env.ctx).is_none(), "Changing anchor discards old preview");
        click(&gui, &mut panel, &mut env, "Gap X");
        click(&gui, &mut panel, &mut env, "Apply Layout");
        assert_eq!(env.ctx.scene.node(NodeId(4)).unwrap().position.x, -7.);
        assert_eq!(env.ctx.scene.node(NodeId(6)).unwrap().position.x, -5.);
        assert_eq!(env.ctx.scene.node(NodeId(8)).unwrap().position.x, -3.);
        env.ctx.undo();
        assert_eq!(env.ctx.scene, original);
        click(&gui, &mut panel, &mut env, "End");
        click(&gui, &mut panel, &mut env, "Bounds Y");
        assert_eq!(panel.selection_layout.current(env.ctx).unwrap().bounds().len(),3);
        click(&gui, &mut panel, &mut env, "Frame Layout");
        assert_eq!(env.ctx.scene, original);
        click(&gui, &mut panel, &mut env, "Apply Layout");
        assert!((env.ctx.scene.node(NodeId(4)).unwrap().position.y-1.68).abs()<1e-6);
        assert!((env.ctx.scene.node(NodeId(8)).unwrap().position.y-1.68).abs()<1e-6);
        assert_eq!(env.ctx.scene.node(NodeId(6)).unwrap().position.y,0.);
        env.ctx.undo();
        assert_eq!(env.ctx.scene, original);
        click(&gui, &mut panel, &mut env, "Start");
        click(&gui, &mut panel, &mut env, "Edge Gap X");
        let plan=panel.selection_layout.current(env.ctx).unwrap();
        assert_eq!(plan.bounds().len(),3);
        for pair in plan.bounds().windows(2) {
            assert!((pair[1].after.min.x-pair[0].after.max.x-2.).abs()<1e-8);
        }
        click(&gui, &mut panel, &mut env, "Frame Layout");
        assert_eq!(env.ctx.scene, original);
        click(&gui, &mut panel, &mut env, "Apply Layout");
        assert_eq!(env.ctx.history.len(),1);
        env.ctx.undo();
        assert_eq!(env.ctx.scene, original);
        env.ctx.scene.node_mut(NodeId(6)).unwrap().position.x=1.;
        let before=env.ctx.scene.clone();
        click(&gui, &mut panel, &mut env, "Distribute Edges X");
        assert_eq!(panel.selection_layout.current(env.ctx).unwrap().bounds().len(),3);
        click(&gui, &mut panel, &mut env, "Frame Layout");
        assert_eq!(env.ctx.scene,before);
        click(&gui, &mut panel, &mut env, "Apply Layout");
        assert!(env.ctx.scene.node(NodeId(6)).unwrap().position.x.abs()<1e-9);
        env.ctx.undo();assert_eq!(env.ctx.scene,before);
        env.ctx.scene.node_mut(NodeId(4)).unwrap().position.x-=2.;
        let before=env.ctx.scene.clone();
        click(&gui, &mut panel, &mut env, "Group Center X");
        let plan=panel.selection_layout.current(env.ctx).unwrap();
        assert_eq!(plan.bounds().len(),3);
        let (min,max)=plan.bounds().iter().fold((f64::INFINITY,f64::NEG_INFINITY),|(lo,hi),b|
            (lo.min(b.after.min.x),hi.max(b.after.max.x)));
        assert!((min+max).abs()<1e-8);
        click(&gui, &mut panel, &mut env, "Frame Layout");
        assert_eq!(env.ctx.scene,before);
        click(&gui, &mut panel, &mut env, "Cancel Layout");
        assert!(panel.selection_layout.current(env.ctx).is_none());
        click(&gui, &mut panel, &mut env, "Group Center X");
        click(&gui, &mut panel, &mut env, "Apply Layout");
        assert_eq!(env.ctx.history.len(),1);
        env.ctx.undo();assert_eq!(env.ctx.scene,before);
    }
}

#[cfg(test)]
mod gd6a_tests{
    use super::*;
    use crate::{application::{EditorContext,profile::EditorProfile},extension::registry::Registries,domain::asset::AssetTypeTable,infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
    use egui::{Event,Modifiers,PointerButton,RawInput};
    fn context(tag:&str)->(EditorContext,std::path::PathBuf){
        let root=std::env::temp_dir().join(format!("gd6a-{}-{tag}",std::process::id()));
        let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(root.join("assets")).unwrap();
        let paths=ProjectPaths{root:root.clone()};
        (EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100})),root)
    }
    fn close(a:Vec2,b:Vec2){assert!((a.x-b.x).abs()<1e-7&&(a.y-b.y).abs()<1e-7,"{a:?} != {b:?}");}
    #[test]
    fn rect_resize_keeps_opposite_corner_for_rotated_reflected_parent_and_snapped_size(){
        let parent=Affine2::from_trs(Vec2::new(34.,-5.),23.,Vec2::new(2.,0.7));
        let local=Affine2::from_trs(Vec2::new(11.,8.),40.,Vec2::new(-1.4,0.6));
        let world=parent.mul(&local);
        let anchor=Vec2::new(0.2,0.8);let size=Vec2::new(80.,40.);
        for signs in [Vec2::new(1.,1.),Vec2::new(-1.,1.),Vec2::new(1.,-1.),Vec2::new(-1.,-1.)]{
            let delta=direction(world,Vec2::new(signs.x*18.,signs.y*13.));
            let (next,shift)=resize_opposite_corner(world,parent,size,anchor,signs,delta,|x|(x/5.).round()*5.).unwrap();
            let opposite=|sz:Vec2|Vec2::new(sz.x*(if signs.x>0.{-anchor.x}else{1.-anchor.x}),sz.y*(if signs.y>0.{-anchor.y}else{1.-anchor.y}));
            let old=world.apply(opposite(size));let mut new_world=world;
            let world_shift=direction(parent,shift);new_world.tx+=world_shift.x;new_world.ty+=world_shift.y;
            close(new_world.apply(opposite(next)),old);assert_eq!(next,Vec2::new(100.,55.));
        }
        assert!(resize_opposite_corner(Affine2::from_trs(Vec2::default(),0.,Vec2::default()),parent,size,anchor,Vec2::new(1.,1.),Vec2::new(7.,5.),|x|x).is_none());
    }
    #[test]
    fn rulers_are_zoom_adaptive_and_degenerate_quads_never_capture_clicks(){
        for zoom in [0.05,0.5,1.,2.,20.]{let step=ruler_step(zoom).unwrap();assert!(step*f64::from(zoom)>=64.9&&step*f64::from(zoom)<=165.);}
        assert!(ruler_step(f32::NAN).is_none());
        assert!(!point_in_quad(pos2(2.,2.),&[pos2(0.,0.);4]));
        let diamond=[pos2(10.,0.),pos2(20.,10.),pos2(10.,20.),pos2(0.,10.)];
        assert!(point_in_quad(pos2(10.,10.),&diamond));assert!(!point_in_quad(pos2(2.,2.),&diamond));
    }
    #[test]
    fn stage_local_guides_are_parked_and_never_dirty_scene(){
        let (mut ctx,root)=context("guides");
        ctx.scene.create_node(ctx.scene.root,"N",None).unwrap();
        let scene=ctx.scene.clone();let id=ctx.active_scene_document_id();
        ctx.scene_guides_mut().add(GuideAxis::X,12.).unwrap();
        assert_eq!(ctx.scene,scene);assert!(ctx.history.is_empty());
        assert!(ctx.new_scene_document());assert!(ctx.scene_guides().lines().is_empty());
        ctx.scene_guides_mut().add(GuideAxis::Y,44.).unwrap();
        assert!(ctx.activate_scene_document(id));assert_eq!(ctx.scene_guides().lines()[0].value,12.);
        assert_eq!(ctx.scene,scene);assert!(ctx.history.is_empty());
        let _=std::fs::remove_dir_all(root);
    }
    #[test]
    fn actual_pointer_preview_release_undo_cancel_and_guide_drag(){
        let (mut ctx,root)=context("pointer");
        let n=ctx.scene.create_node(ctx.scene.root,"Mover",None).unwrap();ctx.selection.select_node(n);
        ctx.scene_guides_mut().rulers=false;
        let reg=Registries::default();let gui=egui::Context::default();
        let mut panel=ScenePanel{initialized:true,zoom:1.,..Default::default()};
        let frame=|ctx:&mut EditorContext,panel:&mut ScenePanel,events:Vec<Event>|{
            let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1000.,800.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
        };
        let button=|pos,pressed|Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
        for _ in 0..20{frame(&mut ctx,&mut panel,vec![]);}
        let start=panel.viewport_rect.unwrap().center();
        let before=ctx.scene.clone();
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(start),button(start,true)]);
        let end=start+vec2(40.,-15.);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(end)]);
        assert_eq!(ctx.scene,before);assert!(ctx.history.is_empty());
        assert!(panel.drag.as_ref().and_then(|d|d.preview.as_ref()).is_some_and(|s|s.node(n).unwrap().position==Vec3::new(40.,15.,0.)));
        frame(&mut ctx,&mut panel,vec![button(end,false)]);assert_eq!(ctx.history.len(),1);
        assert_eq!(ctx.scene.node(n).unwrap().position,Vec3::new(40.,15.,0.));ctx.undo();assert_eq!(ctx.scene,before);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(start),button(start,true)]);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(end)]);
        frame(&mut ctx,&mut panel,vec![Event::Key{key:egui::Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}]);
        frame(&mut ctx,&mut panel,vec![button(end,false)]);
        assert!(panel.drag.is_none());assert_eq!(ctx.scene,before);assert!(ctx.history.is_empty());
        // A separate graph edit while preview is open invalidates the capture.
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(start),button(start,true)]);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(end)]);
        assert!(panel.drag.is_some());
        assert!(ctx.execute(Box::new(SetNodeField::new(n,NodeField::Name("External edit".into())))));
        frame(&mut ctx,&mut panel,vec![button(end,false)]);
        assert!(panel.drag.is_none());assert_eq!(ctx.scene.node(n).unwrap().position,Vec3::ZERO);assert_eq!(ctx.history.len(),1);
        assert_eq!(ctx.scene.node(n).unwrap().name,"External edit");ctx.undo();assert_eq!(ctx.scene,before);
        ctx.scene_guides_mut().rulers=true;
        frame(&mut ctx,&mut panel,vec![]);
        let rect=panel.viewport_rect.unwrap();let begin=pos2(rect.center().x,rect.top()+10.);
        let end=rect.center()+vec2(0.,30.);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(begin),button(begin,true)]);
        frame(&mut ctx,&mut panel,vec![Event::PointerMoved(end)]);
        assert!(panel.guide_drag.is_some());assert!(ctx.scene_guides().lines().is_empty());
        frame(&mut ctx,&mut panel,vec![button(end,false)]);
        assert_eq!(ctx.scene_guides().lines().len(),1);assert_eq!(ctx.scene_guides().lines()[0].axis,GuideAxis::Y);assert!((ctx.scene_guides().lines()[0].value+30.).abs()<1e-6);
        assert_eq!(ctx.scene,before);assert!(ctx.history.is_empty());
        let _=std::fs::remove_dir_all(root);
    }
}

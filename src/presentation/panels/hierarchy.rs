//! Hierarchy panel: the node tree. Select, multi-select, rename, drag to reparent or
//! reorder, search, and a context menu built from node templates.

use std::collections::HashSet;

use egui::{Align2, FontId, Id, RichText, Sense, Ui, vec2};

use crate::application::{Selection, UiRequest};
use crate::domain::{Node, NodeId};
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::menus;
use crate::presentation::panels::assets::AssetDrag;
use crate::presentation::theme;

/// Drag payload for nodes (also accepted by node-reference fields in the inspector).
#[derive(Clone, Copy, Debug)]
pub struct NodeDrag(pub NodeId);

#[derive(Default)]
pub struct HierarchyPanel {
    collapsed: HashSet<NodeId>,
    renaming: Option<(NodeId, String, bool)>,
    filter: String,
}

enum Drop {
    Before(NodeId),
    After(NodeId),
    Inside(NodeId),
}

const ROW_H: f32 = 20.0;
const INDENT: f32 = 14.0;

impl Panel for HierarchyPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        for r in std::mem::take(&mut env.ctx.ui_requests) {
            match r {
                UiRequest::RenameNode(n) => {
                    if !env.ctx.editor_can_select(n){continue;}
                    let name = env
                        .ctx
                        .scene
                        .node(n)
                        .map(|x| x.name.clone())
                        .unwrap_or_default();
                    self.renaming = Some((n, name, true));
                }
                other => env.ctx.ui_requests.push(other),
            }
        }
        ui.horizontal(|ui| {
            if ui.small_button("Library").on_hover_text("Reusable Scene/Prefab Content").clicked(){env.ctx.post("open-panel",serde_json::json!({"panel":"reusable-content"}));}
            if ui.small_button("Batch…").on_hover_text("Batch Rename, Duplicate, Reparent").clicked(){env.ctx.post("open-hierarchy-batch",serde_json::json!({}));}
            ui.menu_button(RichText::new("+").strong(), |ui| {
                menus::create_node_menu(ui, env.ctx)
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Search nodes (t:Sprite filters by component)")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.horizontal_wrapped(|ui|super::node_authoring::toolbar(ui,env.ctx,true));
        ui.separator();
        if let Some(url) = env.ctx.prefab_edit_url().map(str::to_owned) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Prefab").strong()).on_hover_text(&url);
                if ui.button("Save").clicked() {
                    env.ctx.post("save-prefab-edit",serde_json::json!({}));
                }
                if ui.button("Exit").clicked() {
                    env.ctx.post("exit-prefab-edit",serde_json::json!({}));
                }
            });
            ui.separator();
        }
        // A pinged node (from an Inspector reference): open its parents so it shows.
        if let Some((n, age)) = crate::presentation::ping::current_node_ping(ui.ctx())
            && age < 0.1
        {
            let mut up = env.ctx.scene.node(n).and_then(|x| x.parent);
            while let Some(p) = up {
                self.collapsed.remove(&p);
                up = env.ctx.scene.node(p).and_then(|x| x.parent);
            }
        }
        let mut drop: Option<(NodeId, Drop)> = None;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let root = env.ctx.scene.root;
                let editing = env.ctx.prefab_edit_url().is_some();
                let scene_name = if editing {
                    env.ctx.scene.node(root).map(|n| n.name.clone()).unwrap_or_default()
                } else {
                    env.ctx.scene.name.clone()
                };
                let dirty = if env.ctx.history.is_dirty() { " *" } else { "" };
                let resp = ui.horizontal(|ui|{
                    let response=ui.add(egui::Label::new(RichText::new(format!("🎬 {scene_name}{dirty}")).strong()).sense(Sense::click()));
                    if editing {
                        let flags=env.ctx.editor_node_flags(root);
                        if ui.small_button(if flags.hidden_local{"Show"}else{"Hide"}).clicked(){post_flag(env.ctx,root,false,!flags.hidden_local);}
                        if ui.small_button(if flags.locked_local{"Unlock"}else{"Lock"}).clicked(){post_flag(env.ctx,root,true,!flags.locked_local);}
                    }
                    response
                }).inner;
                if editing && resp.clicked() && env.ctx.editor_can_select(root) {
                    env.ctx.selection.select_node(root);
                }
                resp.context_menu(|ui| menus::create_node_menu(ui, env.ctx));
                if let Some(p) = crate::presentation::dnd::released::<NodeDrag>(&resp) {
                    drop = Some((p.0, Drop::Inside(root)));
                }
                if let Some(a) = crate::presentation::dnd::released::<AssetDrag>(&resp) {
                    drop_asset(env, &a.0, None);
                }
                let kids = env
                    .ctx
                    .scene
                    .node(root)
                    .map(|n| n.children.clone())
                    .unwrap_or_default();
                let filter = self.filter.to_lowercase();
                for k in kids {
                    self.row(ui, env, k, 1, &filter, &mut drop);
                }
                // Empty space: click clears the selection, dropping moves to the end of the root.
                // The visible space under the last row (a scroll area's own size can be unbounded).
                let top = ui.cursor().min;
                let rest_rect = egui::Rect::from_min_max(
                    top,
                    egui::pos2(
                        ui.clip_rect().right().max(top.x + 40.0),
                        ui.clip_rect().bottom().max(top.y + 30.0),
                    ),
                );
                let rest = ui.allocate_rect(rest_rect, Sense::click());
                if rest.clicked() {
                    env.ctx.selection.clear();
                }
                rest.context_menu(|ui| menus::create_node_menu(ui, env.ctx));
                if let Some(p) = crate::presentation::dnd::released::<NodeDrag>(&rest) {
                    drop = Some((p.0, Drop::Inside(root)));
                }
                if let Some(a) = crate::presentation::dnd::released::<AssetDrag>(&rest) {
                    drop_asset(env, &a.0, None);
                }
                if rest
                    .dnd_hover_payload::<AssetDrag>()
                    .is_some_and(|a| droppable(env, &a.0))
                {
                    ui.painter().rect_stroke(
                        rest.rect.shrink(2.0),
                        3.0,
                        (1.0, theme::palette(ui).focus),
                        egui::StrokeKind::Inside,
                    );
                }
            });
        if let Some((dragged, target)) = drop {
            self.apply_drop(env, dragged, target);
        }
    }
}

impl HierarchyPanel {
    fn matches(&self, env: &PanelEnv, id: NodeId, filter: &str) -> bool {
        let q = crate::application::search::SearchQuery::parse(filter);
        if q.is_empty() {
            return true;
        }
        env.ctx
            .scene
            .descendants(id)
            .iter()
            .filter_map(|d| env.ctx.scene.node(*d))
            .any(|n| q.matches_node(n))
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        env: &mut PanelEnv,
        id: NodeId,
        depth: usize,
        filter: &str,
        drop: &mut Option<(NodeId, Drop)>,
    ) {
        if !self.matches(env, id, filter) {
            return;
        }
        let Some(node) = env.ctx.scene.node(id).cloned() else {
            return;
        };
        let selected = env.ctx.selection.is_node_selected(id);
        let has_kids = !node.children.is_empty();
        let open = !self.collapsed.contains(&id) || !filter.is_empty();
        let active = env.ctx.scene.active_in_hierarchy(id);
        let flags=env.ctx.editor_node_flags(id);
        let selectable=env.ctx.editor_can_select(id);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(210.0), ROW_H),Sense::hover());
        let content=egui::Rect::from_min_max(rect.min,egui::pos2(rect.right()-80.,rect.bottom()));
        let resp=ui.interact(content,Id::unique(("hier-row",id.0)),Sense::click_and_drag());
        let pal = theme::palette(ui);
        if selected {
            ui.painter().rect_filled(rect, 0.0, pal.selection);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, pal.hover);
        }
        if let Some((n, age)) = crate::presentation::ping::current_node_ping(ui.ctx())
            && n == id
        {
            let alpha = ((1.0 - age / 2.0) * 120.0) as u8;
            ui.painter().rect_filled(
                rect,
                2.0,
                egui::Color32::from_rgba_unmultiplied(255, 200, 60, alpha),
            );
            if age < 0.1 {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
            ui.ctx().request_repaint();
        }
        let x0 = rect.left() + depth as f32 * INDENT;
        // Expand arrow.
        if has_kids {
            let arrow = rect.left_top() + vec2(x0 - rect.left() - 12.0, 0.0);
            let arect = egui::Rect::from_min_size(arrow, vec2(12.0, ROW_H));
            let ar = ui.interact(arect, Id::unique(("hier-arrow", id.0)), Sense::click());
            theme::tree_arrow(ui.painter(), arect.center(), open, pal.text_weak);
            if ar.clicked() {
                if open {
                    self.collapsed.insert(id);
                } else {
                    self.collapsed.remove(&id);
                }
            }
        }
        let icon = node_icon(&node);
        // Prefab instances are blue, like Unity and the original.
        let prefab_blue = egui::Color32::from_rgb(110, 170, 255);
        let color = match (active && selectable, node.prefab.is_some()) {
            (true, true) => prefab_blue,
            (false, true) => prefab_blue.gamma_multiply(0.55),
            (true, false) => pal.text,
            (false, false) => pal.text_weak,
        };
        ui.painter().text(
            egui::pos2(x0 + 2.0, rect.center().y),
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(12.0),
            pal.icon,
        );

        if !selectable && self.renaming.as_ref().is_some_and(|(n,_,_)|*n==id){self.renaming=None;}
        let renaming_this = matches!(&self.renaming, Some((n, _, _)) if *n == id);
        if renaming_this {
            let edit_rect = egui::Rect::from_min_max(
                egui::pos2(x0 + 18.0, rect.top() + 1.0),
                egui::pos2(content.right().max(x0+22.0) - 4.0, rect.bottom() - 1.0),
            );
            let (_, text, first) = self.renaming.as_mut().expect("checked");
            let te = ui.put(edit_rect, egui::TextEdit::singleline(text));
            if *first {
                te.request_focus();
                *first = false;
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if esc {
                self.renaming = None;
            } else if te.lost_focus() || enter {
                let (_, text, _) = self.renaming.take().expect("checked");
                if !text.trim().is_empty() && text != node.name {
                    env.ctx
                        .execute(Box::new(crate::application::commands::SetNodeField::new(
                            id,
                            crate::application::commands::NodeField::Name(text.trim().to_owned()),
                        )));
                }
            }
        } else {
            ui.painter().with_clip_rect(content.intersect(ui.clip_rect())).text(
                egui::pos2(x0 + 18.0, rect.center().y),
                Align2::LEFT_CENTER,
                if env.ctx.stage_is_variant(){format!("{} {}",node.name,if env.ctx.stage_node_inherited(id){"[base]"}else{"[local]"})}else{node.name.clone()},
                FontId::proportional(12.5),
                color,
            );
        }

        // Separate row buttons from the node hit area: toggling a flag never
        // selects the row, and hidden/locked rows always remain reachable.
        let icon=|i:f32|egui::Rect::from_min_size(egui::pos2(rect.right()-80.+i,rect.top()+1.),vec2(38.,ROW_H-2.));
        let eye=ui.put(icon(0.),egui::Button::new(if flags.hidden_local{"Show"}else if flags.hidden{"H↑"}else{"Hide"}).small())
            .on_hover_text(if flags.hidden&&!flags.hidden_local{"Hidden by ancestor; click ancestor Show to restore"}else{"Toggle editor-only visibility"});
        let lock=ui.put(icon(40.),egui::Button::new(if flags.locked_local{"Unlock"}else if flags.locked{"L↑"}else{"Lock"}).small())
            .on_hover_text(if flags.locked&&!flags.locked_local{"Locked by ancestor; unlock ancestor to edit"}else{"Toggle editor-only lock"});
        #[cfg(test)]
        ui.ctx().data_mut(|d|{
            d.insert_temp(Id::new(("editor-node-hide",id.0)),eye.rect);
            d.insert_temp(Id::new(("editor-node-lock",id.0)),lock.rect);
        });
        if eye.clicked(){post_flag(env.ctx,id,false,!flags.hidden_local);}
        if lock.clicked(){post_flag(env.ctx,id,true,!flags.locked_local);}

        // Interaction.
        if selectable && resp.clicked() {
            let m = ui.input(|i| i.modifiers);
            if m.command || m.ctrl {
                env.ctx.selection.toggle_node(id);
            } else if m.shift {
                self.select_range(env, id);
            } else {
                env.ctx.selection.select_node(id);
            }
        }
        if selectable && resp.double_clicked() {
            self.renaming = Some((id, node.name.clone(), true));
        }
        if selectable{resp.dnd_set_drag_payload(NodeDrag(id));}
        resp.context_menu(|ui| {
            if !selectable {ui.label("Node is hidden, locked, isolated out or filtered. Use its row controls.");return;}
            if !env.ctx.selection.is_node_selected(id) {
                env.ctx.selection.select_node(id);
            }
            menus::node_context_menu(ui, env.ctx, env.reg);
            if ui.button("Rename").clicked() {
                if env.ctx.selection.nodes().len()>1{env.ctx.post("open-hierarchy-batch",serde_json::json!({}));}else{self.renaming=Some((id,node.name.clone(),true));}
                ui.close();
            }
            ui.separator();
            if ui
                .button("Create Prefab")
                .on_hover_text("Save this node as a prefab in Assets (or drag it onto a folder)")
                .clicked()
            {
                env.ctx.create_prefab(id, "db://assets");
                ui.close();
            }
            if let Some(root) = env.ctx.prefab_root_of(id) {
                ui.menu_button("Prefab", |ui| {
                    prefab_actions(ui, env, root);
                    ui.separator();
                    if ui
                        .button("Create Prefab Variant")
                        .on_hover_text("Save this instance's changes as a variant of its prefab")
                        .clicked()
                    {
                        env.ctx.create_variant_from_instance(root, "db://assets");
                        ui.close();
                    }
                });
            }
        });
        // Scripts dropped on a node add their component; prefabs go inside it.
        if selectable && let Some(a) = crate::presentation::dnd::released::<AssetDrag>(&resp) {
            drop_asset(env, &a.0, Some(id));
        }
        if selectable && resp
            .dnd_hover_payload::<AssetDrag>()
            .is_some_and(|a| droppable(env, &a.0))
        {
            ui.painter()
                .rect_stroke(rect, 2.0, (1.5, pal.focus), egui::StrokeKind::Inside);
        }

        // Drop indicator.
        if selectable && let Some(p) = resp.dnd_hover_payload::<NodeDrag>()
            && p.0 != id
            && let Some(pos) = ui.ctx().pointer_hover_pos()
        {
            let t = (pos.y - rect.top()) / rect.height();
            let line = |y: f32| [egui::pos2(x0, y), egui::pos2(rect.right(), y)];
            if t < 0.25 {
                ui.painter()
                    .line_segment(line(rect.top()), (2.0, pal.focus));
            } else if t > 0.75 {
                ui.painter()
                    .line_segment(line(rect.bottom()), (2.0, pal.focus));
            } else {
                ui.painter()
                    .rect_stroke(rect, 2.0, (1.5, pal.focus), egui::StrokeKind::Inside);
            }
        }
        if selectable && let Some(p) = crate::presentation::dnd::released::<NodeDrag>(&resp)
            && let Some(pos) = ui.ctx().pointer_interact_pos()
        {
            let t = (pos.y - rect.top()) / rect.height();
            let d = if t < 0.25 {
                Drop::Before(id)
            } else if t > 0.75 && !(has_kids && open) {
                Drop::After(id)
            } else {
                Drop::Inside(id)
            };
            *drop = Some((p.0, d));
        }

        if has_kids && open {
            for k in node.children.clone() {
                self.row(ui, env, k, depth + 1, filter, drop);
            }
        }
    }

    /// Shift-click: select every visible node between the last selected and this one.
    fn select_range(&self, env: &mut PanelEnv, to: NodeId) {
        let from = env.ctx.selection.nodes().last().copied();
        fn append(panel:&HierarchyPanel,env:&PanelEnv,id:NodeId,filter:&str,order:&mut Vec<NodeId>){
            if !panel.matches(env,id,filter){return;}
            if env.ctx.editor_can_select(id){order.push(id);}
            if (!panel.collapsed.contains(&id)||!filter.is_empty())&&let Some(node)=env.ctx.scene.node(id){
                for child in &node.children{append(panel,env,*child,filter,order);}
            }
        }
        let mut order=Vec::new();
        let filter=self.filter.to_lowercase();
        if let Some(root)=env.ctx.scene.node(env.ctx.scene.root){
            for child in &root.children{append(self,env,*child,&filter,&mut order);}
        }
        let (Some(a), Some(b)) = (
            from.and_then(|f| order.iter().position(|x| *x == f)),
            order.iter().position(|x| *x == to),
        ) else {
            env.ctx.selection.select_node(to);
            return;
        };
        let (lo, hi) = (a.min(b), a.max(b));
        env.ctx
            .selection
            .set(Selection::Nodes(order[lo..=hi].to_vec()));
    }

    fn apply_drop(&mut self, env: &mut PanelEnv, dragged: NodeId, target: Drop) {
        if !env.ctx.editor_can_select(dragged){return;}
        let scene = &env.ctx.scene;
        // Dragging one of several selected nodes moves all of them.
        let moving: Vec<NodeId> = if env.ctx.selection.is_node_selected(dragged) {
            env.ctx.selected_roots()
        } else {
            vec![dragged]
        };
        let (parent, index) = match target {
            Drop::Inside(p) => (p, scene.node(p).map(|n| n.children.len()).unwrap_or(0)),
            Drop::Before(t) => (
                scene.node(t).and_then(|n| n.parent).unwrap_or(scene.root),
                scene.index_in_parent(t).unwrap_or(0),
            ),
            Drop::After(t) => (
                scene.node(t).and_then(|n| n.parent).unwrap_or(scene.root),
                scene.index_in_parent(t).unwrap_or(0) + 1,
            ),
        };
        use crate::application::hierarchy_edit::{HierarchyEditPlan,HierarchyDestination};
        match HierarchyEditPlan::prepare_move(env.ctx,&moving,HierarchyDestination{parent,index})
            .and_then(|plan|plan.apply(env.ctx)){
            Ok(count)=>{if count>0{self.collapsed.remove(&parent);}},
            Err(error)=>env.ctx.console.warn(error),
        }
    }
}

fn post_flag(ctx:&mut crate::application::EditorContext,id:NodeId,lock:bool,value:bool){
    ctx.post(if lock{"set-editor-node-locked"}else{"set-editor-node-hidden"},
        serde_json::json!({"epoch":ctx.scene_document_epoch(),"id":id.0,"value":value}));
}

/// Prefab instance actions (Hierarchy menu and Inspector bar share them).
pub fn prefab_actions(ui: &mut Ui, env: &mut PanelEnv, root: NodeId) {
    let link = env.ctx.scene.node(root).and_then(|n| n.prefab.clone());
    if ui.button("Select Prefab Asset").clicked() {
        if let Some(l) = &link {
            let url = env
                .ctx
                .asset(&l.asset)
                .map(|a| a.url.clone())
                .unwrap_or_else(|| l.url.clone());
            crate::presentation::ping::ping_asset(ui.ctx(), &url);
        }
        ui.close();
    }
    if ui
        .button("Apply")
        .on_hover_text("Write this instance into the prefab (other instances update)")
        .clicked()
    {
        env.ctx.apply_prefab(root);
        ui.close();
    }
    if ui
        .button("Revert")
        .on_hover_text("Throw away this instance's changes")
        .clicked()
    {
        env.ctx.revert_prefab(root);
        ui.close();
    }
    if ui
        .button("Unlink")
        .on_hover_text("Make these plain nodes")
        .clicked()
    {
        env.ctx.unlink_prefab(root);
        ui.close();
    }
}

/// Assets the Hierarchy takes: prefabs and scripts.
fn droppable(env: &PanelEnv, uuid: &str) -> bool {
    env.ctx
        .asset(uuid)
        .is_some_and(|a| a.asset_type == "prefab" || a.asset_type == "script")
}

/// An asset dropped on the tree (Unity): a prefab is placed under `on` (or the scene root); a
/// script adds its component to `on`, or makes a new node with it when dropped on empty space.
fn drop_asset(env: &mut PanelEnv, uuid: &str, on: Option<NodeId>) {
    match env.ctx.asset(uuid).map(|a| a.asset_type.clone()) {
        Some(t) if t == "prefab" => {
            let parent = on.unwrap_or(env.ctx.scene.root);
            env.ctx.instantiate_prefab(uuid, Some(parent), None);
        }
        Some(t) if t == "script" => {
            env.ctx.drop_script(uuid, on);
        }
        Some(t) => env
            .ctx
            .console
            .log(format!("A '{t}' asset can't be placed in the Hierarchy")),
        None => {}
    }
}

/// A glyph per node, chosen by its most telling component.
pub fn node_icon(n: &Node) -> &'static str {
    const ICONS: &[(&str, &str)] = &[
        ("cc.Camera", "🎥"),
        ("cc.Canvas", "▣"),
        ("cc.DirectionalLight", "☀"),
        ("cc.Label", "T"),
        ("cc.Button", "⏺"),
        ("cc.Sprite", "🖼"),
        ("cc.Graphics", "✏"),
        ("cc.MeshRenderer", "◆"),
        ("cc.ParticleSystem2D", "✨"),
    ];
    ICONS
        .iter()
        .find(|(t, _)| n.component(t).is_some())
        .map(|(_, i)| *i)
        .unwrap_or(if n.components.is_empty() {
            "○"
        } else {
            "●"
        })
}

#[cfg(test)]
#[test]
fn hierarchy_row_buttons_route_editor_visibility_and_lock_without_selecting_row(){
    use crate::{application::messages::{MessageRouter,register_builtin},
        extension::registry::Registries,
        infrastructure::layout_save_fixture::LayoutSaveFixture};
    use egui::{Event,PointerButton,RawInput,Rect,Pos2,Modifiers};
    let fixture=LayoutSaveFixture::new();
    let mut ctx=fixture.open();let original=ctx.scene.clone();
    let mut panel=HierarchyPanel::default();let reg=Registries::default();
    let mut router=MessageRouter::default();register_builtin(&mut router);
    let gui=egui::Context::default();
    let frame=|ctx:&mut crate::application::EditorContext,panel:&mut HierarchyPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(500.,650.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));
        out.textures_delta.clear();
        router.pump(ctx);
    };
    let click=|ctx:&mut crate::application::EditorContext,panel:&mut HierarchyPanel,key:&str,node:NodeId|{
        frame(ctx,panel,vec![]);frame(ctx,panel,vec![]);
        let pos=gui.data(|d|d.get_temp::<Rect>(Id::new((key,node.0)))).unwrap().center();
        frame(ctx,panel,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{
            frame(ctx,panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);
        }
        frame(ctx,panel,vec![]);
    };
    let left=NodeId(4);let center=NodeId(6);
    ctx.selection.select_node(center);
    click(&mut ctx,&mut panel,"editor-node-hide",left);
    assert!(ctx.editor_node_hidden(left));
    assert_eq!(ctx.selection.nodes(),&[center]);
    click(&mut ctx,&mut panel,"editor-node-hide",left);
    assert!(!ctx.editor_node_hidden(left));
    click(&mut ctx,&mut panel,"editor-node-lock",center);
    assert!(ctx.editor_node_locked(center));
    assert!(ctx.selection.nodes().is_empty());
    click(&mut ctx,&mut panel,"editor-node-lock",center);
    assert!(!ctx.editor_node_locked(center));
    assert_eq!(ctx.scene,original);
    assert!(!ctx.history.is_dirty());
}

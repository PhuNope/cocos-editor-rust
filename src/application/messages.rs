//! Message routing (the original's `Editor.Message`): menus, shortcuts, buttons and
//! extensions all talk by message name, never by calling each other directly. Any number of
//! handlers can listen to a name, so extensions can extend built-in behaviour.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::{Value as Json, json};

use super::context::{EditorContext, Message, UiRequest};
use crate::domain::NodeId;

pub type Handler = Rc<dyn Fn(&mut EditorContext, &Json)>;

#[derive(Default, Clone)]
pub struct MessageRouter {
    routes: BTreeMap<String, Vec<(String, Handler)>>,
}

impl MessageRouter {
    pub fn register(&mut self, name: &str, owner: &str, handler: Handler) {
        self.routes
            .entry(name.to_owned())
            .or_default()
            .push((owner.to_owned(), handler));
    }

    pub fn on(&mut self, name: &str, owner: &str, f: impl Fn(&mut EditorContext, &Json) + 'static) {
        self.register(name, owner, Rc::new(f));
    }

    /// Drop every handler an owner registered.
    pub fn remove_owner(&mut self, owner: &str) {
        for hs in self.routes.values_mut() {
            hs.retain(|(o, _)| o != owner);
        }
        self.routes.retain(|_, hs| !hs.is_empty());
    }

    pub fn has(&self, name: &str) -> bool {
        self.routes.contains_key(name)
    }

    /// Message names with the extensions that listen to each.
    pub fn listing(&self) -> Vec<(String, Vec<String>)> {
        self.routes
            .iter()
            .map(|(k, v)| (k.clone(), v.iter().map(|(o, _)| o.clone()).collect()))
            .collect()
    }

    pub fn dispatch(&self, ctx: &mut EditorContext, msg: &Message) -> bool {
        match self.routes.get(&msg.name) {
            Some(hs) => {
                for (_, h) in hs.clone() {
                    h(ctx, &msg.args);
                }
                true
            }
            None => {
                ctx.console
                    .warn(format!("No handler for message '{}'", msg.name));
                false
            }
        }
    }

    /// Deliver every queued message, including ones handlers post while running.
    pub fn pump(&self, ctx: &mut EditorContext) {
        let mut guard = 0;
        while let Some(m) = ctx.next_message() {
            self.dispatch(ctx, &m);
            guard += 1;
            if guard > 1000 {
                ctx.console
                    .error("Message loop stopped: more than 1000 messages in one frame");
                break;
            }
        }
    }
}

fn str_arg<'a>(args: &'a Json, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Json::as_str)
        .or_else(|| args.as_str())
}

fn prefab_field_arg(args: &Json) -> Option<(NodeId, crate::domain::prefab::PrefabField)> {
    use crate::domain::prefab::PrefabField;
    let node = NodeId(args.get("node")?.as_u64()?);
    let field = match args.get("field")?.as_str()? {
        "name" => PrefabField::Name,
        "active" => PrefabField::Active,
        "position" => PrefabField::Position,
        "rotation" => PrefabField::Rotation,
        "scale" => PrefabField::Scale,
        "layer" => PrefabField::Layer,
        "tag" => PrefabField::Tag,
        "prop" => PrefabField::ComponentProp {
            type_id: args.get("type")?.as_str()?.to_owned(),
            nth: args.get("nth")?.as_u64()? as usize,
            name: args.get("name")?.as_str()?.to_owned(),
        },
        _ => return None,
    };
    Some((node, field))
}

/// The editor's own messages. Names follow the original's package manifests.
pub fn register_builtin(r: &mut MessageRouter) {
    const O: &str = "editor";
    r.on("undo", O, |c, _| c.undo());
    r.on("redo", O, |c, _| c.redo());
    r.on("save-scene", O, |c, _| c.save_scene());
    r.on("save-as-scene", O, |c, _| { c.save_active_scene_document(true); });
    r.on("save-all-scenes", O, |c, _| { c.save_all_scene_documents(); });
    r.on("load-empty-scene", O, |c, _| { c.new_scene_document(); });
    r.on("close-active-scene", O, |c, _| { if c.prefab_edit_url().is_some(){c.request_close_prefab(false);}else{c.request_close_scene_document(c.active_scene_document_id());} });
    r.on("close-other-scenes", O, |c, a| {
        let id = a.get("id").and_then(Json::as_u64).map(super::context::SceneDocumentId)
            .unwrap_or_else(|| c.active_scene_document_id());
        c.request_close_other_scenes(id);
    });
    r.on("reopen-closed-scene", O, |c, _| { c.reopen_last_closed_scene(); });
    r.on("resolve-scene-close", O, |c, a| {
        use super::context::SceneCloseDecision;
        let Some(token)=a.get("token").and_then(Json::as_u64) else {return};
        let decision=match a.get("decision").and_then(Json::as_str) {
            Some("save")=>SceneCloseDecision::Save,
            Some("discard")=>SceneCloseDecision::Discard,
            Some("cancel")=>SceneCloseDecision::Cancel,
            _=>return,
        };
        c.resolve_scene_close(token,decision);
    });
    r.on("command-palette", O, |c, _| c.ui_requests.push(UiRequest::OpenPalette(super::palette::PaletteMode::Commands)));
    r.on("quick-open", O, |c, _| c.ui_requests.push(UiRequest::OpenPalette(super::palette::PaletteMode::QuickOpen)));
    r.on("create-node-palette", O, |c, _| c.ui_requests.push(UiRequest::OpenPalette(super::palette::PaletteMode::CreateNode)));
    r.on("add-component-palette", O, |c, _| c.ui_requests.push(UiRequest::OpenPalette(super::palette::PaletteMode::AddComponent)));
    r.on("palette-create-node", O, |c, a| {
        if let Err(reason)=super::palette::create_node(c,a){c.console.warn(reason);}
    });
    r.on("palette-add-component", O, |c, a| {
        if let Err(reason)=super::palette::add_component(c,a){c.console.warn(reason);}
    });
    r.on("quick-open-asset", O, |c, a| {
        if let Err(reason)=super::palette::open_asset(c,a) {c.console.warn(format!("Quick Open: {reason}"));}
    });
    r.on("check-scene-files",O,|c,_|c.check_all_scene_files());
    r.on("save-scene-document-copy",O,|c,a|{
        if let Some(id)=a.get("id").and_then(Json::as_u64){c.save_scene_document_copy(super::context::SceneDocumentId(id));}
    });
    r.on("reload-scene-document",O,|c,a|{
        if let Ok(review)=serde_json::from_value::<super::context::SceneReloadReview>(a.clone()){c.reload_scene_document(review);}
    });
    r.on("capture-scene-recovery",O,|c,_|{c.capture_scene_recovery();});
    r.on("restore-scene-recovery",O,|c,a|{
        if let Some(key)=str_arg(a,"key"){c.restore_scene_recovery(key);}
    });
    r.on("delete-scene-recovery",O,|c,a|{
        if let Some(key)=str_arg(a,"key"){c.delete_scene_recovery(key);}
    });
    r.on("open-scene-document", O, |c, a| {
        if let Some(url) = str_arg(a, "url") { c.open_scene_document(url); }
    });
    r.on("activate-scene-document", O, |c, a| {
        if let Some(id) = a.get("id").and_then(Json::as_u64) {
            c.activate_scene_document(super::context::SceneDocumentId(id));
        }
    });
    r.on("close-scene-document", O, |c, a| {
        if let Some(id) = a.get("id").and_then(Json::as_u64) {
            c.request_close_scene_document(super::context::SceneDocumentId(id));
        }
    });
    r.on("open-scene", O, |c, a| {
        if let Some(u) = str_arg(a, "url") {
            if c.open_scene_document(u){c.remember_asset_url(u);}
        }
    });
    r.on("edit-prefab", O, |c, a| {
        if let Some(u) = str_arg(a, "url") {
            if c.enter_prefab_edit(u){c.remember_asset_url(u);}
        }
    });
    r.on("save-prefab-edit", O, |c, _| c.save_prefab_edit());
    r.on("exit-prefab-edit", O, |c, _| {c.request_close_prefab(false);});
    r.on("resolve-prefab-close", O, |c, a| {
        use super::context::SceneCloseDecision;
        let Some(token)=a.get("token").and_then(Json::as_u64) else{return};
        let decision=match a.get("decision").and_then(Json::as_str){
            Some("save")=>SceneCloseDecision::Save,
            Some("discard")=>SceneCloseDecision::Discard,
            Some("cancel")=>SceneCloseDecision::Cancel,
            _=>return,
        };
        c.resolve_prefab_close(token,decision);
    });
    r.on("set-scene-reference",O,|c,a|{
        if let (Some(id),Some(visible))=(a.get("id").and_then(Json::as_u64),a.get("visible").and_then(Json::as_bool)){
            c.set_scene_reference(super::context::SceneDocumentId(id),visible);
        }
    });
    r.on("apply-prefab-field", O, |c, a| {
        if let Some((node, field)) = prefab_field_arg(a) {
            c.apply_prefab_field(node, field);
        }
    });
    r.on("revert-prefab-field", O, |c, a| {
        if let Some((node, field)) = prefab_field_arg(a) {
            c.revert_prefab_field(node, field);
        }
    });
    r.on("remove-node", O, |c, _| c.delete_selected());
    r.on("delete", O, |c, _| c.delete_selected());
    r.on("duplicate-node", O, |c, _| c.duplicate_selected());
    r.on("copy-node", O, |c, _| c.copy_selected());
    r.on("cut-node", O, |c, _| c.cut_selected());
    r.on("paste-node", O, |c, _| c.paste(false));
    r.on("paste-as-child", O, |c, _| c.paste(true));
    r.on("set-editor-node-hidden",O,|c,a|{
        if a.get("epoch").and_then(Json::as_u64)!=Some(c.scene_document_epoch()){return;}
        if let (Some(id),Some(value))=(a.get("id").and_then(Json::as_u64),a.get("value").and_then(Json::as_bool)){
            c.set_editor_node_hidden(NodeId(id),value);
        }
    });
    r.on("set-editor-node-locked",O,|c,a|{
        if a.get("epoch").and_then(Json::as_u64)!=Some(c.scene_document_epoch()){return;}
        if let (Some(id),Some(value))=(a.get("id").and_then(Json::as_u64),a.get("value").and_then(Json::as_bool)){
            c.set_editor_node_locked(NodeId(id),value);
        }
    });
    r.on("set-editor-selection-filter",O,|c,a|{
        if a.get("epoch").and_then(Json::as_u64)!=Some(c.scene_document_epoch()){return;}
        if let Some(filter)=a.get("filter").and_then(Json::as_str).and_then(super::context::EditorSelectionFilter::from_key){
            c.set_editor_selection_filter(filter);
        }
    });
    for (message,action) in [
        ("hide-editor-selection",EditorContext::hide_editor_selection as fn(&mut EditorContext)),
        ("lock-editor-selection",EditorContext::lock_editor_selection),
        ("clear-editor-isolate",EditorContext::clear_editor_isolate),
        ("show-all-editor-nodes",EditorContext::show_all_editor_nodes),
        ("unlock-all-editor-nodes",EditorContext::unlock_all_editor_nodes),
    ]{
        r.on(message,O,move|c,a|{
            if a.get("epoch").and_then(Json::as_u64)==Some(c.scene_document_epoch()){action(c);}
        });
    }
    r.on("isolate-editor-selection",O,|c,a|{
        if a.get("epoch").and_then(Json::as_u64)==Some(c.scene_document_epoch()){c.isolate_editor_selection();}
    });
    r.on("select-all-nodes", O, |c, _| {
        let all: Vec<NodeId> = c
            .scene
            .nodes()
            .map(|n| n.id)
            .filter(|n| (*n != c.scene.root||c.prefab_edit_url().is_some())&&c.editor_can_select(*n))
            .collect();
        c.selection.set(super::selection::Selection::Nodes(all));
    });
    r.on("select-clear", O, |c, _| c.selection.clear());
    r.on("rename-node", O, |c, _| {
        if c.selection.nodes().len()>1{
            c.ui_requests.push(UiRequest::OpenPanel("hierarchy-batch".into()));
        }else if let Some(n) = c.selection.nodes().first().copied().filter(|n|c.editor_can_select(*n)) {
            c.ui_requests.push(UiRequest::RenameNode(n));
        }
    });
    r.on("group-selected",O,|c,_|{
        match super::hierarchy_edit::HierarchyEditPlan::prepare_group(c).and_then(|p|p.apply(c)){
            Ok(n)=>c.console.info(format!("Grouped {n} branches")),Err(e)=>c.console.warn(e)
        }
    });
    r.on("ungroup-selected",O,|c,_|{
        match super::hierarchy_edit::HierarchyEditPlan::prepare_ungroup(c).and_then(|p|p.apply(c)){
            Ok(n)=>c.console.info(format!("Ungrouped {n} branches")),Err(e)=>c.console.warn(e)
        }
    });
    r.on("reusable-content-action",O,|c,a|{
        if a.get("epoch").and_then(Json::as_u64)!=Some(c.scene_document_epoch()){return;}
        if let (Some(url),Some(uuid),Some(action))=(a.get("url").and_then(Json::as_str),
            a.get("uuid").and_then(Json::as_str),a.get("action").and_then(Json::as_str)){
            c.reusable_content_action(url,uuid,action);
        }
    });
    r.on("open-hierarchy-batch",O,|c,_|{
        c.ui_requests.push(UiRequest::OpenPanel("hierarchy-batch".into()));
    });
    r.on("create-node", O, |c, a| {
        let t = str_arg(a, "template").unwrap_or("empty").to_owned();
        c.create_from_template(&t, None);
    });
    r.on("add-component", O, |c, a| {
        if let Some(t) = str_arg(a, "type").map(str::to_owned) {
            for n in c.selection.nodes().to_vec() {
                c.add_component(n, &t);
            }
        }
    });
    r.on("toggle-active-selected-node", O, |c, _| {
        let cmds: Vec<Box<dyn super::commands::Command>> = c
            .selection
            .nodes()
            .iter()
            .filter_map(|n| c.scene.node(*n))
            .map(|n| {
                Box::new(super::commands::SetNodeField::new(
                    n.id,
                    super::commands::NodeField::Active(!n.active),
                )) as Box<dyn super::commands::Command>
            })
            .collect();
        if !cmds.is_empty() {
            c.execute(Box::new(super::commands::Batch::new("Toggle active", cmds)));
        }
    });
    r.on("refresh-assets", O, |c, _| c.refresh_assets());
    r.on("open-panel", O, |c, a| {
        if let Some(p) = str_arg(a, "panel") {
            c.ui_requests.push(UiRequest::OpenPanel(p.to_owned()));
        }
    });
    r.on("close-panel", O, |c, a| {
        if let Some(p) = str_arg(a, "panel") {
            c.ui_requests.push(UiRequest::ClosePanel(p.to_owned()));
        }
    });
    r.on("workspace-scene", O, |c, _| c.ui_requests.push(UiRequest::SelectWorkspace("scene".into())));
    r.on("workspace-game", O, |c, _| c.ui_requests.push(UiRequest::SelectWorkspace("game".into())));
    r.on("workspace-restore", O, |c, _| c.ui_requests.push(UiRequest::RestoreCustomWorkspace));
    r.on("set-ui-scale", O, |c, a| {
        if let Some(scale) = str_arg(a, "scale")
            && c.set_setting("ui_scale", Json::from(scale)) {
            c.save_settings(super::settings::SettingsScope::Preferences);
        }
    });
    r.on("next-dock-tab", O, |c, _| c.ui_requests.push(UiRequest::CycleDockFocus(false)));
    r.on("previous-dock-tab", O, |c, _| c.ui_requests.push(UiRequest::CycleDockFocus(true)));
    r.on("toggle-scene-focus", O, |c, _| c.ui_requests.push(UiRequest::ToggleSceneFocus));
    r.on("reset-layout", O, |c, _| {
        c.ui_requests.push(UiRequest::ResetLayout)
    });
    r.on("align-view-with-node", O, |c, _| {
        c.ui_requests.push(UiRequest::FrameSelection)
    });
    r.on("clear-console", O, |c, _| c.console.clear());
    r.on("build", O, |c, _| {
        let opts = c.build_options.clone();
        c.start_build(opts, false);
    });
    // Preview: in the editor (Game panel) or in the browser.
    r.on("preview", O, |c, a| {
        let target = str_arg(a, "target").map(str::to_owned).unwrap_or_else(|| {
            c.store_get("previewTarget")
                .as_str()
                .unwrap_or("editor")
                .to_owned()
        });
        if target == "browser" {
            c.preview_in_browser();
        } else {
            c.toggle_editor_preview();
        }
    });
    r.on("stop-preview", O, |c, _| c.stop_editor_preview());
    r.on("open-project-in-ide", O, |c, a| {
        let file = str_arg(a, "file").map(str::to_owned);
        if c.open_in_ide(file.as_deref()) && let Some(url)=file.as_deref(){c.remember_asset_url(url);}
    });
    r.on("compile-engine", O, |c, _| c.compile_engine());
    r.on("update-ide-api", O, |c, _| {
        c.refresh_engine();
        c.update_ide_api();
    });
    r.on("setup-custom-engine", O, |c, _| c.setup_custom_engine());
    r.on("open-engine-folder", O, |c, _| {
        match c.engine_info.path.clone() {
            Some(p) => c.open_path(&p),
            None => c.console.warn("No engine folder yet"),
        }
    });
    r.on("log", O, |c, a| {
        let level = super::console::LogLevel::parse(str_arg(a, "level").unwrap_or("log"));
        let text = c.interpolate(a.get("text").and_then(Json::as_str).unwrap_or(""));
        c.console.push(level, "message", text);
    });
    r.on("set-store", O, |c, a| {
        if let Some(k) = a.get("key").and_then(Json::as_str) {
            c.store_set(k, a.get("value").cloned().unwrap_or(json!(null)));
        }
    });
}

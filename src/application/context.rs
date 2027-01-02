//! `EditorContext`: the application service the panels talk to. It owns the open scene,
//! history, selection, console and asset cache, and exposes use cases (create, delete,
//! duplicate, copy/paste, save...) that all go through commands so they can be undone.

use std::collections::{BTreeMap, VecDeque};

use serde_json::Value as Json;

use super::camera_bookmarks::{BookmarkEdit, CameraBookmark};
use super::commands::{
    AddComponent, Batch, Command, InsertSubtree, NodeField, RemoveComponent, RemoveNode, Reparent,
    SetNodeField, SetProperty,
};
use super::console::{Console, LogLevel};
use super::history::History;
use super::keymap::Keymap;
use super::ports::{AssetRepository, SceneRepository, ScriptSchemaParser, SettingsStore};
use super::profile::EditorProfile;
use super::selection::{Selection, SelectionService};
use super::settings::{SettingsScope, get_path, set_path};
use super::templates::{NodeFactory, TemplateRegistry};
use crate::domain::asset::{AssetInfo, AssetTypeTable};
use crate::domain::prefab::{self, PrefabField};
use crate::domain::{Node, NodeId, Scene, SchemaRegistry, Subtree};

/// One scene edit that sets `field` on `node` to the value `source` has.
fn field_edit(
    node: NodeId,
    target: &Node,
    field: &PrefabField,
    source: &Node,
) -> Option<Box<dyn Command>> {
    match field {
        PrefabField::Name => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Name(source.name.clone()),
        ))),
        PrefabField::Active => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Active(source.active),
        ))),
        PrefabField::Position => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Position(source.position),
        ))),
        PrefabField::Rotation => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Rotation(source.rotation),
        ))),
        PrefabField::Scale => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Scale(source.scale),
        ))),
        PrefabField::Layer => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Layer(source.layer),
        ))),
        PrefabField::Tag => Some(Box::new(SetNodeField::new(
            node,
            NodeField::Tag(source.tag.clone()),
        ))),
        PrefabField::ComponentProp { type_id, nth, name } => {
            let comp = prefab::nth_component(target, type_id, *nth)?;
            let value = prefab::nth_component(source, type_id, *nth)?
                .get(name)?
                .clone();
            Some(Box::new(SetProperty::new(node, comp.id, name, value)))
        }
    }
}

/// A request to the editor shell (layout, windows) made from inside a use case or message.
#[derive(Clone, Debug, PartialEq)]
pub enum UiRequest {
    OpenPanel(String),
    OpenPalette(super::palette::PaletteMode),
    ClosePanel(String),
    ResetLayout,
    SelectWorkspace(String),
    RestoreCustomWorkspace,
    ToggleSceneFocus,
    CycleDockFocus(bool),
    RenameNode(NodeId),
    FrameSelection,
    FrameLayoutImportPreview,
    PlayGameDebug(bool),
    StopGameDebug,
    PreviewMaterial(super::material_preview::Request),
    StartScene3d(super::scene3d::Projection, super::scene3d::Stamp),
    RestartScene3d(super::scene3d::Projection, super::scene3d::Stamp),
    StopScene3d(super::managed_game_lifecycle::GameSessionId),
}

#[derive(Clone, Debug)]
pub struct Message {
    pub name: String,
    pub args: Json,
}

/// Exclusive runtime slot mirrored from the composition root. Quarantine
/// survives worker Join but has no thread left for window close to wait on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuntimeReservation { Physics, Game, GameQuarantined }

pub struct EditorContext {
    pub scene: Scene,
    pub scene_url: Option<String>,
    pub history: History,
    documents: scene_documents::SceneDocuments,
    editor_nodes: editor_node_state::EditorNodeState,
    layout_import_preview: Option<super::layout_import::LayoutImportPlan>,
    pub selection: SelectionService,
    pub console: Console,
    pub profile: EditorProfile,
    /// Authoring hint from project configuration; never package admission.
    pub physics_backend: Result<Option<crate::domain::physics::ConfiguredPhysicsBackend>,String>,
    pub schemas: SchemaRegistry,
    pub managed_semantic_host: Option<super::managed_inspector::HostPort>,
    pub feature_discovery_host: Option<super::feature_discovery::HostPort>,
    pub feature_profiles_host: Option<super::feature_profiles::HostPort>,
    pub templates: TemplateRegistry,
    pub asset_types: AssetTypeTable,
    pub assets: Vec<AssetInfo>,
    recent_assets: super::recent_assets::RecentAssets,
    favorite_assets: super::filesystem::FavoriteAssets,
    pub(crate) action_overrides: crate::domain::runtime_systems::Overrides,
    pub ui_requests: Vec<UiRequest>,
    /// Key/value data owned by extensions; data-driven panels bind their widgets here.
    pub store: BTreeMap<String, Json>,
    pub(crate) plugin_ui:crate::extension::sdk::UiState,
    pub(crate) plugin_hooks:crate::extension::sdk::Hooks,
    /// Keyboard shortcuts (defaults from extensions + user overrides).
    pub keymap: Keymap,
    outbox: VecDeque<Message>,
    clipboard: Vec<Subtree>,
    scenes: Box<dyn SceneRepository>,
    asset_repo: std::rc::Rc<dyn AssetRepository>,
    script_parser: Option<Box<dyn ScriptSchemaParser>>,
    /// Class ids registered by the last script import (to report only changes).
    script_ids: Vec<String>,
    /// Fingerprint of the project's scripts (paths, sizes, change times) for hot reload.
    scripts_fingerprint: Option<u64>,
    /// Editor customisations declared by editor scripts (custom inspectors, drawers, windows, menus).
    pub script_editors: Vec<super::ports::ScriptEditorDecl>,
    /// Changes when `script_editors` changes, so the shell re-registers them.
    pub script_editors_version: u64,
    /// Interfaces declared by the project's scripts.
    pub script_interfaces: std::collections::BTreeSet<String>,
    settings: Option<Box<dyn SettingsStore>>,
    collision_matrix_store: Option<Box<dyn super::ports::CollisionMatrixStore>>,
    builder: Option<std::sync::Arc<dyn super::build::Builder>>,
    build_job: Option<super::build::BuildJob>,
    export_pending: VecDeque<(usize,super::export_presets::Request)>,
    export_active: Option<usize>,
    pub export_history: Vec<super::export_presets::JobRow>,
    launcher: Option<Box<dyn super::build::Launcher>>,
    /// Options the Build window edits.
    pub build_options: super::build::BuildOptions,
    pub last_build: Option<Result<super::build::BuildReport, String>>,
    /// Last successful shader batch publication for this builder, including a restored machine-local receipt.
    shader_batch_receipt: Option<String>,
    /// Legacy visual preview intent; not proof of a running Engine.
    pub playing: bool,
    visual_preview: Option<EditorVisualPreview>,
    visual_preview_generation: u64,
    // App-owned session reservation, including startup and teardown.
    runtime_reservation: Option<RuntimeReservation>,
    pub(crate) game_phase: Option<super::managed_game_lifecycle::GameRuntimePhase>,
    pub(crate) camera_input: Option<super::camera_input::CameraInput>,
    pub(crate) camera_pilot: bool,
    pub(crate) camera_captured: bool,
    pub(crate) camera_visible: bool,
    pub(crate) camera_frame: Option<std::sync::Arc<super::managed_game_lifecycle::CameraFrame>>,
    pub(crate) game_debug: Option<super::game_debug::DebugPort>,
    pub(crate) material_preview: Option<String>,
    pub(crate) debug_source: Option<super::game_debug::DebugSource>,
    pub(crate) scene3d: Option<super::scene3d::ViewSession>,
    pub(crate) scene3d_status: Option<String>,
    engine_tools: Option<Box<dyn super::engine::EngineTools>>,
    package_manager: Option<Box<dyn super::packages::PackageManager>>,
    pub package_status: Option<Result<super::packages::PackageStatus,String>>,
    package_job: Option<std::sync::mpsc::Receiver<Result<(),String>>>,
    /// What the editor knows about the engine (refreshed periodically).
    pub engine_info: super::engine::EngineInfo,
    /// A running engine job and its progress events.
    engine_job: Option<(
        EngineJob,
        std::sync::mpsc::Receiver<super::engine::EngineEvent>,
    )>,
    /// Set while a prefab file is the open graph. The previous scene waits here.
    prefab_edit: Option<PrefabEditSession>,
    prefab_close: Option<PrefabClosePrompt>,
    next_prefab_close_token: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineJob {
    Compile,
    Setup,
}

/// Session-local, detached authored graph and design layout for the
/// legacy Game panel. No runtime scripts, solver, asset freeze or writeback.
pub struct EditorVisualPreview {
    scene: Scene,
    design: (f64, f64),
    fit: (bool, bool),
    generation: u64,
}

impl EditorVisualPreview {
    pub fn scene(&self) -> &Scene { &self.scene }
    pub fn design(&self) -> (f64, f64) { self.design }
    pub fn fit(&self) -> (bool, bool) { self.fit }
    pub fn generation(&self) -> u64 { self.generation }
}

mod editor_node_state;
pub use editor_node_state::{EditorNodeFlags,EditorSelectionFilter};
mod prefab_edit;
mod reusable_content;
pub use reusable_content::{ReusableContentReport,DependencyEdge,DependencyKind};
mod scene_documents;
pub use prefab_edit::{AuthoringStageId, PrefabClosePrompt};
pub use scene_documents::{SceneCloseDecision, SceneClosePrompt, SceneComparison, SceneDiskState, SceneDocumentId, SceneDocumentInfo, SceneReloadReview};

struct PrefabEditSession {
    stage: AuthoringStageId,
    editor_nodes: editor_node_state::EditorNodeState,
    source: String,
    base: Option<prefab::PrefabAsset>,
    selection: SelectionService,
    url: String,
    scene: Scene,
    scene_url: Option<String>,
    history: History,
    view: Option<super::camera_bookmarks::CameraView>,
}

impl EditorContext {
    pub fn new(
        profile: EditorProfile,
        scenes: Box<dyn SceneRepository>,
        asset_repo: Box<dyn AssetRepository>,
    ) -> Self {
        let history = History::new(profile.history.limit, profile.history.merge_window_ms);
        let console = Console::new(profile.console.max_entries);
        Self {
            scene: Scene::new("New Scene"),
            scene_url: None,
            history,
            documents: Default::default(),
            editor_nodes: Default::default(),
            layout_import_preview: None,
            selection: SelectionService::default(),
            console,
            profile,
            schemas: SchemaRegistry::default(),
            managed_semantic_host: None,
            feature_discovery_host: None,
            feature_profiles_host: None,
            templates: TemplateRegistry::default(),
            asset_types: AssetTypeTable::default(),
            assets: Vec::new(),
            recent_assets: Default::default(),
            favorite_assets: Default::default(),
            action_overrides:Default::default(),
            ui_requests: Vec::new(),
            store: BTreeMap::new(),
            plugin_ui:Default::default(),
            plugin_hooks:Default::default(),
            keymap: Keymap::default(),
            outbox: VecDeque::new(),
            clipboard: Vec::new(),
            scenes,
            asset_repo: std::rc::Rc::from(asset_repo),
            script_parser: None,
            script_ids: Vec::new(),
            script_interfaces: Default::default(),
            script_editors: Vec::new(),
            script_editors_version: 0,
            scripts_fingerprint: None,
            settings: None,
            collision_matrix_store: None,
            physics_backend: Ok(None),
            builder: None,
            build_job: None,
            export_pending: VecDeque::new(),
            export_active: None,
            export_history: Vec::new(),
            launcher: None,
            build_options: Default::default(),
            last_build: None,
            shader_batch_receipt: None,
            playing: false,
            visual_preview: None,
            visual_preview_generation: 0,
            runtime_reservation: None,
            game_phase: None,
            camera_input: None,
            camera_pilot: false,
            camera_captured: false,
            camera_visible: false,
            camera_frame: None,
            game_debug:None,debug_source:None,material_preview:None,
            scene3d: None,
            scene3d_status: None,
            engine_tools: None,
            package_manager: None,
            package_status: None,
            package_job: None,
            engine_info: Default::default(),
            engine_job: None,
            prefab_edit: None,
            prefab_close: None,
            next_prefab_close_token: 1,
        }
    }

    // ---- messages -------------------------------------------------------------------------

    /// Queue a message; the shell routes it to every handler registered for its name.
    pub fn post(&mut self, name: &str, args: Json) {
        if (self.close_confirmation_pending() && name != "resolve-scene-close")
            || (self.prefab_close.is_some() && name != "resolve-prefab-close") {
            return;
        }
        self.outbox.push_back(Message {
            name: name.to_owned(),
            args,
        });
    }

    pub(crate) fn purge_plugin_messages(&mut self,owner:&str,panel_ids:&[String]){
        let prefix=format!("{owner}.");
        self.outbox.retain(|m|!m.name.starts_with(&prefix)&&!(m.name=="open-panel"&&m.args.get("panel").and_then(Json::as_str).or_else(||m.args.as_str()).is_some_and(|id|panel_ids.iter().any(|p|p==id))));
        self.ui_requests.retain(|r|!matches!(r,UiRequest::OpenPanel(id)|UiRequest::ClosePanel(id) if panel_ids.contains(id)));
    }

    pub fn next_message(&mut self) -> Option<Message> {
        self.outbox.pop_front()
    }

    // ---- native layout import preview (session-only) -----------------------------------------

    pub(crate) fn layout_import_preview(&self) -> Option<&super::layout_import::LayoutImportPlan> {
        self.layout_import_preview.as_ref()
    }

    pub(crate) fn prepare_layout_import_preview(&mut self, json: &str) -> Result<(usize, usize), String> {
        self.discard_layout_import_preview();
        let plan = super::layout_import::LayoutImportPlan::prepare(self, json)?;
        let counts = (plan.owner_count(), plan.changes().len());
        self.layout_import_preview = Some(plan);
        Ok(counts)
    }

    pub(crate) fn discard_layout_import_preview(&mut self) -> bool {
        self.ui_requests.retain(|r| *r != UiRequest::FrameLayoutImportPreview);
        self.layout_import_preview.take().is_some()
    }

    pub(crate) fn invalidate_layout_import_preview(&mut self) {
        if let Some(plan) = &mut self.layout_import_preview { plan.invalidate(); }
        self.ui_requests.retain(|r| *r != UiRequest::FrameLayoutImportPreview);
    }

    /// Once a preview is stale it cannot become current again on Stop/return.
    pub(crate) fn refresh_layout_import_preview(&mut self) {
        if self.layout_import_preview.as_ref().is_some_and(|plan| !plan.is_current(self)) {
            self.invalidate_layout_import_preview();
        }
    }

    pub(crate) fn apply_layout_import_preview(&mut self) -> Result<usize, String> {
        self.ui_requests.retain(|r| *r != UiRequest::FrameLayoutImportPreview);
        let plan = self.layout_import_preview.take().ok_or("Preview the layout first")?;
        plan.apply(self)
    }

    // ---- history ----------------------------------------------------------------------------

    pub fn execute(&mut self, cmd: Box<dyn Command>) -> bool {
        self.execute_gesture(cmd, None)
    }

    /// Execute; edits sharing `gesture` in quick succession merge into one undo step.
    pub fn execute_gesture(&mut self, cmd: Box<dyn Command>, gesture: Option<u64>) -> bool {
        self.execute_gesture_impl(cmd,gesture,false)
    }

    pub(crate) fn execute_inspector_gesture(&mut self,cmd:Box<dyn Command>,gesture:Option<u64>)->bool{
        self.execute_gesture_impl(cmd,gesture,true)
    }

    fn execute_gesture_impl(&mut self,cmd:Box<dyn Command>,gesture:Option<u64>,continuous:bool)->bool{
        if self.editor_has_locks(){
            let locked=|id|self.editor_node_locked(id);
            if let Err(error)=cmd.check_editor_lock(&self.scene,&locked){
                self.console.warn(error);
                return false;
            }
        }
        let result=if continuous{self.history.execute_continuous(&mut self.scene,cmd,gesture)}else{self.history.execute(&mut self.scene,cmd,gesture)};
        match result {
            Ok(()) => {self.prune_editor_node_state();true},
            Err(e) => {
                self.console.warn(e);
                false
            }
        }
    }

    pub fn undo(&mut self) {
        match self.history.try_undo(&mut self.scene) {
            Err(error) => self.console.warn(error),
            Ok(Some(l)) => self
                .console
                .push(LogLevel::Log, "history", format!("Undo: {l}")),
            Ok(None) => self
                .console
                .push(LogLevel::Log, "history", "Nothing to undo"),
        }
        self.after_structure_change();
    }

    pub fn redo(&mut self) {
        match self.history.try_redo(&mut self.scene) {
            Err(error) => self.console.warn(error),
            Ok(Some(l)) => self
                .console
                .push(LogLevel::Log, "history", format!("Redo: {l}")),
            Ok(None) => self
                .console
                .push(LogLevel::Log, "history", "Nothing to redo"),
        }
        self.after_structure_change();
    }

    fn after_structure_change(&mut self) {
        self.prune_editor_node_state();
    }

    // ---- node use cases -------------------------------------------------------------------

    /// Parent for new nodes: the first selected node, else the scene root.
    pub fn insertion_parent(&self) -> NodeId {
        self.selection
            .nodes()
            .first()
            .copied()
            .filter(|n| self.scene.contains(*n))
            .unwrap_or(self.scene.root)
    }

    pub fn create_from_template(
        &mut self,
        template_id: &str,
        parent: Option<NodeId>,
    ) -> Option<NodeId> {
        let Some(t) = self.templates.get(template_id).cloned() else {
            self.console
                .warn(format!("Unknown node template '{template_id}'"));
            return None;
        };
        let mut parent = parent.unwrap_or_else(|| self.insertion_parent());
        if self.refuse_editor_locked(parent,false){return None;}
        let mut cmds: Vec<Box<dyn Command>> = Vec::new();
        if t.needs_canvas && self.find_canvas_ancestor(parent).is_none() {
            match self.find_any_canvas() {
                Some(c) => {if self.refuse_editor_locked(c,false){return None;} parent=c;},
                None => {
                    if let Some(ct) = self.templates.get("canvas").cloned() {
                        let factory = NodeFactory {
                            schemas: &self.schemas,
                        };
                        let root = self.scene.root;
                        let tree = factory.build(&mut self.scene, &ct, root);
                        parent = tree.root;
                        cmds.push(Box::new(InsertSubtree::new("Create Canvas", tree)));
                    }
                }
            }
        }
        let factory = NodeFactory {
            schemas: &self.schemas,
        };
        let mut tree = factory.build(&mut self.scene, &t, parent);
        if !self.scene.contains(parent) {
            // Parent is the canvas created in this same batch: it has no children yet.
            tree.index = 0;
        }
        let root = tree.root;
        cmds.push(Box::new(InsertSubtree::new(
            &format!("Create {}", t.name),
            tree,
        )));
        let label = format!("Create {}", t.name);
        if self.execute(Box::new(Batch::new(&label, cmds))) {
            self.selection.select_node(root);
            Some(root)
        } else {
            None
        }
    }

    fn find_canvas_ancestor(&self, mut id: NodeId) -> Option<NodeId> {
        loop {
            let n = self.scene.node(id)?;
            if n.component("cc.Canvas").is_some() {
                return Some(id);
            }
            id = n.parent?;
        }
    }

    fn find_any_canvas(&self) -> Option<NodeId> {
        self.scene
            .nodes()
            .find(|n| n.component("cc.Canvas").is_some())
            .map(|n| n.id)
    }

    /// Top-level selected nodes (children of other selected nodes are skipped).
    pub fn selected_roots(&self) -> Vec<NodeId> {
        let sel = self.selection.nodes();
        sel.iter()
            .copied()
            .filter(|n| *n != self.scene.root && self.scene.contains(*n))
            .filter(|n| !sel.iter().any(|o| o != n && self.scene.is_ancestor(*o, *n)))
            .collect()
    }

    pub fn delete_selected(&mut self) {
        let roots = self.selected_roots();
        if roots.is_empty() {
            return;
        }
        let removed:std::collections::BTreeSet<_>=roots.iter().flat_map(|id|self.scene.descendants(*id)).collect();
        let remain:Vec<_>=self.scene.nodes().filter(|n|!removed.contains(&n.id)).cloned().collect();
        if let Err(e)=crate::domain::semantic::managed_prefab::validate_scope(&remain){self.console.warn(format!("Delete blocked: {e}"));return;}
        let cmds: Vec<Box<dyn Command>> = roots
            .into_iter()
            .map(|n| Box::new(RemoveNode::new(n)) as Box<dyn Command>)
            .collect();
        if !self.execute(Box::new(Batch::new("Delete nodes", cmds))){return;}
        self.selection.clear();
        self.after_structure_change();
    }

    pub fn copy_selected(&mut self) {
        let roots=self.selected_roots();
        let set:std::collections::BTreeSet<_>=roots.iter().copied().collect();
        if roots.len()!=set.len()||roots.iter().any(|node|!self.editor_can_select(*node)){
            self.console.warn("Cannot copy protected or invalid selection");return;
        }
        self.clipboard=self.scene.descendants(self.scene.root).into_iter().filter(|id|set.contains(id))
            .filter_map(|id|self.scene.snapshot(id)).collect();
        self.console
            .log(format!("Copied {} node(s)", self.clipboard.len()));
    }

    pub fn cut_selected(&mut self) {
        if self.selected_roots().iter().any(|id|self.editor_subtree_locked(*id)||!self.editor_can_select(*id)){self.console.warn("Unlock selected branches before Cut");return;}
        self.copy_selected();
        self.delete_selected();
    }

    /// Paste the clipboard next to the selection, or as its child.
    pub fn paste(&mut self, as_child: bool) {
        if self.clipboard.is_empty() {
            return;
        }
        let target = self
            .selection
            .nodes()
            .first()
            .copied()
            .filter(|n| self.scene.contains(*n));
        let (parent, index) = match target {
            Some(t) if as_child || t == self.scene.root => (t, usize::MAX),
            Some(t) => {
                let p = self
                    .scene
                    .node(t)
                    .and_then(|n| n.parent)
                    .unwrap_or(self.scene.root);
                (
                    p,
                    self.scene
                        .index_in_parent(t)
                        .map(|i| i + 1)
                        .unwrap_or(usize::MAX),
                )
            }
            None => (self.scene.root, usize::MAX),
        };
        self.insert_copies(&self.clipboard.clone(), parent, index, "Paste")
    }

    pub fn duplicate_selected(&mut self) {
        use super::hierarchy_edit::{HierarchyEditPlan,HierarchyOperation};
        match HierarchyEditPlan::prepare(self,HierarchyOperation::Duplicate{copies:1}).and_then(|plan|plan.apply(self)){
            Ok(count)=>self.console.info(format!("Duplicated {count} root(s)")),
            Err(error)=>self.console.warn(error),
        }
    }

    fn insert_copies(&mut self, trees: &[Subtree], parent: NodeId, index: usize, _label: &str) {
        use super::hierarchy_edit::{HierarchyEditPlan,HierarchyDestination};
        let result=HierarchyEditPlan::prepare_paste(self,trees,HierarchyDestination{parent,index}).and_then(|plan|plan.apply(self));
        match result{Ok(count)=>self.console.info(format!("Pasted {count} root(s)")),Err(error)=>self.console.warn(error)}
    }

    pub fn move_node(&mut self, node: NodeId, parent: NodeId, index: usize) {
        self.execute(Box::new(Reparent::new(node, parent, index)));
    }

    /// Add a component (and the components it requires) to a node.
    pub fn add_component(&mut self, node: NodeId, type_id: &str) {
        if self.refuse_editor_locked(node,false){return;}
        let Some(n) = self.scene.node(node).cloned() else {
            return;
        };
        if let Some(s) = self.schemas.get(type_id)
            && s.disallow_multiple
            && n.component(type_id).is_some()
        {
            self.console
                .warn(format!("{} already has a {}", n.name, s.label()));
            return;
        }
        let factory = NodeFactory {
            schemas: &self.schemas,
        };
        let comps = factory.with_requirements(&mut self.scene, &n, type_id);
        let cmds = comps
            .into_iter()
            .map(|c| Box::new(AddComponent { node, component: c }) as Box<dyn Command>)
            .collect();
        self.execute(Box::new(Batch::new(&format!("Add {type_id}"), cmds)));
    }

    /// Components a script file declares (what dropping it on a node adds).
    pub fn script_components(&self, script: &str) -> Vec<String> {
        let Some(a) = self.asset(script) else {
            return Vec::new();
        };
        let source = format!("script:{}", a.url);
        self.schemas
            .components()
            .filter(|s| s.source == source && s.category != "hidden")
            .map(|s| s.id.clone())
            .collect()
    }

    /// Unity: a script dropped on a node adds its component(s); dropped on empty space (`on`
    /// is None) it makes a new node named after the class, at the scene root. One undo step.
    pub fn drop_script(&mut self, script: &str, on: Option<NodeId>) -> Option<NodeId> {
        let name = self
            .asset(script)
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let types = self.script_components(script);
        if types.is_empty() {
            self.console.warn(format!(
                "{name} declares no component (it needs an @ccclass extending Component)"
            ));
            return None;
        }
        match on {
            Some(node) => {
                if self.refuse_editor_locked(node,false){return None;}
                for t in &types {
                    self.add_component(node, t);
                }
                Some(node)
            }
            None => {
                let short = types[0].rsplit('.').next().unwrap_or(&types[0]).to_owned();
                let t = crate::application::templates::NodeTemplate {
                    id: format!("script:{short}"),
                    menu: String::new(),
                    name: short.clone(),
                    components: types
                        .iter()
                        .map(|t| crate::application::templates::ComponentSpec {
                            type_id: t.clone(),
                            props: BTreeMap::new(),
                        })
                        .collect(),
                    children: Vec::new(),
                    position: None,
                    needs_canvas: false,
                    order: 0,
                    source: String::new(),
                };
                let root = self.scene.root;
                let factory = NodeFactory {
                    schemas: &self.schemas,
                };
                let tree = factory.build(&mut self.scene, &t, root);
                let id = tree.root;
                if self.execute(Box::new(InsertSubtree::new(
                    &format!("Create {short}"),
                    tree,
                ))) {
                    self.selection.select_node(id);
                    Some(id)
                } else {
                    None
                }
            }
        }
    }

    pub fn remove_component(&mut self, node: NodeId, comp: crate::domain::ComponentId) {
        // Refuse to remove a component another component on the node requires.
        if let Some(n) = self.scene.node(node)
            && let Some(c) = n.component_by_id(comp)
        {
            let needed_by = n.components.iter().filter(|o| o.id != comp).find(|o| {
                self.schemas
                    .get(&o.type_id)
                    .is_some_and(|s| s.requires.contains(&c.type_id))
            });
            if let Some(o) = needed_by {
                self.console.warn(format!(
                    "Can't remove {}: {} depends on it",
                    c.type_id, o.type_id
                ));
                return;
            }
        }
        let mut remain:Vec<_>=self.scene.nodes().cloned().collect();
        if let Some(n)=remain.iter_mut().find(|n|n.id==node){n.components.retain(|c|c.id!=comp);}
        if let Err(e)=crate::domain::semantic::managed_prefab::validate_scope(&remain){self.console.warn(format!("Remove component blocked: {e}"));return;}
        self.execute(Box::new(RemoveComponent::new(node, comp)));
    }

    // ---- scenes ---------------------------------------------------------------------------

    pub fn new_scene(&mut self) {
        if self.scene_workspace_active() || self.engaged_workspace_dirty() {
            self.console.warn("Save or undo the active scene and close inactive clean documents before creating a new scene");
            return;
        }
        if self.prefab_edit.is_some() {
            self.console
                .error("Exit prefab edit mode before creating a scene");
            return;
        }
        let mut scene = Scene::new("New Scene");
        std::mem::swap(&mut self.scene, &mut scene);
        self.scene_url = None;
        self.replace_legacy_scene_identity();
        self.history.clear();
        self.selection = SelectionService::default();
        if self.templates.get("main-camera").is_some() {
            self.create_from_template("main-camera", Some(self.scene.root));
            self.history.clear();
            self.selection.clear();
        }
        self.console.info("Created a new scene");
    }

    pub fn open_scene(&mut self, url: &str) -> bool {
        if self.scene_workspace_active() || self.engaged_workspace_dirty() { return self.open_scene_document(url); }
        if self.prefab_edit.is_some() {
            self.console
                .error("Exit prefab edit mode before opening a scene");
            return false;
        }
        match self.scenes.load_versioned(url) {
            Ok((s,revision)) => {
                self.scene = s;
                self.scene_url = Some(url.to_owned());
                self.replace_legacy_scene_identity();
                self.set_active_scene_revision(url,revision);
                self.history.clear();
                self.selection = SelectionService::default();
                self.console.info(format!("Opened {url}"));
                true
            }
            Err(e) => { self.console.error(format!("Can't open {url}: {e}")); false },
        }
    }

    /// Save to the current url, or to `db://assets/<name>.scene` for a new scene.
    pub fn save_scene(&mut self) {
        if self.prefab_edit.is_some() {
            self.save_prefab_edit();
            return;
        }
        self.save_active_scene_document(false);
    }

    pub fn save_scene_as(&mut self, url: &str) {
        if self.prefab_edit.is_some() {
            self.console.error("Exit prefab edit mode before saving a scene as a new file");
            return;
        }
        if self.parked_document_owns_url(url) {
            self.console.warn("Cannot Save As over another open scene document");
            return;
        }
        self.save_explicit_scene_path(url);
    }

    pub fn free_scene_url(&self, name: &str) -> String {
        let base = name.replace(['/', '\\', ':'], "_");
        let exists = |u: &str| self.assets.iter().any(|a| a.url == u);
        let first = format!("db://assets/{base}.scene");
        if !exists(&first) {
            return first;
        }
        (1..)
            .map(|i| format!("db://assets/{base}-{i:03}.scene"))
            .find(|u| !exists(u))
            .expect("infinite")
    }

    // ---- assets ---------------------------------------------------------------------------

    pub fn refresh_assets(&mut self) {
        match self.asset_repo.scan() {
            Ok(a) => self.assets = a,
            Err(e) => {self.assets.clear();self.console.error(format!("Asset scan failed: {e}"));},
        }
        self.import_scripts();
    }

    /// Hot reload: re-scan the project; when scripts changed on disk (edited in the IDE, added,
    /// removed), they are re-imported and the Inspector shows the new fields. Call periodically.
    pub fn poll_project_changes(&mut self) {
        let assets=match self.asset_repo.scan(){
            Ok(assets)=>assets,
            Err(error)=>{
                if !self.assets.is_empty(){self.assets.clear();self.import_scripts();self.console.error(format!("Asset scan failed: {error}"));}
                return
            }
        };
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut scripts = 0;
        for a in assets.iter().filter(|a| a.asset_type == "script") {
            a.url.hash(&mut h);
            a.size.hash(&mut h);
            self.asset_repo.modified(&a.url).hash(&mut h);
            scripts += 1;
        }
        let fp = h.finish();
        let assets_changed = assets.len() != self.assets.len()
            || assets
                .iter()
                .zip(&self.assets)
                .any(|(a, b)| a.url != b.url || a.uuid!=b.uuid || a.size != b.size);
        let scripts_changed = self.scripts_fingerprint.is_some_and(|old| old != fp);
        self.scripts_fingerprint = Some(fp);
        if scripts_changed {
            self.assets = assets;
            self.import_scripts();
            self.console.info(format!(
                "Scripts changed on disk: re-imported {scripts} script(s)"
            ));
        } else if assets_changed {
            self.assets = assets;
        }
    }

    /// Plug in the reader for game scripts (TypeScript); scripts are re-read on every refresh.
    pub fn set_script_parser(&mut self, p: Box<dyn ScriptSchemaParser>) {
        self.script_parser = Some(p);
    }

    /// Register the components and ScriptableObject types declared by the project's scripts,
    /// replacing what the previous import registered.
    pub fn import_scripts(&mut self) {
        let Some(parser) = &self.script_parser else {
            return;
        };
        let mut found = Vec::new();
        let mut interfaces = std::collections::BTreeSet::new();
        let mut editors = Vec::new();
        for a in self.assets.iter().filter(|a| a.asset_type == "script") {
            if let Ok(text) = self.asset_repo.read_text(&a.url) {
                found.extend(parser.parse(&text, &a.url));
                interfaces.extend(parser.interfaces(&text));
                editors.extend(parser.editors(&text, &a.url));
            }
        }
        // Editor scripts name their target by TypeScript class: map it to the ccclass id.
        for e in &mut editors {
            if let Some(s) = found
                .iter()
                .find(|s| s.script_class.as_deref() == Some(e.target.as_str()))
            {
                e.target = s.id.clone();
            }
        }
        if editors != self.script_editors {
            self.script_editors = editors;
            self.script_editors_version += 1;
        }
        self.schemas
            .remove_where(|s| s.source.starts_with("script:"));
        // Class-typed fields: decide now that every class is known what each one points at.
        let kinds: BTreeMap<String, (bool, bool)> = self
            .schemas
            .iter()
            .chain(found.iter())
            .flat_map(|s| {
                let v = (s.serializable, s.scriptable);
                std::iter::once((s.id.clone(), v)).chain(s.script_class.clone().map(|c| (c, v)))
            })
            .collect();
        for s in &mut found {
            for p in &mut s.properties {
                crate::domain::schema::link_class_reference(p, |t| match kinds.get(t) {
                    Some((true, _)) => Some(crate::domain::schema::ClassRef::Serializable),
                    Some((_, true)) => Some(crate::domain::schema::ClassRef::Scriptable),
                    Some(_) => Some(crate::domain::schema::ClassRef::Component),
                    None if interfaces.contains(t) => {
                        Some(crate::domain::schema::ClassRef::Component)
                    }
                    None => None,
                });
            }
        }
        self.script_interfaces = interfaces;
        found.retain(|s|!s.id.starts_with("sdk.")); // reserved for approved SDK packages
        let mut ids: Vec<String> = found.iter().map(|s| s.id.clone()).collect();
        ids.sort();
        let changed = ids != self.script_ids;
        for s in found {
            if let Some(existing) = self.schemas.get(&s.id) {
                self.console.warn(format!(
                    "Script class {} clashes with {} from {}; the script wins",
                    s.id, existing.id, existing.source
                ));
            }
            self.schemas.register(s);
        }
        if changed {
            self.console.log(format!(
                "Scripts declare {} class(es): {}",
                ids.len(),
                ids.join(", ")
            ));
            self.script_ids = ids;
        }
    }

    // ---- prefabs ------------------------------------------------------------------------------

    /// The prefab file open in edit mode, if any.
    pub fn prefab_edit_url(&self) -> Option<&str> {
        self.prefab_edit.as_ref().map(|s| s.url.as_str())
    }

    /// The root of the prefab instance a node belongs to.
    pub fn prefab_root_of(&self, mut id: NodeId) -> Option<NodeId> {
        loop {
            let n = self.scene.node(id)?;
            let link = n.prefab.as_ref()?;
            if link.root {
                return Some(id);
            }
            id = n.parent?;
        }
    }

    /// The prefab an asset instantiates as (a variant is resolved onto its base).
    pub fn load_prefab(
        &self,
        url_or_uuid: &str,
    ) -> Result<
        (
            crate::domain::asset::AssetInfo,
            crate::domain::prefab::PrefabAsset,
        ),
        String,
    > {
        let a = self
            .asset(url_or_uuid)
            .cloned()
            .ok_or_else(|| format!("prefab {url_or_uuid} not found"))?;
        self.validate_prefab_dependencies_cached(&a.uuid)?;
        let p = self.resolve_prefab(&a.uuid, None)?;
        reusable_content::validate_prefab_asset(&p)?;
        Ok((a, p))
    }

    /// A prefab file as stored: a plain prefab or a variant.
    pub fn prefab_file(
        &self,
        url_or_uuid: &str,
    ) -> Result<(AssetInfo, crate::domain::prefab::PrefabFile), String> {
        let a = self
            .asset(url_or_uuid)
            .cloned()
            .ok_or_else(|| format!("prefab {url_or_uuid} not found"))?;
        let f = crate::domain::prefab::PrefabFile::from_json(&self.asset_repo.read_text(&a.url)?)?;
        Ok((a, f))
    }

    /// Follow a variant chain down to its plain prefab and apply each variant's changes on the
    /// way back up. `pending` stands in for one asset's new (resolved) content during an Apply.
    fn resolve_prefab(
        &self,
        uuid: &str,
        pending: Option<(&str, &crate::domain::prefab::PrefabAsset)>,
    ) -> Result<crate::domain::prefab::PrefabAsset, String> {
        use crate::domain::prefab::PrefabFile;
        let mut chain = Vec::new();
        let mut cur = self.asset(uuid).map(|a|a.uuid.clone()).unwrap_or_else(||uuid.to_owned());
        let base = loop {
            if let Some((id, p)) = pending
                && id == cur
            {
                break p.clone();
            }
            if chain.len() > 16 || chain.iter().any(|(id, _): &(String, _)| *id == cur) {
                return Err(format!("prefab variant chain loops at {cur}"));
            }
            match self.prefab_file(&cur)?.1 {
                PrefabFile::Prefab(p) => {reusable_content::validate_prefab_asset(&p)?;break p;},
                PrefabFile::Variant(v) => {
                    reusable_content::validate_variant_shape(&v)?;
                    chain.push((cur.clone(), v.overrides));
                    cur=self.asset_reference(&v.base,&v.base_url).ok_or("Missing variant base")?.uuid.clone();
                }
            }
        };
        let mut resolved=base;
        for (_,o) in chain.iter().rev(){
            resolved=crate::domain::prefab::apply_overrides_checked(&resolved,o)?;
            reusable_content::validate_prefab_asset(&resolved)?;
        }
        Ok(resolved)
    }

    /// The prefab a variant inherits from (None for a plain prefab).
    pub fn prefab_base(&self, url_or_uuid: &str) -> Option<AssetInfo> {
        match self.prefab_file(url_or_uuid).ok()?.1 {
            crate::domain::prefab::PrefabFile::Variant(v) => self
                .asset_reference(&v.base,&v.base_url)
                .cloned(),
            crate::domain::prefab::PrefabFile::Prefab(_) => None,
        }
    }

    /// Whether `uuid` is `ancestor` or a variant of it (at any depth).
    pub fn prefab_inherits(&self, uuid: &str, ancestor: &str) -> bool {
        let mut cur = uuid.to_owned();
        for _ in 0..17 {
            if cur == ancestor {
                return true;
            }
            match self.prefab_base(&cur) {
                Some(b) => cur = b.uuid,
                None => return false,
            }
        }
        false
    }

    fn unique_asset_name(&self, folder: &str, base: &str, ext: &str) -> String {
        let base = base.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        (0..)
            .map(|i| {
                if i == 0 {
                    format!("{base}.{ext}")
                } else {
                    format!("{base}-{i:03}.{ext}")
                }
            })
            .find(|f| self.asset(&format!("{folder}/{f}")).is_none())
            .expect("infinite")
    }

    /// Unity: Create > Prefab Variant on a prefab. The variant starts with no changes and
    /// follows its base until it overrides something.
    pub fn create_prefab_variant(&mut self, base: &str, folder: Option<&str>) -> Option<String> {
        if self.prefab_edit.is_some() { self.console.warn("Exit Prefab Stage before writing other prefab assets"); return None; }
        if let Err(error)=self.validate_prefab_dependencies(base){self.console.error(error);return None;}
        let Some(b) = self.asset(base).cloned() else {
            self.console.error(format!("prefab {base} not found"));
            return None;
        };
        let folder = folder.map(str::to_owned).unwrap_or_else(|| {
            b.url
                .rsplit_once('/')
                .map(|x| x.0.to_owned())
                .unwrap_or_else(|| "db://assets".into())
        });
        let file = self.unique_asset_name(
            &folder,
            &format!("{} Variant", b.name.trim_end_matches(".prefab")),
            "prefab",
        );
        let v = crate::domain::prefab::PrefabVariant::new(&b.uuid, &b.url, Default::default());
        match self
            .asset_repo
            .create_file(&folder, &file, v.to_json().as_bytes())
        {
            Ok(url) => {
                self.refresh_assets();
                self.console
                    .info(format!("Created prefab variant {url} (base {})", b.url));
                Some(url)
            }
            Err(e) => {
                self.console.error(e);
                None
            }
        }
    }

    /// Save a prefab instance's changes as a new variant of its prefab; the instance becomes an
    /// instance of the variant (Unity's "Prefab Variant" choice when dragging into Assets).
    pub fn create_variant_from_instance(&mut self, root: NodeId, folder: &str) -> Option<String> {
        if self.prefab_edit.is_some(){self.console.warn("Exit Prefab Stage before creating a variant asset");return None;}
        if self.refuse_editor_locked(root,true){return None;}
        use crate::domain::prefab::{PrefabAsset, PrefabVariant};
        let link = self.scene.node(root)?.prefab.clone().filter(|l| l.root)?;
        let tree = self.scene.snapshot(root)?;
        let base_asset = self.asset(&link.asset).cloned()?;
        if let Err(error)=self.validate_prefab_dependencies(&base_asset.uuid){self.console.error(error);return None;}
        let base = match self.resolve_prefab(&base_asset.uuid, None) {
            Ok(p) => p,
            Err(e) => {
                self.console.error(e);
                return None;
            }
        };
        let mut target=match PrefabAsset::from_subtree_checked(&tree,Some(&base)){Ok(p)=>p,Err(e)=>{self.console.error(e);return None;}};
        if let Err(error)=self.validate_reusable_nodes(&target.nodes){self.console.error(error);return None;}
        // The instance's place and name in this scene aren't part of the variant.
        if let (Some(r), Some(b)) = (
            target.nodes.iter_mut().find(|n| n.id == target.root),
            base.nodes.iter().find(|n| n.id == base.root),
        ) {
            r.position = b.position;
            r.name = b.name.clone();
        }
        let diff=match crate::domain::prefab::diff_prefabs_checked(&base,&target){Ok(o)=>o,Err(e)=>{self.console.error(e);return None;}};
        if !crate::domain::prefab::apply_overrides_checked(&base,&diff).is_ok_and(|p|p.equivalent_variant_graph(&target)){
            self.console.warn("Instance structure cannot be represented by a variant; undo structural edits first");return None;
        }
        let v=PrefabVariant::new(&base_asset.uuid,&base_asset.url,diff);
        let name = self.scene.node(root)?.name.clone();
        let file = self.unique_asset_name(folder, &format!("{name} Variant"), "prefab");
        let url = match self
            .asset_repo
            .create_file(folder, &file, v.to_json().as_bytes())
        {
            Ok(u) => u,
            Err(e) => {
                self.console.error(e);
                return None;
            }
        };
        self.refresh_assets();
        let uuid = self.asset(&url).map(|a| a.uuid.clone()).unwrap_or_default();
        let links=crate::domain::prefab::links_for_instance(&tree,&target,&uuid,&url);
        self.execute(Box::new(super::commands::SetPrefabLinks::new(
            "Create prefab variant",
            links,
        )));
        self.console.info(format!(
            "Created prefab variant {url} ({} change(s) from {})",
            v.overrides.count(),
            base_asset.url
        ));
        Some(url)
    }

    /// Save a node (and its children) as a new prefab in `folder`; the node becomes an instance.
    pub fn create_prefab(&mut self, node: NodeId, folder: &str) -> Option<String> {
        if self.refuse_editor_locked(node,true){return None;}
        if self.prefab_edit.is_some() { self.console.warn("Exit Prefab Stage before writing other prefab assets"); return None; }
        let tree = self.scene.snapshot(node)?;
        let name = self.scene.node(node)?.name.clone();
        let mut prefab=match crate::domain::prefab::PrefabAsset::from_subtree_checked(&tree,None){Ok(p)=>p,Err(e)=>{self.console.error(e);return None;}};
        let source_ids:std::collections::BTreeSet<_>=tree.nodes.iter().map(|n|n.id).collect();
        let mut external=0usize;
        for n in &tree.nodes{for c in &n.components{for v in c.props.values(){
            let mut value=v.clone();value.map_node_references(&mut |id|{if !source_ids.contains(&id){external+=1;}Some(id)});
        }}}
        if external>0{self.console.warn(format!("{external} external scene references are cleared in the reusable prefab file only"));}
        if let Err(error)=self.validate_reusable_nodes(&prefab.nodes){self.console.error(error);return None;}
        if let Some(r) = prefab.nodes.iter_mut().find(|n| n.id == prefab.root) {
            r.position = crate::domain::Vec3::ZERO;
        }
        let base = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let file = (0..)
            .map(|i| {
                if i == 0 {
                    format!("{base}.prefab")
                } else {
                    format!("{base}-{i:03}.prefab")
                }
            })
            .find(|f| self.asset(&format!("{folder}/{f}")).is_none())
            .expect("infinite");
        let url = match self
            .asset_repo
            .create_file(folder, &file, prefab.to_json().as_bytes())
        {
            Ok(u) => u,
            Err(e) => {
                self.console.error(e);
                return None;
            }
        };
        self.refresh_assets();
        let uuid = self.asset(&url).map(|a| a.uuid.clone()).unwrap_or_default();
        // Link the nodes, in the same order the prefab stored them.
        let links=crate::domain::prefab::links_for_instance(&tree,&prefab,&uuid,&url);
        self.execute(Box::new(super::commands::SetPrefabLinks::new(
            "Create prefab",
            links,
        )));
        self.console.info(format!("Created prefab {url}"));
        Some(url)
    }

    /// Instantiate a prefab under `parent` (default: the selection or the scene root).
    pub fn instantiate_prefab(
        &mut self,
        url_or_uuid: &str,
        parent: Option<NodeId>,
        position: Option<crate::domain::Vec3>,
    ) -> Option<NodeId> {
        let (asset, prefab) = match self.load_prefab(url_or_uuid) {
            Ok(x) => x,
            Err(e) => {
                self.console.error(e);
                return None;
            }
        };
        let parent=parent.unwrap_or_else(||self.insertion_parent());
        if !self.scene.contains(parent)||self.refuse_editor_locked(parent,false){return None;}
        if let Err(error)=self.validate_reusable_nesting(&asset.uuid,parent){self.console.error(error);return None;}
        let index = self
            .scene
            .node(parent)
            .map(|p| p.children.len())
            .unwrap_or(0);
        let required=prefab.nodes.iter().map(|n|1+n.components.len()).sum::<usize>();
        if !self.scene.can_allocate_ids(required){self.console.error("Prefab instance IDs exhausted");return None;}
        let mut tree=match prefab.instantiate_checked(&mut self.scene,parent,index,&asset.uuid,&asset.url){Ok(t)=>t,Err(e)=>{self.console.error(e);return None;}};
        let root = tree.root;
        let base = asset.name.trim_end_matches(".prefab").to_owned();
        let unique = self.scene.unique_child_name(parent, &base);
        if let Some(r) = tree.nodes.iter_mut().find(|n| n.id == root) {
            r.name = unique;
            if let Some(p) = position {
                r.position = p;
            }
        }
        if self.execute(Box::new(super::commands::InsertSubtree::new(
            &format!("Instantiate {base}"),
            tree,
        ))) {
            self.selection.select_node(root);
            Some(root)
        } else {
            None
        }
    }

    /// Nodes of the instance that differ from the prefab, or None when it isn't an instance.
    pub fn prefab_overrides(&self, root: NodeId) -> Option<usize> {
        let link = self.scene.node(root)?.prefab.clone()?;
        let (_, prefab) = self.load_prefab(&link.asset).ok()?;
        let tree=self.scene.snapshot(root)?;
        if crate::domain::semantic::managed_prefab::has_graph(&tree.nodes)||crate::domain::semantic::managed_prefab::has_graph(&prefab.nodes){
            let mut local=crate::domain::prefab::PrefabAsset::from_subtree_checked(&tree,Some(&prefab)).ok()?;
            if let (Some(n),Some(b))=(local.nodes.iter_mut().find(|n|n.id==local.root),prefab.nodes.iter().find(|n|n.id==prefab.root)){n.name=b.name.clone();n.position=b.position;n.rotation=b.rotation;n.scale=b.scale;}
            return crate::domain::prefab::diff_prefabs_checked(&prefab,&local).ok().map(|d|d.count());
        }
        Some(crate::domain::prefab::count_overrides(&tree,&prefab))
    }

    /// Write the instance back into its prefab; other instances in the scene are updated.
    pub fn apply_prefab(&mut self, root: NodeId) {
        if self.editor_has_locks(){self.console.warn("Unlock scene nodes before propagating prefab asset changes");return;}
        if self.prefab_edit.is_some() { self.console.warn("Exit Prefab Stage before writing other prefab assets"); return; }
        let Some(link) = self.scene.node(root).and_then(|n| n.prefab.clone()) else {
            return;
        };
        let Some(tree) = self.scene.snapshot(root) else {
            return;
        };
        let Some(asset) = self.asset(&link.asset).cloned() else {
            self.console
                .error("The prefab asset is missing; unlink the instance or recreate the prefab");
            return;
        };
        let old_base=match self.load_prefab(&asset.uuid){Ok((_,p))=>Some(p),Err(e)=>{self.console.error(e);return;}};
        let mut prefab=match crate::domain::prefab::PrefabAsset::from_subtree_checked(&tree,old_base.as_ref()){Ok(p)=>p,Err(e)=>{self.console.error(e);return;}};
        // The root's place in this scene is not part of the prefab.
        if let Ok((_, old)) = self.load_prefab(&asset.uuid)
            && let (Some(r), Some(o)) = (
                prefab.nodes.iter_mut().find(|n| n.id == prefab.root),
                old.nodes.iter().find(|n| n.id == old.root),
            )
        {
            r.position = o.position;
            r.name = o.name.clone();
        }
        // A variant keeps only what differs from its base; the base is left alone.
        let (text, resolved) = match self.prefab_file(&asset.uuid).map(|x| x.1) {
            Ok(crate::domain::prefab::PrefabFile::Variant(v)) => match self
                .resolve_prefab(&v.base, None)
            {
                Ok(base) => {
                    let o=match crate::domain::prefab::diff_prefabs_checked(&base,&prefab){Ok(o)=>o,Err(e)=>{self.console.error(e);return;}};
                    let resolved=match crate::domain::prefab::apply_overrides_checked(&base,&o){Ok(p)=>p,Err(e)=>{self.console.error(e);return;}};
                    if !resolved.equivalent_variant_graph(&prefab){self.console.warn("Variant cannot represent these inherited structural changes");return;}
                    let base_url = self
                        .asset(&v.base)
                        .map(|a| a.url.clone())
                        .unwrap_or(v.base_url.clone());
                    (
                        crate::domain::prefab::PrefabVariant::new(&v.base, &base_url, o).to_json(),
                        resolved,
                    )
                }
                Err(e) => {
                    self.console.error(e);
                    return;
                }
            },
            _ => (prefab.to_json(), prefab.clone()),
        };
        if let Err(error)=self.validate_prefab_candidate(&asset.uuid,&text){self.console.error(error);return;}
        let saved = prefab;
        let prefab = resolved;
        let old_resolved = self.load_prefab(&asset.uuid).ok().map(|(_, p)| p);
        let before = self.asset_repo.read_text(&asset.url).ok();
        let mut cmds: Vec<Box<dyn Command>> = vec![Box::new(super::commands::WriteAssetText::new(
            self.asset_repo.clone(),
            &asset.url,
            before,
            text,
        ))];
        // Nested instances inside the applied prefab keep their own link. The rest point at this asset.
        let links=crate::domain::prefab::links_for_instance(&tree,&saved,&asset.uuid,&asset.url);
        cmds.push(Box::new(super::commands::SetPrefabLinks::new(
            "Apply prefab",
            links,
        )));
        // Other instances follow the new prefab, and so do instances of its variants.
        // A host prefab that embeds this one is rewritten once; its scene instances are reverted
        // from that rewrite. A nested root inside a host instance is not reverted on its own.
        let editing = self.prefab_edit.as_ref().map(|s| s.url.clone());
        let hosts=match self.refreshed_host_prefabs(&asset,old_resolved.as_ref(),&prefab,editing.as_deref()){Ok(v)=>v,Err(e)=>{self.console.error(e);return;}};
        let mut planned: Vec<(NodeId, crate::domain::prefab::PrefabAsset, AssetInfo)> = Vec::new();
        let others: Vec<(NodeId, String)> = self
            .scene
            .nodes()
            .filter(|n| n.id != root)
            .filter_map(|n| {
                n.prefab
                    .as_ref()
                    .filter(|l| l.root)
                    .map(|l| (n.id, l.asset.clone()))
            })
            .filter(|(_, a)| self.prefab_inherits(a, &asset.uuid))
            .collect();
        for (o, other_asset) in &others {
            let (p, a) = if *other_asset == asset.uuid {
                (prefab.clone(), asset.clone())
            } else {
                match (
                    self.resolve_prefab(other_asset, Some((&asset.uuid, &prefab))),
                    self.asset(other_asset).cloned(),
                ) {
                    (Ok(p), Some(a)) => (p, a),
                    _ => {if crate::domain::semantic::managed_prefab::has_graph(&prefab.nodes){self.console.error("Managed Apply blocked by stale dependent variant");return;}continue;},
                }
            };
            planned.push((*o, p, a));
        }
        for (host, updated) in &hosts {
            let before = self.asset_repo.read_text(&host.url).ok();
            cmds.push(Box::new(super::commands::WriteAssetText::new(
                self.asset_repo.clone(),
                &host.url,
                before,
                updated.to_json(),
            )));
            for n in self.scene.nodes() {
                if n.id == root {
                    continue;
                }
                if n.prefab
                    .as_ref()
                    .is_some_and(|l| l.root && l.asset == host.uuid)
                {
                    planned.push((n.id, updated.clone(), host.clone()));
                }
            }
        }
        let ids: std::collections::BTreeSet<NodeId> =
            planned.iter().map(|(id, _, _)| *id).collect();
        planned.retain(|(id, _, _)| !Self::has_ancestor_in(&self.scene, *id, &ids));
        let updated_count = planned.len();
        let managed=crate::domain::semantic::managed_prefab::has_graph(&prefab.nodes)||old_resolved.as_ref().is_some_and(|p|crate::domain::semantic::managed_prefab::has_graph(&p.nodes));
        for (o, mut p, a) in planned {
            if managed{
                let merged=self.preserve_managed_instance_overrides(o,&a,&p);
                match merged{Ok(next)=>p=next,Err(e)=>{self.console.error(format!("Managed Apply kept all source data: {e}"));return;}}
            }
            if let Some(c) = self.revert_commands(o, &p, &a) {cmds.extend(c);}
            else if managed{self.console.error("Managed Apply aborted; dependent instance cannot be updated safely");return;}
        }
        if self.execute(Box::new(Batch::new("Apply prefab", cmds))) {
            self.console.info(format!(
                "Applied to {} ({} other instance(s) updated)",
                asset.url, updated_count
            ));
        }
    }

    fn preserve_managed_instance_overrides(&self, root:NodeId,asset:&AssetInfo,next:&crate::domain::prefab::PrefabAsset)->Result<crate::domain::prefab::PrefabAsset,String>{
        let (_,old)=self.load_prefab(&asset.uuid)?;
        let tree=self.scene.snapshot(root).ok_or("Instance disappeared")?;
        let mut local=crate::domain::prefab::PrefabAsset::from_subtree_checked(&tree,Some(&old))?;
        if let (Some(n),Some(b))=(local.nodes.iter_mut().find(|n|n.id==local.root),old.nodes.iter().find(|n|n.id==old.root)){n.name=b.name.clone();n.position=b.position;n.rotation=b.rotation;n.scale=b.scale;n.active=b.active;}
        let delta=crate::domain::prefab::diff_prefabs_checked(&old,&local)?;
        crate::domain::prefab::apply_overrides_checked(next,&delta)
    }

    /// Plain prefab files that contain an instance of `applied`, rewritten in memory.
    /// The open prefab-edit file is skipped so an unsaved outer edit is not overwritten.
    fn refreshed_host_prefabs(
        &mut self,
        applied: &AssetInfo,
        old_inner: Option<&crate::domain::prefab::PrefabAsset>,
        new_inner: &crate::domain::prefab::PrefabAsset,
        editing_url: Option<&str>,
    ) -> Result<Vec<(AssetInfo, crate::domain::prefab::PrefabAsset)>,String> {
        let Some(old_inner) = old_inner else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let hosts: Vec<AssetInfo> = self
            .assets
            .iter()
            .filter(|a| a.asset_type == "prefab" && a.uuid != applied.uuid)
            .cloned()
            .collect();
        for host in hosts {
            if editing_url == Some(host.url.as_str()) {
                continue;
            }
            let Ok((_, crate::domain::prefab::PrefabFile::Prefab(file))) =
                self.prefab_file(&host.uuid)
            else {
                continue;
            };
            if let Some(updated) = crate::domain::prefab::refresh_nested(
                &file,
                &applied.uuid,
                &applied.url,
                old_inner,
                new_inner,
            ) {
                out.push((host, updated));
            }else if file.nodes.iter().any(|n|n.prefab.as_ref().is_some_and(|l|l.root&&l.asset==applied.uuid)){
                if crate::domain::semantic::managed_prefab::has_graph(&file.nodes)||crate::domain::semantic::managed_prefab::has_graph(&new_inner.nodes)||crate::domain::semantic::managed_prefab::has_graph(&old_inner.nodes){
                    return Err(format!("Managed Apply blocked: dependent prefab {} has stale/conflicting references",host.url));
                }
                self.console.warn(format!("Dependent prefab {} retained: refresh would invalidate references",host.url));
            }
        }
        Ok(out)
    }

    fn has_ancestor_in(
        scene: &Scene,
        id: NodeId,
        ids: &std::collections::BTreeSet<NodeId>,
    ) -> bool {
        let mut cur = scene.node(id).and_then(|n| n.parent);
        while let Some(p) = cur {
            if ids.contains(&p) {
                return true;
            }
            cur = scene.node(p).and_then(|n| n.parent);
        }
        false
    }

    fn revert_commands(
        &mut self,
        root: NodeId,
        prefab: &crate::domain::prefab::PrefabAsset,
        asset: &AssetInfo,
    ) -> Option<Vec<Box<dyn Command>>> {
        let old = self.scene.node(root)?.clone();
        let parent = old.parent?;
        let index = self.scene.index_in_parent(root).unwrap_or(0);
        let previous=self.scene.snapshot(root)?;
        let key=|link:&crate::domain::prefab::PrefabLink|(link.asset.clone(),link.file_id,link.root);
        let mut prior:BTreeMap<(String,u64,bool),Vec<NodeId>>=BTreeMap::new();
        for n in &previous.nodes{if let Some(link)=&n.prefab{
            let k=link.scope(&asset.uuid).map(|scope|(asset.uuid.clone(),scope.file_id,n.id==root)).unwrap_or_else(||key(link));
            prior.entry(k).or_default().push(n.id);
        }}
        let expected_key=|n:&Node|{
            let outer=(asset.uuid.clone(),n.id.0,n.id==prefab.root);
            if prior.contains_key(&outer){outer}else{n.prefab.as_ref().map(&key).unwrap_or(outer)}
        };
        let mut expected:BTreeMap<(String,u64,bool),usize>=BTreeMap::new();
        for n in &prefab.nodes{*expected.entry(expected_key(n)).or_default()+=1;}
        let mut ids=BTreeMap::<NodeId,NodeId>::new();
        ids.insert(prefab.root,root);
        for n in &prefab.nodes{
            if n.id==prefab.root{continue;}
            let k=expected_key(n);
            if expected.get(&k)==Some(&1)&&let Some([id])=prior.get(&k).map(Vec::as_slice){
                if *id!=root{ids.insert(n.id,*id);}
            }
        }
        let retained:std::collections::BTreeSet<_>=ids.values().copied().collect();
        let before:std::collections::BTreeSet<_>=previous.nodes.iter().map(|n|n.id).collect();
        for removed in before.difference(&retained){
            if self.scene.nodes().filter(|n|!before.contains(&n.id)).any(|n|n.components.iter().any(|c|c.props.values().any(|v|v.references_node(*removed)))){
                self.console.warn("Prefab update would remove an externally referenced node; instance retained");
                return None;
            }
        }
        let required=prefab.nodes.iter().map(|n|1+n.components.len()).sum::<usize>();
        if !self.scene.can_allocate_ids(required){self.console.error("Prefab instance IDs exhausted");return None;}
        let mut tree=match prefab.instantiate_checked(&mut self.scene,parent,index,&asset.uuid,&asset.url){Ok(t)=>t,Err(e)=>{self.console.error(e);return None;}};
        let remap:BTreeMap<_,_>=tree.nodes.iter().zip(&prefab.nodes)
            .filter_map(|(copy,file)|ids.get(&file.id).map(|id|(copy.id,*id))).collect();
        let new_root = tree.root;
        use crate::domain::semantic::managed_prefab as managed;
        let mut component_remap=managed::ComponentMap::new();
        for (copy,file) in tree.nodes.iter().zip(&prefab.nodes){
            let prior=ids.get(&file.id).and_then(|id|previous.nodes.iter().find(|n|n.id==*id));
            let scope=prior.and_then(|n|n.prefab.as_ref()?.scope(&asset.uuid));
            for (c,f) in copy.components.iter().zip(&file.components){
                let stable=scope.as_ref().and_then(|s|s.file_components.iter().find(|(_,id)|**id==f.id).map(|(id,_)|*id))
                    .filter(|id|prior.is_some_and(|n|n.component_by_id(*id).is_some_and(|c|c.type_id==f.type_id)));
                component_remap.insert(c.id,stable.unwrap_or(c.id));
            }
        }
        let complete_nodes:managed::NodeMap=tree.nodes.iter().map(|n|(n.id,remap.get(&n.id).copied().unwrap_or(n.id))).collect();
        // All managed references of the new prefab are in the allocated tree.
        if let Err(e)=managed::remap_nodes(&mut tree.nodes,&complete_nodes,&component_remap){self.console.error(e);return None;}
        for n in &mut tree.nodes {
            let was_root=n.id==new_root;
            n.id=remap.get(&n.id).copied().unwrap_or(n.id);
            n.parent=n.parent.map(|id|remap.get(&id).copied().unwrap_or(id));
            for child in &mut n.children{*child=remap.get(child).copied().unwrap_or(*child);}
            for component in &mut n.components{
                component.id=component_remap[&component.id];
                for value in component.props.values_mut(){value.map_node_references(&mut |id|Some(remap.get(&id).copied().unwrap_or(id)));}
            }
            if let Some(link)=n.prefab.as_mut(){link.remap_components(&component_remap);}
            if was_root {
                n.name = old.name.clone();
                n.position = old.position;
                n.rotation = old.rotation;
                n.scale = old.scale;
                n.active = old.active;
            }
        }
        tree.root = root;
        let prospective:Vec<_>=self.scene.nodes().filter(|n|!before.contains(&n.id)).cloned().chain(tree.nodes.iter().cloned()).collect();
        if let Err(e)=managed::validate_scope(&prospective){self.console.warn(format!("Prefab update blocked: {e}"));return None;}
        Some(vec![
            Box::new(RemoveNode::new(root)),
            Box::new(InsertSubtree::new("Revert prefab", tree)),
        ])
    }

    /// Throw away the instance's changes: rebuild it from the prefab.
    pub fn revert_prefab(&mut self, root: NodeId) {
        if self.refuse_editor_locked(root,true){return;}
        let Some(link) = self.scene.node(root).and_then(|n| n.prefab.clone()) else {
            return;
        };
        let (asset, prefab) = match self.load_prefab(&link.asset) {
            Ok(x) => x,
            Err(e) => {
                self.console.error(e);
                return;
            }
        };
        if let Some(cmds) = self.revert_commands(root, &prefab, &asset) {
            if self.execute(Box::new(Batch::new("Revert prefab", cmds))){self.selection.select_node(root);}
        }
    }

    /// Write a single overridden field back to the prefab. Other instances change only when
    /// they still have the old value. Does not Apply the rest of the instance.
    pub fn apply_prefab_field(&mut self, node: NodeId, field: crate::domain::prefab::PrefabField) {
        if matches!(&field,crate::domain::prefab::PrefabField::ComponentProp{name,..} if name==crate::domain::semantic::managed_authoring::SLOT){self.console.warn("Use Managed Graph or typed Variant override rows, not raw property Apply/Revert");return;}
        if self.editor_has_locks(){self.console.warn("Unlock scene nodes before propagating prefab asset changes");return;}
        if self.prefab_edit.is_some() { self.console.warn("Exit Prefab Stage before writing other prefab assets"); return; }
        use crate::domain::prefab::{field_equals, field_is_override, set_prefab_field};
        let Some(source) = self.scene.node(node).cloned() else {
            return;
        };
        let Some(link) = source.prefab.clone() else {
            return;
        };
        let Ok((asset, resolved)) = self.load_prefab(&link.asset) else {
            return;
        };
        let Some(old_node) = resolved
            .nodes
            .iter()
            .find(|n| n.id.0 == link.file_id)
            .cloned()
        else {
            self.console
                .error("That node is not in the prefab any more");
            return;
        };
        let source=match self.prefab_field_to_file(node,&source,&field){
            Ok(n)=>n,Err(e)=>{self.console.error(e);return;}
        };
        if !field_is_override(&source, &old_node, &field) {
            return;
        }
        let (text, new_node) = match self.prefab_file(&asset.uuid).map(|x| x.1) {
            Ok(crate::domain::prefab::PrefabFile::Variant(v)) => {
                let Ok(base) = self.resolve_prefab(&v.base, None) else {
                    self.console.error("The variant's base prefab is missing");
                    return;
                };
                let mut next = resolved.clone();
                if !set_prefab_field(&mut next, link.file_id, &field, &source) {
                    self.console.error("Can't apply that property");
                    return;
                }
                let overrides=match crate::domain::prefab::diff_prefabs_checked(&base,&next){Ok(o)=>o,Err(e)=>{self.console.error(e);return;}};
                let written = next.nodes.iter().find(|n| n.id.0 == link.file_id).cloned();
                let base_url = self
                    .asset(&v.base)
                    .map(|a| a.url.clone())
                    .unwrap_or(v.base_url);
                (
                    crate::domain::prefab::PrefabVariant::new(&v.base, &base_url, overrides)
                        .to_json(),
                    written,
                )
            }
            Ok(crate::domain::prefab::PrefabFile::Prefab(mut file)) => {
                if !set_prefab_field(&mut file, link.file_id, &field, &source) {
                    self.console.error("Can't apply that property");
                    return;
                }
                let written = file.nodes.iter().find(|n| n.id.0 == link.file_id).cloned();
                (file.to_json(), written)
            }
            Err(e) => {
                self.console.error(e);
                return;
            }
        };
        let Some(new_node) = new_node else {
            return;
        };
        let before = self.asset_repo.read_text(&asset.url).ok();
        let mut cmds: Vec<Box<dyn Command>> = vec![Box::new(super::commands::WriteAssetText::new(
            self.asset_repo.clone(),
            &asset.url,
            before,
            text,
        ))];
        let targets: Vec<NodeId> = self
            .scene
            .nodes()
            .filter(|n| n.id != node)
            .filter_map(|n| {
                let l = n.prefab.as_ref()?;
                (l.file_id == link.file_id && self.prefab_inherits(&l.asset, &link.asset))
                    .then_some(n.id)
            })
            .collect();
        for id in targets {
            let Some(inst) = self.scene.node(id).cloned() else {
                continue;
            };
            let Ok(old_local)=self.prefab_field_to_instance(id,&old_node,&field)else{continue};
            let Ok(new_local)=self.prefab_field_to_instance(id,&new_node,&field)else{continue};
            if !field_equals(&inst, &old_local, &field) {continue;}
            if let Some(cmd) = field_edit(id, &inst, &field, &new_local) {
                cmds.push(cmd);
            }
        }
        if self.execute(Box::new(Batch::new("Apply property", cmds))) {
            self.console
                .info(format!("Applied one property to {}", asset.url));
        }
    }

    /// Put one field back to the prefab value. The prefab file is not changed.
    pub fn revert_prefab_field(&mut self, node: NodeId, field: crate::domain::prefab::PrefabField) {
        if matches!(&field,crate::domain::prefab::PrefabField::ComponentProp{name,..} if name==crate::domain::semantic::managed_authoring::SLOT){self.console.warn("Use Managed Graph or typed Variant override rows, not raw property Apply/Revert");return;}
        use crate::domain::prefab::{field_equals, field_is_override};
        let Some(inst) = self.scene.node(node).cloned() else {
            return;
        };
        let Some(link) = inst.prefab.clone() else {
            return;
        };
        let Ok((_, prefab)) = self.load_prefab(&link.asset) else {
            return;
        };
        let Some(src) = prefab.nodes.iter().find(|n| n.id.0 == link.file_id) else {
            return;
        };
        let src=match self.prefab_field_to_instance(node,src,&field){Ok(n)=>n,Err(e)=>{self.console.error(e);return;}};
        if field_equals(&inst, &src, &field) || !field_is_override(&inst, &src, &field) {
            return;
        }
        if let Some(cmd) = field_edit(node, &inst, &field, &src) {
            self.execute(cmd);
        }
    }

    /// Drop one stored override from a variant file. Scene instances of that variant follow
    /// the base again for that field. A variant file stays a diff: this never writes the node list.
    pub fn revert_variant_override(&mut self, url: &str, target: prefab::OverrideTarget) {
        if self.editor_has_locks(){self.console.warn("Unlock scene nodes before propagating prefab asset changes");return;}
        if self.prefab_edit.is_some() { self.console.warn("Exit Prefab Stage before writing other prefab assets"); return; }
        let Some(asset) = self.asset(url).cloned() else {
            self.console.error(format!("prefab {url} not found"));
            return;
        };
        let Ok((_, prefab::PrefabFile::Variant(mut variant))) = self.prefab_file(&asset.uuid)
        else {
            self.console.error("Override list is for a prefab variant");
            return;
        };
        let managed=!variant.overrides.managed_component_overrides.is_empty();
        if !prefab::drop_override(&mut variant.overrides, &target) {
            return;
        }
        let base = match self.resolve_prefab(&variant.base, None) {
            Ok(p) => p,
            Err(e) => {
                self.console.error(e);
                return;
            }
        };
        let resolved=match prefab::apply_overrides_checked(&base,&variant.overrides){Ok(p)=>p,Err(e)=>{self.console.error(e);return;}};
        let base_url = self
            .asset(&variant.base)
            .map(|a| a.url.clone())
            .unwrap_or(variant.base_url.clone());
        let text =
            prefab::PrefabVariant::new(&variant.base, &base_url, variant.overrides).to_json();
        if let Err(error)=self.validate_prefab_candidate(&asset.uuid,&text){self.console.error(error);return;}
        let before = self.asset_repo.read_text(&asset.url).ok();
        let mut cmds: Vec<Box<dyn Command>> = vec![Box::new(super::commands::WriteAssetText::new(
            self.asset_repo.clone(),
            &asset.url,
            before,
            text,
        ))];
        let roots: Vec<(NodeId, String)> = self
            .scene
            .nodes()
            .filter_map(|n| {
                n.prefab
                    .as_ref()
                    .filter(|l| l.root)
                    .map(|l| (n.id, l.asset.clone()))
            })
            .filter(|(_, a)| self.prefab_inherits(a, &asset.uuid))
            .collect();
        let mut planned = Vec::new();
        for (id, other) in roots {
            let (p, a) = if other == asset.uuid {
                (resolved.clone(), asset.clone())
            } else {
                match (
                    self.resolve_prefab(&other, Some((&asset.uuid, &resolved))),
                    self.asset(&other).cloned(),
                ) {
                    (Ok(p), Some(a)) => (p, a),
                    _ => {if managed{self.console.error("Revert blocked by stale managed descendant variant");return;}continue;},
                }
            };
            planned.push((id, p, a));
        }
        let ids: std::collections::BTreeSet<NodeId> =
            planned.iter().map(|(id, _, _)| *id).collect();
        planned.retain(|(id, _, _)| !Self::has_ancestor_in(&self.scene, *id, &ids));
        for (id, mut p, a) in planned {
            if managed{match self.preserve_managed_instance_overrides(id,&a,&p){Ok(next)=>p=next,Err(e)=>{self.console.error(e);return;}}}
            if let Some(c)=self.revert_commands(id,&p,&a){cmds.extend(c);}else if managed{self.console.error("Managed variant revert aborted; source unchanged");return;}
        }
        if self.execute(Box::new(Batch::new("Revert override", cmds))) {
            self.console
                .info(format!("Reverted one override on {}", asset.url));
        }
    }

    /// Make the instance plain nodes again.
    pub fn unlink_prefab(&mut self, root: NodeId) {
        let links: Vec<_> = self
            .scene
            .descendants(root)
            .into_iter()
            .map(|n| (n, None))
            .collect();
        self.execute(Box::new(super::commands::SetPrefabLinks::new(
            "Unlink prefab",
            links,
        )));
    }

    // ---- ScriptableObjects ------------------------------------------------------------------

    /// Create a data asset of `type_id` with its default values in `parent` folder.
    pub fn create_scriptable(&mut self, parent: &str, type_id: &str) -> Option<String> {
        let schema = self.schemas.get(type_id).filter(|s| s.scriptable)?.clone();
        let base = schema.label().replace(char::is_whitespace, "");
        let name = (0..)
            .map(|i| {
                if i == 0 {
                    format!("New{base}.asset")
                } else {
                    format!("New{base}-{i:03}.asset")
                }
            })
            .find(|n| self.asset(&format!("{parent}/{n}")).is_none())
            .expect("infinite");
        let asset = crate::domain::scriptable::ScriptableAsset::new(&schema);
        let url = match self
            .asset_repo
            .create_file(parent, &name, asset.to_json().as_bytes())
        {
            Ok(u) => u,
            Err(e) => {
                self.console.error(e);
                return None;
            }
        };
        self.console.log(format!("Created {url}"));
        self.refresh_assets();
        self.selection.set(Selection::Asset(url.clone()));
        Some(url)
    }

    pub fn load_scriptable(
        &self,
        url: &str,
    ) -> Result<crate::domain::scriptable::ScriptableAsset, String> {
        crate::domain::scriptable::ScriptableAsset::from_json(&self.asset_repo.read_text(url)?)
    }

    /// Save a data asset as an undoable step (consecutive edits of one field merge).
    pub fn save_scriptable(
        &mut self,
        url: &str,
        asset: &crate::domain::scriptable::ScriptableAsset,
        gesture: Option<u64>,
    ) -> bool {
        let before = match self.load_scriptable(url) {
            Ok(b) => b,
            Err(e) => {
                self.console.error(format!("Can't save {url}: {e}"));
                return false;
            }
        };
        let cmd = super::commands::EditDataAsset::new(
            self.asset_repo.clone(),
            url,
            before,
            asset.clone(),
        );
        self.execute_gesture(Box::new(cmd), gesture)
    }

    /// Inspector performs an optimistic checked edit against its cached typed
    /// source. Keep unrelated raw fields and the asset envelope, and preserve
    /// the original exact bytes for Undo.
    pub(crate) fn save_scriptable_inspector(&mut self,url:&str,expected:&crate::domain::scriptable::ScriptableAsset,asset:&crate::domain::scriptable::ScriptableAsset,gesture:Option<u64>)->bool{
        let result=(||->Result<(String,String),String>{
            if self.asset_identity_busy(){return Err("Data asset edit unavailable while busy".into());}
            let before=self.asset_repo.read_text(url)?;
            let current=crate::domain::scriptable::ScriptableAsset::from_json(&before)?;
            if &current!=expected||asset.type_id!=current.type_id{return Err("Data asset changed on disk; reload before editing".into());}
            let mut value:serde_json::Value=serde_json::from_str(&before).map_err(|e|e.to_string())?;
            let props=value.as_object_mut().ok_or("Invalid asset envelope")?.entry("props")
                .or_insert_with(||serde_json::json!({})).as_object_mut().ok_or("Invalid data properties")?;
            // Ordinary Inspector edits never delete a property from its map.
            for (key,next) in &asset.props{
                if current.props.get(key)==Some(next){continue;}
                let encoded=serde_json::to_value(next).map_err(|e|e.to_string())?;
                if let Some(old)=props.get_mut(key).and_then(serde_json::Value::as_object_mut){
                    let new=encoded.as_object().ok_or("Invalid tagged property")?;
                    for member in ["t","v"]{
                        if let Some(v)=new.get(member){old.insert(member.into(),v.clone());}else{old.remove(member);}
                    }
                }else{props.insert(key.clone(),encoded);}
            }
            let after=serde_json::to_string_pretty(&value).map_err(|e|e.to_string())?;
            Ok((before,after))
        })();
        match result{
            Ok((before,after))=>self.execute_gesture(Box::new(super::commands::EditAssetText{repo:self.asset_repo.clone(),url:url.into(),before,after}),gesture),
            Err(e)=>{self.console.warn(e);false}
        }
    }

    pub(crate) fn save_tile_authoring_asset(&mut self,url:&str,before:&str,after:String)->bool{
        if self.asset_identity_busy(){return false}
        self.execute_gesture(Box::new(super::commands::EditAssetText{
            repo:self.asset_repo.clone(),url:url.into(),before:before.into(),after
        }),None)
    }

    pub(crate) fn save_renderer_asset(&mut self, url: &str, before: &str, after: String) -> bool {
        self.execute_gesture(Box::new(super::commands::EditAssetText {
            repo: self.asset_repo.clone(), url: url.into(), before: before.into(), after,
        }), None)
    }

    pub fn asset(&self, url_or_uuid: &str) -> Option<&AssetInfo> {
        self.assets
            .iter()
            .find(|a| a.url == url_or_uuid || a.uuid == url_or_uuid)
    }

    pub(crate) fn asset_reference(&self,uuid:&str,fallback:&str)->Option<&AssetInfo>{
        if self.asset_repo.identity_migrated(){self.assets.iter().find(|a|a.uuid==uuid)}else{self.asset(uuid).or_else(||self.asset(fallback))}
    }
    pub(crate) fn asset_identity_busy(&self)->bool{
        self.playing||self.runtime_reserved()||self.build_busy()||self.packages_busy()
    }
    pub fn migrate_asset_identities(&mut self)->Result<usize,String>{
        if self.asset_identity_busy(){return Err("Asset metadata unavailable while busy".into())}
        let count=self.asset_repo.migrate_identities()?;
        self.refresh_assets();Ok(count)
    }
    pub fn repair_asset_identity_move(&mut self,old:&str,new:&str)->Result<(),String>{
        if self.asset_identity_busy()||self.workspace_owns_path(old)||self.workspace_owns_path(new){return Err("Close affected scene/prefab or stop runtime/build before repair".into())}
        self.asset_repo.repair_identity_move(old,new)?;self.refresh_assets();Ok(())
    }
    pub fn repair_asset_identity_collision(&mut self,keep:&str,change:&str)->Result<(),String>{
        if self.asset_identity_busy()||self.workspace_owns_path(keep)||self.workspace_owns_path(change){return Err("Close affected scene/prefab or stop runtime/build before repair".into())}
        self.asset_repo.repair_identity_collision(keep,change)?;self.refresh_assets();Ok(())
    }
    pub fn retire_missing_asset_identity(&mut self,url:&str)->Result<(),String>{
        if self.asset_identity_busy()||self.workspace_owns_path(url){return Err("Close affected scene/prefab or stop runtime/build before retirement".into())}
        self.asset_repo.retire_missing_identity(url)?;self.refresh_assets();Ok(())
    }
    pub fn move_asset(&mut self,url:&str,folder:&str)->Result<String,String>{
        if self.playing||self.runtime_reserved()||self.build_busy()||self.packages_busy(){return Err("Asset move unavailable while runtime/build/package is busy".into())}
        if self.workspace_owns_path(url){return Err("Close open scene or prefab stage before moving its asset".into())}
        let result=self.asset_repo.move_asset(url,folder)?;
        self.refresh_assets();
        self.selection.set(Selection::Asset(result.clone()));
        Ok(result)
    }
    pub fn assets_repo(&self) -> &dyn AssetRepository {
        self.asset_repo.as_ref()
    }

    pub fn create_asset_folder(&mut self, parent: &str) {
        let name = (0..).map(|i| {
            if i == 0 {
                "New Folder".to_owned()
            } else {
                format!("New Folder-{i:03}")
            }
        });
        let name = name
            .into_iter()
            .find(|n| self.asset(&format!("{parent}/{n}")).is_none())
            .expect("infinite");
        match self.asset_repo.create_folder(parent, &name) {
            Ok(u) => self.console.log(format!("Created {u}")),
            Err(e) => self.console.error(e),
        }
        self.refresh_assets();
    }

    /// Mark a folder editor-only (its scripts customise the editor and are never built), or unmark it.
    pub fn set_editor_only(&mut self, folder_url: &str, on: bool) {
        let marker = crate::domain::asset::EDITOR_ONLY_MARKER;
        let r = if on {
            self.asset_repo
                .create_file(
                    folder_url,
                    marker,
                    b"This folder is editor-only: not built into the game.\n",
                )
                .map(|_| ())
        } else {
            self.asset_repo.delete(&format!("{folder_url}/{marker}"))
        };
        match r {
            Ok(()) => self.console.log(format!(
                "{folder_url} is {}",
                if on {
                    "editor-only (not built)"
                } else {
                    "built again"
                }
            )),
            Err(e) => self.console.error(e),
        }
        self.refresh_assets();
    }

    /// Create a folder with an exact name (no numbering).
    pub fn create_asset_folder_named(&mut self, parent: &str, name: &str) {
        if let Err(e) = self.asset_repo.create_folder(parent, name) {
            self.console.error(e);
        }
        self.refresh_assets();
    }

    pub fn create_asset_file(&mut self, parent: &str, name: &str, contents: &[u8]) {
        match self.asset_repo.create_file(parent, name, contents) {
            Ok(u) => self.console.log(format!("Created {u}")),
            Err(e) => self.console.error(e),
        }
        self.refresh_assets();
    }

    pub fn delete_asset(&mut self, url: &str) {
        if self.workspace_owns_path(url) {
            self.console.warn("Close the open scene or prefab stage before changing its asset path");
            return;
        }
        match self.asset_repo.delete(url) {
            Ok(()) => self.console.log(format!("Deleted {url}")),
            Err(e) => self.console.error(e),
        }
        if matches!(self.selection.current(), Selection::Asset(u) if u == url) {
            self.selection.clear();
        }
        self.refresh_assets();
    }

    pub fn rename_asset(&mut self, url: &str, name: &str) {
        if self.playing||self.runtime_reserved()||self.build_busy()||self.packages_busy(){self.console.warn("Asset rename unavailable while runtime/build/package is busy");return;}
        if self.workspace_owns_path(url) {
            self.console.warn("Close the open scene or prefab stage before changing its asset path");
            return;
        }
        match self.asset_repo.rename(url, name) {
            Ok(u) => {
                self.console.log(format!("Renamed to {u}"));
                if self.scene_url.as_deref() == Some(url) {
                    self.scene_url = Some(u.clone());
                }
                self.selection.set(Selection::Asset(u));
            }
            Err(e) => self.console.error(e),
        }
        self.refresh_assets();
    }

    // ---- build & preview ------------------------------------------------------------------------

    /// The composition root mirrors ownership, not the transient wire status.
    pub(crate) fn set_runtime_reservation(&mut self, state: Option<RuntimeReservation>) {
        if state.is_some() { self.invalidate_layout_import_preview(); }
        self.runtime_reservation = state;
    }

    pub fn physics_preview_reserved(&self) -> bool {
        self.runtime_reservation == Some(RuntimeReservation::Physics)
    }

    pub fn runtime_reserved(&self) -> bool { self.runtime_reservation.is_some() }

    fn allow_runtime_operation(&mut self) -> bool {
        if self.prefab_edit.is_some() { self.console.warn("Exit Prefab Stage before Play or Build"); return false; }
        let warning = match self.runtime_reservation {
            None => return true,
            Some(RuntimeReservation::Physics) => "Stop the physics debug session and wait for cleanup first",
            Some(RuntimeReservation::Game) => "Stop Game and wait for cleanup first",
            Some(RuntimeReservation::GameQuarantined) => "Game cleanup unconfirmed. Runtime operations are blocked",
        };
        self.console.warn(warning);
        false
    }

    /// Visual preview only. Capture once at admission and never apply
    /// preview state back to the authored graph or history on Stop.
    pub fn toggle_editor_preview(&mut self) {
        if self.playing {
            self.stop_editor_preview();
            return;
        }
        if !self.allow_runtime_operation() { return; }
        self.visual_preview_generation = self.visual_preview_generation.wrapping_add(1);
        let project = &self.profile.project;
        self.visual_preview = Some(EditorVisualPreview {
            scene: self.scene.clone(),
            design: (project.design_width, project.design_height),
            fit: (project.fit_width, project.fit_height),
            generation: self.visual_preview_generation,
        });
        self.invalidate_layout_import_preview();
        self.playing = true;
        self.ui_requests.push(UiRequest::OpenPanel("game".into()));
        self.console.info("Visual preview in editor started (Game panel; no Engine runtime)");
    }

    pub fn stop_editor_preview(&mut self) {
        let was_playing = self.playing;
        self.playing = false;
        self.visual_preview = None;
        if was_playing { self.console.info("Preview in editor stopped"); }
    }

    pub fn visual_preview(&self) -> Option<&EditorVisualPreview> {
        if self.playing { self.visual_preview.as_ref() } else { None }
    }

    pub fn set_builder(
        &mut self,
        b: Box<dyn super::build::Builder>,
        l: Box<dyn super::build::Launcher>,
    ) {
        self.shader_batch_receipt = match b.load_shader_batch_receipt() {
            Ok(Some(sha)) if super::semantic_generation::valid_fingerprint(&sha) => {
                self.console.info("Restored machine-local shader batch receipt; incremental build will verify previous output");
                Some(sha)
            }
            Ok(None) => None,
            Ok(Some(_)) => {
                self.console.warn("Invalid machine-local shader batch receipt; use full compile");
                None
            }
            Err(e) => {
                self.console.warn(format!("Shader batch receipt unavailable; use full compile: {e}"));
                None
            }
        };
        self.builder = Some(std::sync::Arc::from(b));
        self.launcher = Some(l);
    }

    /// interface -> component classes implementing it (from scripts and extensions).
    pub fn interface_implementations(&self) -> BTreeMap<String, Vec<String>> {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for s in self.schemas.iter() {
            for i in &s.implements {
                m.entry(i.clone()).or_default().push(s.id.clone());
            }
        }
        m
    }

    /// Run the build pipeline with `opts`; the report is kept in `last_build`.
    pub fn build(
        &mut self,
        opts: &super::build::BuildOptions,
    ) -> Option<super::build::BuildReport> {
        if let Some(intent)=self.build_options.feature_profile_snapshot.as_ref().or(opts.feature_profile_snapshot.as_ref()){
            let e=intent.reject();self.console.error(e.clone());self.last_build=Some(Err(e));return None;
        }
        if !self.allow_runtime_operation() { return None; }
        if self.build_busy() || self.packages_busy() {
            let error = "Wait for the active build or package operation to finish".to_owned();
            self.console.error(error.clone());
            self.last_build = Some(Err(error));
            return None;
        }
        if opts.event_content.is_none()&&opts.shader_batches.is_none()&&opts.shader_artifacts.is_none()&&(opts.web_modules.is_none()||opts.native_event_production())&&let Err(e)=self.plugin_hooks.check_build(&self.scene){self.console.error(e.clone());self.last_build=Some(Err(e));return None;}
        let Some(builder) = &self.builder else {
            self.console.error("No build pipeline configured");
            return None;
        };
        let mut interfaces = self.script_interfaces.clone();
        interfaces.extend(self.interface_implementations().into_keys());
        let input = super::build::BuildInput {
            project_name: self.profile.project.name.clone(),
            scene: &self.scene,
            scene_url: self.scene_url.clone(),
            design: (
                self.profile.project.design_width,
                self.profile.project.design_height,
            ),
            interfaces,
            implementations: self.interface_implementations(),
        };
        let result = builder.build(&input, opts);
        self.finish_build(result, opts.preview)
    }

    fn finish_build(&mut self, result: Result<super::build::BuildReport, String>, preview: bool) -> Option<super::build::BuildReport> {
        let what = if preview { "Preview build" } else { "Build" };
        match result {
            Ok(r) => {
                if let Some(delivery)=&r.shader_delivery {
                    self.console.info(format!("Shader delivery published: {} packages, {} objects, {} bytes -> {}",
                        delivery.package_count,delivery.unique_object_count,delivery.unique_bytes,delivery.out_dir.display()));
                } else if let Some(plan)=&r.shader_transfer {
                    self.console.info(format!("Scoped shader transfer: {} packages, {} missing bytes, {} reused bytes (read-only)",
                        plan.packages.len(),plan.download_bytes,plan.reused_bytes));
                } else if let Some(delta)=&r.shader_delivery_delta {
                    self.console.info(format!("Shader delivery delta: {} missing bytes, {} reused bytes; no files modified",
                        delta.download_bytes,delta.reused_bytes));
                } else if let Some(inspection)=&r.shader_inspection {
                    self.console.info(format!("Shader discovery completed: {} groups, {} missing policies, {} skipped passes (no compilation or publication)",
                        inspection.groups.len(),inspection.missing_policy_count,inspection.skipped.len()));
                } else if let Some(shader) = &r.shader_batches {
                    self.shader_batch_receipt=Some(shader.index_sha256.clone());
                    self.console.info(format!("Shader batches ready in {} ms: {} groups ({} reused), {} unique bytes, cache {} hit / {} miss -> {} (runtime not qualified)",
                        r.millis,shader.index.batches.len(),shader.reused_groups,shader.index.unique_binary_bytes,shader.cache_hits,shader.cache_misses,shader.out_dir.display()));
                } else if let Some(shader) = &r.shader_artifacts {
                    let s = &shader.summary;
                    self.console.info(format!("Shader artifacts ready in {} ms: {} stages, {} pipelines, {} bytes, cache {}/{} hit -> {} (runtime not qualified)",
                        r.millis, s.stage_count, s.pipeline_count, s.binary_bytes, s.metrics.cache_hits,
                        s.metrics.unique_stages, shader.out_dir.display()));
                } else if let Some(module) = &r.web_modules {
                    self.console.info(format!("Module build done in {} ms: {} classes, {} entries -> {}",
                        r.millis, module.classes, module.entries.len(), module.out_dir.display()));
                } else {
                self.console.info(format!(
                    "{what} done in {} ms: {} scripts ({} editor blocks and {} #if lines removed, {} getComponent<T> rewritten), {} files -> {}",
                    r.millis,
                    r.scripts,
                    r.editor_blocks_removed,
                    r.directive_lines_removed,
                    r.generic_calls_rewritten + r.interface_calls_rewritten,
                    r.files_copied,
                    r.out_dir.display()
                ));
                }
                if let Some(semantic) = &r.semantic_preflight {
                    self.console.info(format!("Semantic preflight passed: {} classes, {} managed candidates", semantic.classes, semantic.managed_candidates));
                }
                for w in &r.warnings {
                    self.console.warn(w.clone());
                }
                self.last_build = Some(Ok(r.clone()));
                Some(r)
            }
            Err(e) => {
                self.console.error(format!("{what} failed: {e}"));
                self.last_build = Some(Err(e));
                None
            }
        }
    }

    pub fn build_busy(&self) -> bool { self.build_job.is_some() }

    pub fn build_stage(&self) -> Option<super::build::BuildStage> {
        self.build_job.as_ref().map(|job| job.control.stage())
    }

    pub fn shader_group_progress(&self) -> Option<(usize,usize)> {
        self.build_job.as_ref().and_then(|job|job.control.shader_group_progress())
    }

    pub fn cancel_build(&mut self) {
        if self.export_active.is_some(){
            while let Some((i,_))=self.export_pending.pop_front(){
                self.export_history[i].state=super::export_presets::JobState::Cancelled;
                self.export_history[i].message="Cancelled before start".into();
            }
        }
        if self.build_job.as_ref().is_some_and(|job| job.control.cancel()) {
            self.console.info("Build cancellation requested; waiting for the current operation");
        }
    }

    /// Closing the editor suppresses a pending browser launch even if publication
    /// has already started and can no longer be cancelled.
    pub fn request_build_shutdown(&mut self) {
        if let Some(job) = &mut self.build_job {
            job.open_browser = false;
        }
        self.cancel_build();
    }

    /// UI entry point. Keep the synchronous build method for non-UI callers.
    pub fn start_build(&mut self, opts: super::build::BuildOptions, open_browser: bool) {
        self.start_build_with_receipt(opts,open_browser,None);
    }

    pub fn has_shader_batch_receipt(&self)->bool { self.shader_batch_receipt.is_some() }

    pub fn start_shader_delivery_package(&mut self) {
        let Some(receipt)=self.shader_batch_receipt.clone() else {
            self.console.error("Compile shader batches first to obtain a trusted receipt");
            return;
        };
        self.start_shader_delivery_action(super::shader_delivery::ShaderDeliveryAction::Package { receipt });
    }

    pub fn start_shader_delivery_compare(&mut self, base_dir:std::path::PathBuf, base_sha256:String, target_sha256:String) {
        self.start_shader_delivery_action(super::shader_delivery::ShaderDeliveryAction::Compare {
            base_dir,base_sha256,target_sha256,
        });
    }

    pub fn start_shader_delivery_action(&mut self, action:super::shader_delivery::ShaderDeliveryAction) {
        if !self.allow_runtime_operation() { return; }
        if self.build_busy() || self.packages_busy() {
            self.console.warn("Wait for the active build or package operation to finish");
            return;
        }
        let Some(builder)=self.builder.clone() else {
            self.console.error("No build pipeline configured");
            return;
        };
        match super::build::BuildJob::start_shader_delivery(builder,action) {
            Ok(job)=>{self.console.info("Shader delivery operation started");self.build_job=Some(job);}
            Err(e)=>{self.console.error(e.clone());self.last_build=Some(Err(e));}
        }
    }

    pub fn start_incremental_shader_build(&mut self) {
        let Some(receipt)=self.shader_batch_receipt.clone() else {
            self.console.error("Compile shader batches first to obtain a trusted receipt");
            return;
        };
        self.start_build_with_receipt(self.build_options.clone(),false,Some(receipt));
    }

    fn start_build_with_receipt(&mut self, opts: super::build::BuildOptions, open_browser: bool, receipt:Option<String>) {
        if let Some(intent)=self.build_options.feature_profile_snapshot.as_ref().or(opts.feature_profile_snapshot.as_ref()){let e=intent.reject();self.console.error(e.clone());self.last_build=Some(Err(e));return;}
        if !self.allow_runtime_operation() { return; }
        if self.build_busy() || self.packages_busy() {
            self.console.warn("Wait for the active build or package operation to finish");
            return;
        }
        let Some(builder) = self.builder.clone() else {
            self.console.error("No build pipeline configured");
            return;
        };
        let snapshot = self.capture_build_snapshot();
        if opts.event_content.is_none()&&opts.shader_batches.is_none()&&opts.shader_artifacts.is_none()&&(opts.web_modules.is_none()||opts.native_event_production())&&let Err(e)=self.plugin_hooks.check_build(&snapshot.scene){self.console.error(e.clone());self.last_build=Some(Err(e));return;}
        match super::build::BuildJob::start_with_shader_receipt(builder, snapshot, opts, open_browser,receipt) {
            Ok(job) => {
                self.console.info(if job.preview { "Preview build started" } else { "Build started" });
                self.invalidate_layout_import_preview();
                self.build_job = Some(job);
            }
            Err(e) => { self.console.error(e.clone()); self.last_build = Some(Err(e)); }
        }
    }

    /// Capture the exact current authored graph for build or explicit preview.
    /// No file access or publication.
    pub fn capture_build_snapshot(&self) -> super::build::BuildSnapshot {
        let implementations = self.interface_implementations();
        let mut interfaces = self.script_interfaces.clone();
        interfaces.extend(implementations.keys().cloned());
        let (scene,url)=self.prefab_edit.as_ref().map(|s|(&s.scene,&s.scene_url)).unwrap_or((&self.scene,&self.scene_url));
        super::build::BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: self.profile.project.name.clone(), scene: scene.clone(),
            scene_url: url.clone(),
            design: (self.profile.project.design_width, self.profile.project.design_height),
            interfaces, implementations,
        }
    }

    /// Play Project resolves the explicit stable startup asset without opening
    /// or saving any document. Current unsaved changes are used only if the
    /// startup scene is the active document.
    pub(crate) fn game_snapshot(&self,project:bool)->Result<(super::build::BuildSnapshot,bool),String>{
        if self.prefab_edit_url().is_some(){return Err("Exit Prefab Stage before Game".into())}
        let mut snapshot=self.capture_build_snapshot();
        snapshot.runtime_systems=self.profile.project.runtime_systems.effective(&self.action_overrides)?;
        snapshot.audio_mixer=self.profile.project.audio_mixer.clone();snapshot.audio_mixer.validate()?;
        if !project{return Ok((snapshot,true))}
        let uuid=self.profile.project.game_start_scene.as_deref().ok_or("Choose a startup scene for Play Project (F5)")?;
        let entries=self.asset_repo.scan()?;let mut found=entries.iter().filter(|a|a.uuid==uuid);
        let a=found.next().ok_or("Startup scene missing")?;
        if found.next().is_some()||a.is_dir||a.editor_only||a.asset_type!="scene"||!a.url.ends_with(".scene"){return Err("Invalid startup scene identity".into())}
        if snapshot.scene_url.as_deref()==Some(a.url.as_str()){return Ok((snapshot,true))}
        snapshot.scene=self.scenes.load(&a.url)?;snapshot.scene_url=Some(a.url.clone());Ok((snapshot,false))
    }

    pub(crate) fn export_bundle_config(&self)->Result<super::asset_bundles::BundleConfig,String>{
        let root=self.asset_repo.absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
        Ok(crate::infrastructure::asset_bundles::BundleStore::new(root).load()?.config)
    }

    pub(crate) fn save_export_presets(&mut self,base:&super::export_presets::Catalog,next:super::export_presets::Catalog)->Result<(),String>{
        if self.asset_identity_busy(){return Err("Stop runtime/build work before changing presets".into())}
        if &self.profile.project.export_presets!=base{return Err("Export presets changed; reload draft".into())}
        next.validate()?;
        let entries=self.asset_repo.scan()?;let bundles=self.export_bundle_config()?;
        for preset in &next.presets{
            let matching:Vec<_>=entries.iter().filter(|a|a.uuid==preset.scene_uuid).collect();
            if matching.len()!=1||matching[0].is_dir||matching[0].editor_only||matching[0].asset_type!="scene"{return Err(format!("Missing or invalid saved scene for {}",preset.id))}
            if preset.bundles.iter().any(|id|id!="main"&&!bundles.bundles.iter().any(|b|&b.id==id)){return Err(format!("Unknown bundle in {}",preset.id))}
        }
        let store=self.settings.as_ref().ok_or("Settings store unavailable")?;
        let mut project=self.profile.project.clone();project.export_presets=next.clone();
        let mut raw=match store.load(SettingsScope::Project){
            Some(raw) if raw.is_object()=>raw,
            Some(_)=>return Err("Invalid project settings".into()),
            None=>{
                if std::path::Path::new(&store.location(SettingsScope::Project)).exists(){return Err("Unreadable project settings; preserve existing file".into())}
                serde_json::to_value(&self.profile.project).map_err(|e|e.to_string())?
            }
        };
        let saved:super::export_presets::Catalog=raw.get("export_presets").map(|v|serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();
        if &saved!=base{return Err("Export presets changed on disk; reload project settings".into())}
        raw["export_presets"]=serde_json::to_value(&next).map_err(|e|e.to_string())?;
        store.save(SettingsScope::Project,&raw)?;
        self.profile.project=project;Ok(())
    }
    pub(crate) fn queue_exports(&mut self,ids:&[String])->Result<(),String>{self.queue_exports_with_archive(ids,None)}
    /// AB8 normal Editor build action: explicit saved Addressables metadata
    /// selects packed output. Never silently fall back on an admission error.
    pub(crate) fn queue_default_exports(&mut self,ids:&[String])->Result<(),String>{
        use crate::infrastructure::{asset_bundles::BundleStore,fs_repos::{FsAssetRepository,ProjectPaths}};
        let root=self.asset_repo.absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
        let doc=BundleStore::new(root.clone()).load()?;
        if doc.addressables.is_none(){return self.queue_exports(ids)} // legacy/unmigrated project, labelled separately
        if ids.len()!=1{return Err("AB8 packed default: choose one saved export preset (FC6 loose diagnostic is separate)".into())}
        let id=&ids[0];let preset=self.profile.project.export_presets.presets.iter().find(|p|&p.id==id).ok_or("Saved export preset missing")?;
        if preset.size.full_baseline||preset.size.compare_to.is_some(){return Err("AB8 FC6 baseline/comparison requires explicit Loose Diagnostic Build".into())}
        if self.build_options.feature_profile_snapshot.is_none(){return Err("AB8 evaluate a clipped WebGL2 Feature Profile; no loose fallback".into())}
        let repo=FsAssetRepository{paths:ProjectPaths{root},types:self.asset_types.clone(),max_entries:20_000};
        let (revision,request)=crate::infrastructure::addressables::capture(&repo)?;
        let intent=super::addressable_build::Intent{action:super::addressable_build::Action::Player,saved_revision:revision.ok_or("AB8 saved metadata required")?,request,previous_pin:None};
        self.queue_addressable_export(id,intent)
    }
    pub(crate) fn has_saved_addressables(&self)->Result<bool,String>{
        let root=self.asset_repo.absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
        Ok(crate::infrastructure::asset_bundles::BundleStore::new(root).load()?.addressables.is_some())
    }

    pub(crate) fn queue_addressable_export(&mut self,id:&str,intent:super::addressable_build::Intent)->Result<(),String>{self.queue_exports_with_archive(&[id.to_owned()],Some(intent))}
    fn queue_exports_with_archive(&mut self,ids:&[String],archived:Option<super::addressable_build::Intent>)->Result<(),String>{
        let feature_profile=self.build_options.feature_profile_snapshot.clone();
        if let Some(intent)=&feature_profile{intent.validate()?;if ids.is_empty(){return Err(intent.reject())}}
        use super::export_presets::{JobRow,JobState,Request};
        if archived.is_some()&&(feature_profile.is_none()||ids.len()!=1){return Err("AB5 requires evaluated clipped WebGL2 feature profile and one saved preset".into())}
        if self.asset_identity_busy()||self.prefab_edit_url().is_some(){return Err("Exit runtime, Prefab Stage and other build work before exporting".into())}
        if self.builder.is_none(){return Err("No build pipeline configured".into())}
        self.profile.project.export_presets.validate()?;
        if ids.is_empty()||ids.len()>super::export_presets::MAX_PRESETS||ids.iter().collect::<std::collections::BTreeSet<_>>().len()!=ids.len(){return Err("Select distinct saved export presets".into())}
        let entries=self.asset_repo.scan()?;let bundles=self.export_bundle_config()?;
        let mut requests=Vec::new();
        for id in ids{
            let preset=self.profile.project.export_presets.presets.iter().find(|p|&p.id==id).ok_or("Saved export preset missing")?.clone();
            if (preset.size.full_baseline||preset.size.compare_to.is_some())&&feature_profile.is_none(){return Err("FC6 comparisons require an explicit saved clipped WebGL2 intent".into())}
            let matching:Vec<_>=entries.iter().filter(|a|a.uuid==preset.scene_uuid).collect();
            if matching.len()!=1||matching[0].is_dir||matching[0].editor_only||matching[0].asset_type!="scene"{return Err(format!("Missing saved scene for {id}"))}
            let url=matching[0].url.clone();
            let (scene,scene_revision)=self.scenes.load_versioned(&url)?;
            let mut snapshot=self.capture_build_snapshot();
            snapshot.scene=scene;snapshot.scene_url=Some(url);
            self.plugin_hooks.check_build(&snapshot.scene)?;
            // Project defaults, never machine-local input rebinds.
            snapshot.runtime_systems=self.profile.project.runtime_systems.clone();
            snapshot.runtime_systems.validate()?;
            snapshot.audio_mixer=self.profile.project.audio_mixer.clone();snapshot.audio_mixer.validate()?;
            if let Some(i)=&archived{i.validate(&preset)?;}
            requests.push(Request{archived:archived.clone(),feature_profile:feature_profile.clone(),preset,snapshot,scene_revision,asset_types:self.asset_types.clone(),bundle_config:bundles.clone()});
        }
        // Submission is all or nothing; no filesystem publication here.
        self.export_history.clear();
        for (i,request) in requests.into_iter().enumerate(){
            self.export_history.push(JobRow{archived:request.archived.is_some(),archive:None,preset:request.preset.clone(),state:JobState::Queued,message:"Saved scene snapshot queued".into(),output:None,receipt_sha256:None,size_report:None});
            self.export_pending.push_back((i,request));
        }
        self.start_next_export();
        Ok(())
    }
    fn start_next_export(&mut self){
        use super::export_presets::JobState;
        while let Some((index,request))=self.export_pending.pop_front(){
            let Some(builder)=self.builder.clone() else{return};
            match super::build::BuildJob::start_export(builder,request){
                Ok(job)=>{
                    self.export_active=Some(index);self.export_history[index].state=JobState::Running;
                    self.export_history[index].message="Building saved scene".into();
                    self.console.info(format!("Export {} started",self.export_history[index].preset.id));
                    self.invalidate_layout_import_preview();self.build_job=Some(job);return
                }
                Err(e)=>{self.export_history[index].state=JobState::Failed;self.export_history[index].message=e.clone();self.console.error(e);}
            }
        }
    }
    pub(crate) fn cancel_queued_export(&mut self,index:usize){
        if let Some(n)=self.export_pending.iter().position(|(i,_)|*i==index){
            self.export_pending.remove(n);
            self.export_history[index].state=super::export_presets::JobState::Cancelled;
            self.export_history[index].message="Cancelled before start".into();
        }
    }

    /// Called by the UI frame pump; browser launching and console writes stay on the UI thread.
    pub fn poll_build(&mut self) -> bool {
        let Some(job) = &self.build_job else { return false };
        let Some(result) = job.poll() else { return true };
        let (preview, open_browser) = (job.preview, job.open_browser);
        let cancelled=job.control.is_cancelled();
        self.build_job = None;
        if let Some(index)=self.export_active.take(){
            use super::export_presets::JobState;
            let row=&mut self.export_history[index];
            match &result{
                Ok(report) if report.export.is_some()=>{
                    let export=report.export.as_ref().unwrap();
                    row.state=JobState::Complete;row.archive=export.archive.clone();row.output=Some(report.out_dir.clone());row.receipt_sha256=Some(export.receipt_sha256.clone());row.size_report=export.size_report.clone();
                    row.message=if let Some(a)=&export.archive{format!("AB5 {} · {} .data bytes · {} aliases · {} · {} ms",a.report["kind"],export.resource_bytes,export.resource_count,a.report_sha256,report.millis)}else{format!("{} runtime bytes + {} resource bytes · {} aliases · {} · {} ms",export.runtime_bytes,export.resource_bytes,export.resource_count,export.receipt_sha256,report.millis)};
                    for warning in &report.warnings{row.message.push_str(" · ");row.message.push_str(warning);}
                }
                Ok(_)=>{row.state=JobState::Failed;row.message="Missing export report".into();}
                Err(e)=>{row.state=if cancelled&&e=="Build cancelled"{JobState::Cancelled}else{JobState::Failed};row.message=e.clone();}
            }
            self.finish_build(result,false);
            self.start_next_export();
            return self.build_job.is_some()
        }
        if let Some(report) = self.finish_build(result, preview) {
            if open_browser {
                if let Some(entry) = report.entry { self.open_preview_page(&entry); }
            }
        }
        false
    }

    /// Preview in the browser: start a job, then open its page only on success.
    pub fn preview_in_browser(&mut self) {
        let mut opts = self.build_options.clone();
        opts.preview = true;
        self.start_build(opts, true);
    }

    fn open_preview_page(&mut self, entry: &std::path::Path) {
        let Some(l) = &self.launcher else { return };
        let p = &self.profile.programs;
        match l.open_in_browser(entry, &p.browser, &p.browser_args) {
            Ok(what) => self.console.log(format!("Preview opened in {what}")),
            Err(e) => self.console.error(format!(
                "Can't open the browser: {e} (Preferences > Programs > Browser)"
            )),
        }
    }

    // ---- code editor & engine ------------------------------------------------------------------

    pub fn set_package_manager(&mut self, manager: Box<dyn super::packages::PackageManager>) {
        self.package_manager=Some(manager);
        self.refresh_packages();
    }
    pub fn refresh_packages(&mut self) {
        self.package_status=self.package_manager.as_ref().map(|m|m.status());
    }
    pub fn packages_busy(&self)->bool { self.package_job.is_some() }
    pub fn start_package_action(&mut self, action:super::packages::PackageAction){
        if !self.allow_runtime_operation() { return; }
        if self.packages_busy() || self.build_busy(){return;}
        let Some(manager)=&self.package_manager else {return};
        match manager.start(action){
            Ok(rx)=>{self.invalidate_layout_import_preview();self.package_job=Some(rx); self.console.info("Project package operation started (lifecycle scripts disabled)");}
            Err(e)=>self.console.error(e),
        }
    }
    pub fn poll_packages(&mut self)->bool{
        let Some(rx)=&self.package_job else {return false};
        let result=match rx.try_recv(){
            Ok(result)=>result,
            Err(std::sync::mpsc::TryRecvError::Empty)=>return true,
            Err(std::sync::mpsc::TryRecvError::Disconnected)=>Err("Package worker disconnected".into()),
        };
        self.package_job=None;
        self.refresh_packages();
        match result{Ok(())=>self.console.info("Project package operation complete"),Err(e)=>self.console.error(e)}
        false
    }

    pub fn set_engine_tools(&mut self, t: Box<dyn super::engine::EngineTools>) {
        self.engine_tools = Some(t);
        self.refresh_engine();
    }

    /// Put the engine features into a custom engine (and its 'cc' exports) when they're missing
    /// or older than the editor's.
    pub fn sync_engine_features(&mut self) {
        if !self.allow_runtime_operation() { return; }
        let (super::engine::EngineKind::Custom, Some(p)) =
            (self.engine_info.kind, self.engine_info.path.clone())
        else {
            return;
        };
        let Some(t) = &self.engine_tools else { return };
        match t.sync_features(&p) {
            Ok(changed) if !changed.is_empty() => {
                self.console.info(format!(
                    "Engine features updated in {}: {}. Build Engine to compile them into 'cc'.",
                    p.display(),
                    changed.join(", ")
                ));
                if p.join("editor-bridge").is_dir() {
                    self.console.log("The old editor-bridge/ folder in the engine is no longer used (now engine-features/); you can delete it.");
                }
                self.refresh_engine();
            }
            Ok(_) => {}
            Err(e) => self
                .console
                .warn(format!("Can't update the engine features: {e}")),
        }
    }

    pub fn refresh_engine(&mut self) {
        if let Some(t) = &self.engine_tools {
            self.engine_info = t.locate(
                &self.profile.project.engine_path,
                &self.profile.programs.cocos_creator_path,
            );
        }
    }

    pub fn engine_job(&self) -> Option<EngineJob> {
        self.engine_job.as_ref().map(|(j, _)| *j)
    }

    /// Open the project in the code editor (VS Code / WebStorm / custom), optionally at a file.
    /// The IDE files are written first so the editor suggests the engine API.
    pub fn open_in_ide(&mut self, file_url: Option<&str>) -> bool {
        let root = self
            .assets_repo()
            .absolute_path("db://assets")
            .and_then(|a| a.parent().map(|p| p.to_path_buf()));
        let Some(root) = root else { return false };
        // Always refresh: the engine may have been compiled or changed since.
        self.refresh_engine();
        self.update_ide_api();
        let file = file_url.and_then(|u| self.assets_repo().absolute_path(u));
        let Some(l) = &self.launcher else { return false };
        let p = &self.profile.programs;
        match l.open_in_ide(
            &root,
            file.as_deref(),
            &p.script_editor,
            &p.script_editor_path,
            &p.script_editor_args,
        ) {
            Ok(what) => {self.console.log(format!("Opened the project in {what}"));true},
            Err(e) => {self.console.error(e);false},
        }
    }

    /// Rewrite tsconfig + engine declarations so the IDE suggests the current engine API.
    pub fn update_ide_api(&mut self) {
        let Some(t) = &self.engine_tools else { return };
        let kind = match self.engine_info.kind {
            super::engine::EngineKind::Custom => "custom",
            super::engine::EngineKind::Builtin => "built-in",
            super::engine::EngineKind::Missing => "(missing)",
        };
        let note = if self.engine_info.api_from_builtin {
            " — the custom engine isn't compiled yet, so the API comes from Cocos Creator's built-in engine"
        } else {
            ""
        };
        match t.update_ide_api(&self.engine_info, &self.profile.ide) {
            Ok(u) => {
                if !u.written.is_empty() {
                    self.console.info(format!(
                        "IDE API updated from the {kind} engine ({} declaration file(s)); {} file(s) written{note}",
                        self.engine_info.declarations.len(),
                        u.written.len()
                    ));
                }
                for d in &u.jetbrains_limit_raised {
                    self.console.info(format!(
                        "Raised the code-insight file size limit in {} so the engine API is indexed (auto-import, full completions). Restart WebStorm.",
                        d.display()
                    ));
                }
            }
            Err(e) => self.console.error(format!("Can't update the IDE API: {e}")),
        }
        if self.engine_info.declarations.is_empty() {
            self.console.warn("No engine API found for the IDE ('cc' won't resolve): set Preferences > Programs > Cocos Creator folder, or compile the custom engine");
        }
    }

    /// Developer > Compile Engine.
    pub fn compile_engine(&mut self) {
        if !self.allow_runtime_operation() { return; }
        if self.engine_job.is_some() {
            self.console.warn("An engine job is already running");
            return;
        }
        self.refresh_engine();
        let info = self.engine_info.clone();
        match (info.kind, &info.path, &self.engine_tools) {
            (super::engine::EngineKind::Custom, Some(p), Some(t)) => match t.sync_features(p).and_then(|_| t.start_compile(p)) {
                Ok(rx) => {
                    self.console.info(format!("Compiling engine {} ...", p.display()));
                    self.engine_job = Some((EngineJob::Compile, rx));
                }
                Err(e) => self.console.error(e),
            },
            (super::engine::EngineKind::Builtin, _, _) => {
                self.console.info("Using Cocos Creator's built-in engine (already compiled). Set up a custom engine to change it.");
                self.update_ide_api();
            }
            _ => self.console.warn("No engine found: Developer > Set Up Custom Engine..., or set Preferences > Programs > Cocos Creator"),
        }
    }

    /// Developer > Set Up Custom Engine: copy the engine into its own folder beside the editor.
    pub fn setup_custom_engine(&mut self) {
        if !self.allow_runtime_operation() { return; }
        if self.engine_job.is_some() {
            return;
        }
        let Some(t) = &self.engine_tools else { return };
        let target = match self.profile.project.engine_path.trim() {
            "" => t.default_custom_location(),
            p => std::path::PathBuf::from(p),
        };
        let source = match self.engine_info.kind {
            super::engine::EngineKind::Builtin => self.engine_info.path.clone(),
            _ => None,
        };
        match t.start_setup(source.as_deref(), &target) {
            Ok(rx) => {
                self.console.info(format!(
                    "Setting up the custom engine in {} ...",
                    target.display()
                ));
                self.profile.project.engine_path = target.to_string_lossy().to_string();
                self.engine_job = Some((EngineJob::Setup, rx));
            }
            Err(e) => self.console.error(e),
        }
    }

    /// Call every frame: forwards job output to the console and finishes jobs.
    /// Returns true while a job runs.
    pub fn poll_engine_job(&mut self) -> bool {
        let Some((job, rx)) = &self.engine_job else {
            return false;
        };
        let job = *job;
        let mut done = None;
        let mut lines = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            match ev {
                super::engine::EngineEvent::Line(l) => lines.push(l),
                super::engine::EngineEvent::Done(r) => {
                    done = Some(r);
                    break;
                }
            }
            if lines.len() > 500 {
                break;
            }
        }
        for l in lines {
            self.console
                .push(super::console::LogLevel::Log, "engine", l);
        }
        let Some(result) = done else { return true };
        self.engine_job = None;
        match (job, result) {
            (EngineJob::Compile, Ok(())) => {
                self.refresh_engine();
                if let Some(t) = &self.engine_tools
                    && let Err(e) = t.mark_compiled(&self.engine_info)
                {
                    self.console.warn(e);
                }
                self.refresh_engine();
                self.console.info("Engine compiled");
                self.update_ide_api();
            }
            (EngineJob::Setup, Ok(())) => {
                self.save_settings(SettingsScope::Project);
                self.refresh_engine();
                self.sync_engine_features();
                self.console
                    .info("Custom engine ready; compile it with Developer > Compile Engine");
                self.update_ide_api();
            }
            (EngineJob::Compile, Err(e)) => {
                self.console.error(format!("Engine compile failed: {e}"))
            }
            (EngineJob::Setup, Err(e)) => {
                self.profile.project.engine_path = String::new();
                self.console.error(format!("Engine set-up failed: {e}"));
            }
        }
        false
    }

    pub fn open_path(&mut self, p: &std::path::Path) {
        if let Some(l) = &self.launcher
            && let Err(e) = l.open(p)
        {
            self.console.error(e);
        }
    }

    // ---- settings ---------------------------------------------------------------------------

    pub fn camera_bookmarks(&self) -> &[CameraBookmark] {
        &self.profile.project.camera_bookmarks
    }

    /// Persist before publishing the new profile; not an undoable scene change.
    pub fn edit_camera_bookmark(&mut self, edit: BookmarkEdit) -> Result<(), String> {
        let mut project = self.profile.project.clone();
        edit.apply(&mut project.camera_bookmarks)?;
        let value = serde_json::to_value(&project).map_err(|e| e.to_string())?;
        let store = self.settings.as_ref().ok_or("No project settings store")?;
        store.save(SettingsScope::Project, &value)?;
        self.profile.project = project;
        Ok(())
    }

    /// Labels are project metadata. Persist before publishing, and never
    /// change the collision matrix, scene history, or runtime category IDs.
    pub fn edit_physics_group_name(&mut self, bit: usize, name: Option<&str>) -> Result<(), String> {
        if self.runtime_reserved() || self.build_busy() || self.packages_busy() || self.playing {
            return Err("Stop play mode and wait for active build/package operations".into());
        }
        let mut project = self.profile.project.clone();
        project.physics_group_names.rename(bit, name)?;
        if project.physics_group_names == self.profile.project.physics_group_names { return Ok(()); }
        let value = serde_json::to_value(&project).map_err(|e| e.to_string())?;
        self.settings.as_ref().ok_or("No project settings store")?.save(SettingsScope::Project, &value)?;
        self.profile.project = project;
        Ok(())
    }

    /// Save only the portable shader input selection, not the active game
    /// build flags or machine-local toolchain. Persist before changing state.
    pub fn save_shader_build_profile(&mut self) -> Result<(), String> {
        if self.build_busy() || self.packages_busy() {
            return Err("Wait for the active build or package operation".into());
        }
        let config = self.build_options.shader_artifacts.clone().ok_or("Select the shader artifact profile first")?;
        config.validate()?;
        let mut project = self.profile.project.clone();
        project.shader_build = Some(config);
        let value = serde_json::to_value(&project).map_err(|e| e.to_string())?;
        self.settings.as_ref().ok_or("No project settings store")?.save(SettingsScope::Project, &value)?;
        self.profile.project = project;
        Ok(())
    }

    /// Restore explicit inputs on demand. Do not start a build or discard
    /// existing game flags; normal BuildOptions validation handles conflicts.
    pub fn load_shader_build_profile(&mut self) -> Result<(), String> {
        if self.build_busy() || self.packages_busy() {
            return Err("Wait for the active build or package operation".into());
        }
        let config = self.profile.project.shader_build.clone().ok_or("No saved shader build profile")?;
        config.validate()?;
        self.build_options.platform = "linux-vulkan".into();
        self.build_options.shader_artifacts = Some(config);
        self.build_options.shader_batches = None;
        Ok(())
    }

    pub fn load_shader_recipe(&self)->Result<super::shader_recipe_edit::ShaderRecipeDocument,String>{
        if self.build_busy()||self.packages_busy(){return Err("Wait for the active build or package operation".into());}
        let config=self.build_options.shader_batches.as_ref().ok_or("Select shader batch build first")?;
        self.builder.as_ref().and_then(|b|b.shader_recipe_store()).ok_or("Shader recipe store unavailable")?.load(config)
    }
    pub fn save_shader_recipe(&mut self,document:&super::shader_recipe_edit::ShaderRecipeDocument)
        ->Result<super::shader_recipe_edit::ShaderRecipeDocument,String>{
        if self.build_busy()||self.packages_busy(){return Err("Wait for the active build or package operation".into());}
        if self.build_options.shader_batches.as_ref().is_none_or(|c|c.recipe!=document.config.recipe){
            return Err("Active shader recipe changed; select the draft's recipe before saving".into());
        }
        let saved=self.builder.as_ref().and_then(|b|b.shader_recipe_store()).ok_or("Shader recipe store unavailable")?.save(document)?;
        if self.last_build.as_ref().and_then(|r|r.as_ref().ok()).is_some_and(|r|r.shader_inspection.is_some()){
            self.last_build=None;
        }
        Ok(saved)
    }
    pub fn save_shader_batch_build_profile(&mut self)->Result<(),String>{
        if self.build_busy()||self.packages_busy(){return Err("Wait for the active build or package operation".into());}
        let config=self.build_options.shader_batches.clone().ok_or("Select shader batch build first")?;
        config.validate()?;
        let mut project=self.profile.project.clone();
        project.shader_batch_build=Some(config);
        let value=serde_json::to_value(&project).map_err(|e|e.to_string())?;
        self.settings.as_ref().ok_or("No project settings store")?.save(SettingsScope::Project,&value)?;
        self.profile.project=project;
        Ok(())
    }
    pub fn load_shader_batch_build_profile(&mut self)->Result<(),String>{
        if self.build_busy()||self.packages_busy(){return Err("Wait for the active build or package operation".into());}
        let config=self.profile.project.shader_batch_build.clone().ok_or("No saved shader batch profile")?;
        config.validate()?;
        self.build_options.platform="linux-vulkan".into();
        self.build_options.shader_artifacts=None;
        self.build_options.shader_batches=Some(config);
        Ok(())
    }

    pub fn set_collision_matrix_store(&mut self, store: Box<dyn super::ports::CollisionMatrixStore>) {
        self.collision_matrix_store = Some(store);
    }

    pub fn load_collision_matrix(&self) -> Result<super::ports::CollisionMatrixDocument, String> {
        if self.build_busy() || self.packages_busy() || self.playing {
            return Err("Stop play mode and wait for active build/package operations".into());
        }
        self.collision_matrix_store.as_ref().ok_or("Collision matrix store unavailable")?.load()
    }

    /// Persist before changing cached authoring diagnostics. This is a
    /// project setting, not an undoable scene property.
    pub fn save_collision_matrix(&mut self, document: &super::ports::CollisionMatrixDocument)
        -> Result<super::ports::CollisionMatrixDocument, String> {
        if self.build_busy() || self.packages_busy() || self.playing {
            return Err("Stop play mode and wait for active build/package operations".into());
        }
        let saved = self.collision_matrix_store.as_ref().ok_or("Collision matrix store unavailable")?.save(document)?;
        self.physics_backend = Ok(Some(crate::domain::physics::ConfiguredPhysicsBackend::box2d_web(saved.matrix.clone())));
        Ok(saved)
    }

    pub(crate) fn save_audio_mixer(&mut self,base:&crate::domain::audio_mixer::Mixer,next:crate::domain::audio_mixer::Mixer)->Result<(),String>{
        if self.runtime_reserved()||self.playing||self.build_busy()||self.packages_busy(){return Err("Stop runtime and build work before changing audio mixer".into())}
        if &self.profile.project.audio_mixer!=base{return Err("Mixer settings changed; reload draft".into())}
        next.validate()?;
        let entries=self.asset_repo.scan()?;
        let mut total=0usize;
        for uuid in next.routes.keys(){
            let mut matches=entries.iter().filter(|a|&a.uuid==uuid);
            let a=matches.next().ok_or("Clip route has no asset")?;
            if matches.next().is_some()||a.asset_type!="audio"||a.is_dir||a.editor_only||!a.url.to_ascii_lowercase().ends_with(".wav")||a.size>crate::domain::audio_mixer::MAX_WAV{return Err("Clip routes require an unambiguous runtime PCM WAV".into())}
            if self.asset_repo.identity_for_url(&a.url)?!=*uuid{return Err("Audio asset identity changed".into())}
            let b=self.asset_repo.read_resource_bytes(&a.url,crate::domain::audio_mixer::MAX_WAV)?;
            total=total.saturating_add(b.len()+40);if total>crate::domain::audio_mixer::MAX_PACKET-6{return Err("Audio routes exceed 16 MiB managed packet".into())}
            crate::domain::audio_mixer::Wav::parse(&b)?.managed()?;
        }
        let mut project=self.profile.project.clone();project.audio_mixer=next;
        self.settings.as_ref().ok_or("Settings store unavailable")?.save(SettingsScope::Project,&serde_json::to_value(&project).map_err(|e|e.to_string())?)?;
        self.profile.project=project;Ok(())
    }
    pub(crate) fn save_runtime_systems(&mut self, base:&crate::domain::runtime_systems::Config, next:crate::domain::runtime_systems::Config)->Result<(),String>{
        if self.runtime_reserved()||self.playing||self.build_busy()||self.packages_busy(){return Err("Stop runtime and build work before changing project settings".into())}
        if &self.profile.project.runtime_systems!=base{return Err("Project settings changed; reload draft".into())}
        next.effective(&self.action_overrides)?;
        let mut project=self.profile.project.clone();project.runtime_systems=next;
        let store=self.settings.as_ref().ok_or("Settings store unavailable")?;
        store.save(SettingsScope::Project,&serde_json::to_value(&project).map_err(|e|e.to_string())?)?;
        self.profile.project=project;Ok(())
    }
    pub(crate) fn save_action_overrides(&mut self,base:&crate::domain::runtime_systems::Overrides,next:crate::domain::runtime_systems::Overrides)->Result<(),String>{
        if self.runtime_reserved()||self.playing||self.build_busy()||self.packages_busy(){return Err("Stop runtime and build work before rebinding".into())}
        if &self.action_overrides!=base{return Err("User bindings changed; reload draft".into())}
        self.profile.project.runtime_systems.effective(&next)?;
        self.settings.as_ref().ok_or("Settings store unavailable")?.save(SettingsScope::ActionOverrides,&serde_json::to_value(&next).map_err(|e|e.to_string())?)?;
        self.action_overrides=next;Ok(())
    }

    pub fn set_settings_store(&mut self, s: Box<dyn SettingsStore>) {
        self.settings = Some(s);
    }

    /// Apply saved preferences, project settings and shortcut overrides over the defaults.
    pub fn load_settings(&mut self) {
        let Some(store) = &self.settings else { return };
        let mut profile = serde_json::to_value(&self.profile).unwrap_or_default();
        if let Some(Json::Object(p)) = store.load(SettingsScope::Preferences) {
            for (k, v) in p {
                if k == "store" {
                    if let Json::Object(s) = v {
                        self.store.extend(s);
                    }
                } else if k != "project" {
                    merge_json(profile.get_mut(&k).unwrap_or(&mut Json::Null), v.clone());
                    if profile.get(&k).is_none() {
                        set_path(&mut profile, &k, v);
                    }
                }
            }
        }
        if let Some(p) = store.load(SettingsScope::Project) {
            merge_json(profile.get_mut("project").unwrap_or(&mut Json::Null), p);
        }
        // A damaged display-scale key must not discard unrelated preferences.
        if profile.get("ui_scale").and_then(Json::as_str).and_then(super::profile::ui_scale_factor).is_none() {
            profile["ui_scale"] = Json::from("100%");
        }
        match serde_json::from_value(profile) {
            Ok(p) => self.profile = p,
            Err(e) => self.console.warn(format!("Saved settings ignored: {e}")),
        }
        if let Some(recent)=store.load(SettingsScope::RecentAssets) {
            self.recent_assets=super::recent_assets::RecentAssets::from_json(&recent);
        }
        if let Some(favorites)=store.load(SettingsScope::FavoriteAssets){self.favorite_assets=super::filesystem::FavoriteAssets::from_json(&favorites);}
        self.action_overrides.clear();
        if let Some(value)=store.load(SettingsScope::ActionOverrides){
            match serde_json::from_value::<crate::domain::runtime_systems::Overrides>(value){
                Ok(o) if self.profile.project.runtime_systems.effective(&o).is_ok()=>self.action_overrides=o,
                _=>self.console.warn("Invalid saved input overrides; using project defaults"),
            }
        }
        if let Some(k) = store.load(SettingsScope::Shortcuts) {
            self.keymap.load_overrides(&k);
        }
    }

    pub fn load_layout_setting(&self) -> Option<Json> {
        self.settings.as_ref()?.load(SettingsScope::Layout)
    }

    pub fn settings_location(&self, scope: SettingsScope) -> String {
        self.settings
            .as_ref()
            .map(|s| s.location(scope))
            .unwrap_or_else(|| "(not saved)".into())
    }

    /// A setting value by dotted key (`scene.grid_step`, `project.name`, `store.<key>`).
    pub fn setting(&self, key: &str) -> Json {
        if let Some(k) = key.strip_prefix("store.") {
            return self.store_get(k);
        }
        let p = serde_json::to_value(&self.profile).unwrap_or_default();
        get_path(&p, key).cloned().unwrap_or(Json::Null)
    }

    /// Change one setting live. Returns false when the value doesn't fit the setting.
    pub fn set_setting(&mut self, key: &str, v: Json) -> bool {
        if key == "ui_scale" && v.as_str().and_then(super::profile::ui_scale_factor).is_none() {
            self.console.warn("Unsupported editor UI scale");
            return false;
        }
        if let Some(k) = key.strip_prefix("store.") {
            self.store_set(k, v);
            return true;
        }
        let mut p = serde_json::to_value(&self.profile).unwrap_or_default();
        set_path(&mut p, key, v);
        match serde_json::from_value(p) {
            Ok(np) => {
                self.profile = np;
                true
            }
            Err(e) => {
                self.console.warn(format!("{key}: {e}"));
                false
            }
        }
    }

    /// Reset every setting of a scope to the built-in defaults.
    pub fn reset_settings(
        &mut self,
        scope: SettingsScope,
        defaults: &super::profile::EditorProfile,
    ) {
        match scope {
            SettingsScope::Project => self.profile.project = defaults.project.clone(),
            SettingsScope::Preferences => {
                let project = self.profile.project.clone();
                self.profile = defaults.clone();
                self.profile.project = project;
            }
            SettingsScope::Shortcuts => self.keymap.reset_all(),
            SettingsScope::Layout => {}
            SettingsScope::RecentAssets => self.recent_assets.clear(),
            SettingsScope::FavoriteAssets => self.favorite_assets.clear(),
            SettingsScope::ActionOverrides=>self.action_overrides.clear(),
        }
        self.save_settings(scope);
    }

    pub fn save_settings(&mut self, scope: SettingsScope) {
        let value = match scope {
            SettingsScope::Preferences => {
                let mut p = serde_json::to_value(&self.profile).unwrap_or_default();
                if let Some(o) = p.as_object_mut() {
                    o.remove("project");
                    let store: serde_json::Map<String, Json> = self
                        .store
                        .iter()
                        .filter(|(k, _)| !k.starts_with("__"))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    o.insert("store".into(), Json::Object(store));
                }
                p
            }
            SettingsScope::Project => {
                serde_json::to_value(&self.profile.project).unwrap_or_default()
            }
            SettingsScope::Shortcuts => self.keymap.overrides_json(),
            SettingsScope::Layout => return,
            SettingsScope::RecentAssets => self.recent_assets.json(),
            SettingsScope::FavoriteAssets => self.favorite_assets.json(),
            SettingsScope::ActionOverrides=>serde_json::to_value(&self.action_overrides).unwrap_or_default(),
        };
        self.save_setting_value(scope, &value);
    }

    pub fn save_setting_value(&mut self, scope: SettingsScope, value: &Json) {
        if let Some(store) = &self.settings
            && let Err(e) = store.save(scope, value)
        {
            self.console.error(format!("Can't save settings: {e}"));
        }
    }

    pub fn favorite_assets(&self)->&[super::recent_assets::RecentAsset]{self.favorite_assets.entries()}
    pub fn toggle_favorite_asset(&mut self,a:&AssetInfo)->Result<bool,String>{
        let current=self.assets_repo().scan()?;
        if !current.iter().any(|v|v.url==a.url&&v.uuid==a.uuid){return Err("Asset moved or no longer exists".into())}
        let added=self.favorite_assets.toggle(super::recent_assets::RecentAsset{uuid:a.uuid.clone(),url:a.url.clone()})?;
        self.save_settings(SettingsScope::FavoriteAssets);Ok(added)
    }
    pub fn remove_favorite_asset(&mut self,uuid:&str){
        if self.favorite_assets.remove(uuid){self.save_settings(SettingsScope::FavoriteAssets);}
    }
    pub fn recent_assets(&self)->&[super::recent_assets::RecentAsset] {self.recent_assets.entries()}
    pub fn remember_asset(&mut self,a:&AssetInfo) {
        if !a.is_dir && self.recent_assets.remember(super::recent_assets::RecentAsset {uuid:a.uuid.clone(),url:a.url.clone()}) {
            self.save_settings(SettingsScope::RecentAssets);
        }
    }
    pub fn remember_asset_url(&mut self,url:&str) {
        if let Some(a)=self.assets.iter().find(|a|a.url==url).cloned(){self.remember_asset(&a);}
    }
    pub fn clear_recent_assets(&mut self) {
        self.recent_assets.clear();
        self.save_settings(SettingsScope::RecentAssets);
    }

    // ---- store ----------------------------------------------------------------------------

    pub fn store_get(&self, key: &str) -> Json {
        self.store.get(key).cloned().unwrap_or(Json::Null)
    }

    pub fn store_set(&mut self, key: &str, v: Json) {
        self.store.insert(key.to_owned(), v);
    }

    /// Replace `{store.key}`, `{scene.name}`, `{scene.nodes}`, `{selection.name}`, `{selection.count}`.
    pub fn interpolate(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            let Some(end) = rest[start..].find('}') else {
                out.push_str(&rest[start..]);
                return out;
            };
            let key = &rest[start + 1..start + end];
            out.push_str(&self.lookup(key).unwrap_or_else(|| format!("{{{key}}}")));
            rest = &rest[start + end + 1..];
        }
        out.push_str(rest);
        out
    }

    fn lookup(&self, key: &str) -> Option<String> {
        let first = self
            .selection
            .nodes()
            .first()
            .and_then(|n| self.scene.node(*n));
        Some(match key {
            "scene.name" => self.scene.name.clone(),
            "scene.nodes" => (self.scene.len() - 1).to_string(),
            "selection.name" => first.map(|n| n.name.clone()).unwrap_or_else(|| "-".into()),
            "selection.count" => self.selection.nodes().len().to_string(),
            "history.steps" => self.history.len().to_string(),
            k if k.starts_with("store.") => match self.store.get(&k[6..])? {
                Json::String(s) => s.clone(),
                v => v.to_string(),
            },
            _ => return None,
        })
    }
}

fn merge_json(a: &mut Json, b: Json) {
    match (a, b) {
        (Json::Object(a), Json::Object(b)) => {
            for (k, v) in b {
                merge_json(a.entry(k).or_insert(Json::Null), v);
            }
        }
        (a, b) => *a = b,
    }
}

impl EditorContext {
    pub fn inspect_material(&self, text: &str) -> Result<crate::domain::material::Material, String> {
        let doc = crate::domain::material::Material::parse(text)?;
        if !doc.needs_uniforms() { return Ok(doc); }
        let mut found = None;
        for (i, asset) in self.assets.iter().filter(|a| a.asset_type == "effect" && !a.editor_only && !a.is_dir).enumerate() {
            if i >= 256 { return Err("Too many indexed Effects".into()); }
            let Ok(meta) = self.asset_repo.read_text(&format!("{}.meta", asset.url)) else { continue };
            let Ok(meta) = serde_json::from_str::<Json>(&meta) else { continue };
            if meta["importer"] == "effect" && meta["uuid"].as_str() == Some(doc.effect.as_str())
                && found.replace(&asset.url).is_some() {
                return Err("Duplicate Effect UUID".into());
            }
        }
        let url = found.ok_or("Missing Material Effect. Check .effect.meta and reload.")?;
        doc.with_effect(&self.asset_repo.read_text(url)?)
    }

    pub fn edit_material(&mut self, url: &str, before: &str, pass: usize, key: &str,
        value: &crate::domain::Value, gesture: Option<u64>) -> Result<String, String> {
        use crate::domain::Value;
        if !self.asset(url).is_some_and(|a| a.url == url && a.asset_type == "material" && !a.is_dir) {
            return Err("Select a project Material".into());
        }
        if let Value::Asset(id) = value {
            let id = id.as_deref().ok_or("A Material texture is required")?;
            let mut matches = self.assets.iter().filter(|a| a.uuid == id);
            if !matches.next().is_some_and(|a| a.asset_type == "texture" && !a.editor_only
                && !a.is_dir && a.url.to_ascii_lowercase().ends_with(".png") && a.size <= 4 * 1024 * 1024)
                || matches.next().is_some() {
                return Err("Choose one runtime PNG up to 4 MiB".into());
            }
        }
        let after = self.inspect_material(before)?.edited(pass, key, value)?;
        let cmd = super::commands::EditAssetText {
            repo: self.asset_repo.clone(), url: url.into(), before: before.into(), after: after.clone(),
        };
        if !self.execute_gesture(Box::new(cmd), gesture) {
            return Err("Could not save Material. Check Console and reload.".into());
        }
        Ok(after)
    }
}

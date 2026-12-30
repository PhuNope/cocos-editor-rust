//! Session-local scene workspace. The active graph stays in EditorContext so
//! existing commands keep their single-authority API; inactive documents own
//! the detached graph, history, selection and view as one move-only value.
use super::{EditorContext, History, Scene, SelectionService, UiRequest};
use crate::application::camera_bookmarks::CameraView;
use crate::application::ports::SceneRevision;
mod disk;
mod recovery;
pub use disk::{SceneComparison, SceneDiskState, SceneReloadReview};
use std::collections::{BTreeMap,BTreeSet};

const MAX_DOCUMENTS: usize = 16;
const MAX_REFERENCES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SceneDocumentId(pub u64);

#[derive(Clone, Debug)]
pub struct SceneDocumentInfo {
    pub id: SceneDocumentId,
    pub url: Option<String>,
    pub name: String,
    pub dirty: bool,
    pub active: bool,
    pub version: u64,
    pub disk_state: SceneDiskState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneCloseDecision { Save, Discard, Cancel }

#[derive(Clone, Debug, PartialEq, Eq)]
struct CloseStamp { id: SceneDocumentId, url: Option<String>, version: u64, dirty: bool }

struct PendingClose { token: u64, targets: Vec<CloseStamp>, quitting: bool, error: Option<String> }

#[derive(Clone, Debug)]
pub struct SceneClosePrompt {
    pub token: u64,
    pub documents: Vec<SceneDocumentInfo>,
    pub quitting: bool,
    pub error: Option<String>,
}

struct ParkedScene {
    editor_nodes:super::editor_node_state::EditorNodeState,
    scene: Scene,
    url: Option<String>,
    history: History,
    selection: SelectionService,
    view: Option<CameraView>,
    file: disk::TrackedSceneFile,
}

pub(super) struct SceneDocuments {
    active: SceneDocumentId,
    next: u64,
    epoch: u64,
    engaged: bool,
    parked: BTreeMap<SceneDocumentId, ParkedScene>,
    references: BTreeSet<SceneDocumentId>,
    view: Option<CameraView>,
    file: disk::TrackedSceneFile,
    disk_cursor: usize,
    recovery: recovery::RecoverySession,
    recently_closed: Vec<String>,
    pending: Option<PendingClose>,
    next_close_token: u64,
    quit_approved: bool,
}

impl Default for SceneDocuments {
    fn default() -> Self {
        Self { active: SceneDocumentId(1), next: 2, epoch: 1, engaged: false, parked: BTreeMap::new(), references:BTreeSet::new(), view: None, file: Default::default(), disk_cursor:0,
            recovery: Default::default(), recently_closed: Vec::new(),
            pending: None, next_close_token: 1, quit_approved: false }
    }
}

impl SceneDocuments {
    fn allocate(&mut self) -> SceneDocumentId {
        let id = SceneDocumentId(self.next);
        self.next = self.next.checked_add(1).expect("scene document id exhaustion");
        id
    }
    fn bump(&mut self) { self.epoch = self.epoch.checked_add(1).expect("scene activation exhaustion"); }
}

fn path_key(url: &str) -> String {
    // Windows lookup is case-insensitive and treats redundant separators and
    // trailing dots/spaces as aliases. Never bypass the open-file guard.
    url.split('/').filter(|seg| !seg.is_empty() && *seg != ".")
        .map(|seg|seg.trim_end_matches([' ', '.']).to_lowercase()).collect::<Vec<_>>().join("/")
}
fn same_url(a: &str, b: &str) -> bool { path_key(a) == path_key(b) }

impl EditorContext {
    pub fn active_scene_document_id(&self) -> SceneDocumentId { self.documents.active }
    /// Changes on every scene/prefab activation, even if a URL or history version repeats.
    pub fn scene_document_epoch(&self) -> u64 { self.documents.epoch }
    pub fn scene_document_view(&self) -> Option<CameraView> { self.documents.view }
    pub fn set_scene_document_view(&mut self, view: CameraView) {
        if let Ok(view) = view.validate() { self.documents.view = Some(view); }
    }
    pub fn scene_workspace_active(&self) -> bool { !self.documents.parked.is_empty() }
    pub fn scene_documents_engaged(&self) -> bool { self.documents.engaged }
    pub fn has_recently_closed_scene(&self) -> bool { !self.documents.recently_closed.is_empty() }
    pub fn take_scene_quit_approval(&mut self) -> bool { std::mem::take(&mut self.documents.quit_approved) }
    pub(super) fn engaged_workspace_dirty(&self) -> bool {
        self.documents.engaged && (self.scene_url.is_none() || self.history.is_dirty())
    }

    /// Optional additive editor-only composition. A pinned document is
    /// borrowed read-only; activation makes it the sole mutable graph.
    pub fn scene_reference_enabled(&self,id:SceneDocumentId)->bool{
        self.documents.references.contains(&id)
    }

    pub fn set_scene_reference(&mut self,id:SceneDocumentId,visible:bool)->bool{
        if !self.allow_scene_document_switch(){return false;}
        if id!=self.documents.active && !self.documents.parked.contains_key(&id){return false;}
        if visible {
            if !self.scene_reference_enabled(id) && self.documents.references.len()>=MAX_REFERENCES {
                self.console.warn("At most four scene references may be pinned");
                return false;
            }
            self.documents.references.insert(id);
        }else{self.documents.references.remove(&id);}
        true
    }

    /// Returns only parked graphs; never a union graph or an editable NodeId.
    pub fn reference_scene_stages(&self)->Vec<(SceneDocumentId,&Scene)>{
        if self.prefab_edit.is_some(){return Vec::new();}
        self.documents.references.iter().filter_map(|id|self.documents.parked.get(id).map(|p|(*id,&p.scene))).collect()
    }

    pub fn scene_document_info(&self) -> Vec<SceneDocumentInfo> {
        let mut rows: Vec<_> = self.documents.parked.iter().map(|(id, p)| SceneDocumentInfo {
            id: *id, url: p.url.clone(), name: p.scene.name.clone(), dirty: p.url.is_none() || p.history.is_dirty(), active: false, version: p.history.version(), disk_state:p.file.state,
        }).collect();
        // When a prefab stage is open, its owner scene is parked separately.
        let (scene, url, history) = match &self.prefab_edit {
            Some(s) => (&s.scene, &s.scene_url, &s.history),
            None => (&self.scene, &self.scene_url, &self.history),
        };
        rows.push(SceneDocumentInfo { id: self.documents.active, url: url.clone(),
            name: scene.name.clone(), dirty: history.is_dirty() || (self.documents.engaged && url.is_none()),
            active: true, version: history.version(), disk_state:self.documents.file.state });
        rows.sort_by_key(|r| r.id);
        rows
    }

    pub fn workspace_has_dirty_documents(&self) -> bool {
        self.history.is_dirty() || self.scene_document_info().iter().any(|p| p.dirty)
    }

    pub fn scene_document_switch_reason(&self) -> Option<&'static str> {
        if self.documents.pending.is_some() || self.prefab_close.is_some() { Some("Finish the close confirmation first") }
        else if self.prefab_edit.is_some() { Some("Save/exit the prefab stage first") }
        else if self.playing || self.runtime_reserved() || self.build_busy() || self.packages_busy() {
            Some("Stop Play/build/package operation first")
        } else { None }
    }

    fn allow_scene_document_switch(&mut self) -> bool {
        if let Some(reason) = self.scene_document_switch_reason() {
            self.console.warn(reason);
            false
        } else { true }
    }

    pub(super) fn replace_legacy_scene_identity(&mut self) {
        self.documents.active = self.documents.allocate();
        self.documents.view = None;
        self.documents.file = Default::default();
        self.documents.references.clear();
        self.editor_nodes=Default::default();
        self.stage_boundary();
    }

    pub(super) fn enter_prefab_view(&mut self) -> Option<CameraView> {
        self.stage_boundary();
        self.documents.view.take()
    }
    pub(super) fn return_prefab_view(&mut self, view: Option<CameraView>) {
        self.documents.view = view;
        self.stage_boundary();
    }

    /// Exact scanned scene URL only. Validate target before parking the old
    /// document. An already open URL activates its in-memory document, not disk.
    pub fn open_scene_document(&mut self, url: &str) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        if self.scene_url.as_deref().is_some_and(|u| same_url(u, url)) { return true; }
        if let Some(id) = self.documents.parked.iter().find_map(|(id, p)|
            p.url.as_deref().filter(|u| same_url(u, url)).map(|_| *id)) {
            return self.activate_scene_document(id);
        }
        if self.documents.parked.len() + 1 >= MAX_DOCUMENTS {
            self.console.warn("Close an inactive clean scene before opening more (16 document limit)");
            return false;
        }
        // URL must be exactly that of a scene asset. Validate before moving anything.
        if !self.assets.iter().any(|a| !a.is_dir && a.asset_type == "scene" && a.url == url) {
            self.console.warn(format!("Scene document not found: {url}"));
            return false;
        }
        let (scene,revision) = match self.scenes.load_versioned(url) {
            Ok(loaded) => loaded,
            Err(error) => { self.console.warn(format!("Can't open scene document: {error}")); return false; }
        };
        let id = self.documents.allocate();
        let incoming = ParkedScene { editor_nodes:Default::default(), scene, url: Some(url.into()),
            history: History::new(self.profile.history.limit, self.profile.history.merge_window_ms),
            selection: SelectionService::default(), view: None, file: disk::TrackedSceneFile::known(url,revision) };
        self.open_new_document(id, incoming);
        self.remember_asset_url(url);
        true
    }

    pub fn activate_scene_document(&mut self, id: SceneDocumentId) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        if id == self.documents.active { return true; }
        let Some(incoming) = self.documents.parked.remove(&id) else {
            self.console.warn("Scene document no longer open");
            return false;
        };
        self.switch_document(id, incoming);
        true
    }

    /// Empty post-close shell is not an unsaved user document.
    fn empty_shell(&self) -> bool {
        !self.documents.engaged && self.scene_url.is_none()
            && !self.history.is_dirty() && self.scene.len() <= 1
    }

    fn open_new_document(&mut self, id: SceneDocumentId, incoming: ParkedScene) {
        let placeholder = self.empty_shell().then_some(self.documents.active);
        self.switch_document(id, incoming);
        if let Some(old) = placeholder { self.documents.parked.remove(&old); self.documents.references.remove(&old); }
    }

    fn new_empty_document(&mut self) -> (SceneDocumentId, ParkedScene) {
        (self.documents.allocate(), ParkedScene { editor_nodes:Default::default(), scene: Scene::new("New Scene"), url: None,
            history: History::new(self.profile.history.limit, self.profile.history.merge_window_ms),
            selection: SelectionService::default(), view: None, file: Default::default() })
    }

    pub fn new_scene_document(&mut self) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        if self.documents.parked.len() + 1 >= MAX_DOCUMENTS {
            self.console.warn("Close a scene before opening more (16 document limit)");
            return false;
        }
        let (id, incoming) = self.new_empty_document();
        self.open_new_document(id, incoming);
        if self.templates.get("main-camera").is_some() {
            self.create_from_template("main-camera", Some(self.scene.root));
            self.history.clear();
            self.selection = SelectionService::default();
        }
        // Even untouched untitled documents require first save or discard.
        true
    }

    fn switch_document(&mut self, id: SceneDocumentId, incoming: ParkedScene) {
        let old_id = self.documents.active;
        self.history.end_gesture();
        let previous = ParkedScene {
            editor_nodes:std::mem::replace(&mut self.editor_nodes,incoming.editor_nodes),
            scene: std::mem::replace(&mut self.scene, incoming.scene),
            url: std::mem::replace(&mut self.scene_url, incoming.url),
            history: std::mem::replace(&mut self.history, incoming.history),
            selection: std::mem::replace(&mut self.selection, incoming.selection),
            view: std::mem::replace(&mut self.documents.view, incoming.view),
            file: std::mem::replace(&mut self.documents.file,incoming.file),
        };
        self.documents.parked.insert(old_id, previous);
        self.documents.engaged = true;
        self.documents.active = id;
        self.stage_boundary();
        self.ui_requests.push(UiRequest::OpenPanel("scene".into()));
        self.console.info(format!("Active scene document: {}", self.scene.name));
    }

    fn stage_boundary(&mut self){
        self.documents.bump();
        self.discard_layout_import_preview();
        // Cross-document clipboard reference remapping is a later phase.
        self.clipboard.clear();
        self.ui_requests.retain(|r| !matches!(r, UiRequest::RenameNode(_) | UiRequest::FrameSelection
            | UiRequest::FrameLayoutImportPreview | UiRequest::OpenPalette(_)));
        // Pending messages from the previous frame can contain local NodeIds.
        // Never dispatch them against a different graph accidentally.
        if !self.outbox.is_empty() {
            self.outbox.clear();
            self.console.warn("Discarded queued actions from previous scene document");
        }
    }

    pub fn close_parked_scene_document(&mut self, id: SceneDocumentId) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        let Some(doc) = self.documents.parked.get(&id) else { return false; };
        if doc.url.is_none() || doc.history.is_dirty() {
            self.console.warn("Activate and save or undo this scene before closing");
            return false;
        }
        if let Some(doc) = self.documents.parked.remove(&id) { self.documents.references.remove(&id); self.record_closed_url(doc.url); self.remove_own_recovery(id); }
        true
    }

    pub(super) fn parked_document_owns_url(&self, url: &str) -> bool {
        self.documents.parked.values().any(|p| p.url.as_deref().is_some_and(|u| same_url(u, url)))
    }

    /// Prevent losing an open document's backing file when the workspace
    /// contains multiple documents. Includes rename/delete of parent folders.
    pub(super) fn workspace_owns_path(&self, url: &str) -> bool {
        if self.script_workspace.owns(url){return true;}
        let path = path_key(url);
        let prefix = format!("{path}/");
        if self.prefab_edit_url().is_some_and(|url| {
            let u=path_key(url); u==path || u.starts_with(&prefix)
        }) {return true;}
        self.scene_document_info().iter().any(|d| d.url.as_ref().is_some_and(|u| {
            let u = path_key(u); u == path || u.starts_with(&prefix)
        }))
    }

    fn fresh_scene_url(&self, name: &str) -> Result<String, String> {
        // Fresh scan and exclusive creation cover stale cache, duplicate names
        // and a different process winning the same path between scan and save.
        let assets = self.asset_repo.scan()?;
        let base = name.replace(['/', '\\', ':', '<', '>', '"', '|', '?', '*'], "_");
        let base = base.trim_matches([' ', '.']);
        let base = if base.is_empty() { "New Scene" } else { base };
        let open = self.scene_document_info();
        for i in 0..10_000 {
            let suffix = if i == 0 { String::new() } else { format!("-{i:03}") };
            let url = format!("db://assets/{base}{suffix}.scene");
            if !assets.iter().any(|a| same_url(&a.url,&url))
                && !open.iter().any(|d|d.url.as_deref().is_some_and(|u|same_url(u,&url))) {
                return Ok(url);
            }
        }
        Err("No available scene filename".into())
    }

    /// Write directly from the addressed document, without activation or
    /// selection/history transfer. Only mark that document saved on success.
    fn write_scene_document(&mut self, id:SceneDocumentId, copy:bool)->Result<(),String>{
        if self.prefab_edit.is_some(){return Err("Save/exit the prefab stage first".into());}
        let (scene,old_url,file)=self.scene_data(id).ok_or("Scene document no longer open")?;
        let fresh=copy||old_url.is_none();
        let url=if fresh{self.fresh_scene_url(&scene.name)?}else{old_url.clone().unwrap()};
        let published=if fresh {self.scenes.save_new_versioned(&url,scene)}
            else if let Some(expected)=file.expected(&url){self.scenes.save_checked(&url,scene,expected)}
            else {Err("Scene baseline unavailable; reload or Save As Copy".into())};
        let revision=match published {
            Ok(revision)=>revision,
            Err(error)=>{if !fresh{self.check_scene_file(id,true);}return Err(error)}
        };
        self.mark_document_saved(id,url,revision);
        Ok(())
    }

    fn mark_document_saved(&mut self,id:SceneDocumentId,url:String,revision:SceneRevision){
        let file=disk::TrackedSceneFile::known(&url,revision);
        if id==self.documents.active{
            self.scene_url=Some(url.clone());
            self.documents.file=file;
            self.history.mark_saved();
        }else if let Some(doc)=self.documents.parked.get_mut(&id){
            doc.url=Some(url.clone());doc.file=file;doc.history.mark_saved();
        }
        self.remove_own_recovery(id);
        self.console.info(format!("Saved {url}"));
    }

    pub(super) fn save_explicit_scene_path(&mut self,url:&str)->bool{
        let id=self.documents.active;
        let same=self.scene_url.as_deref().is_some_and(|old|same_url(old,url));
        let result=if same{
            self.documents.file.expected(url).ok_or("Baseline unavailable; use Save As Copy".into())
                .and_then(|expected|self.scenes.save_checked(url,&self.scene,expected))
        }else{self.scenes.save_new_versioned(url,&self.scene)};
        match result{
            Ok(revision)=>{self.mark_document_saved(id,url.into(),revision);self.refresh_assets();true}
            Err(error)=>{if same{self.check_scene_file(id,true);}self.console.error(format!("Can't save {url}: {error}"));false}
        }
    }

    pub fn save_active_scene_document(&mut self,copy:bool)->bool {
        match self.write_scene_document(self.documents.active,copy){
            Ok(())=>{self.refresh_assets();true}
            Err(error)=>{self.console.error(format!("Can't save scene: {error}"));false}
        }
    }
    pub fn save_scene_document_copy(&mut self,id:SceneDocumentId)->bool{
        if !self.allow_scene_document_switch(){return false;}
        match self.write_scene_document(id,true){
            Ok(())=>{self.refresh_assets();true}
            Err(error)=>{self.console.error(format!("Can't save scene copy: {error}"));false}
        }
    }

    fn save_document_ids(&mut self, ids: &[SceneDocumentId]) -> bool {
        let rows = self.scene_document_info();
        let mut saved = 0;
        let mut failed = 0;
        for id in ids {
            let Some(row) = rows.iter().find(|r| r.id == *id) else { failed += 1; continue };
            if !row.dirty { continue; }
            match self.write_scene_document(*id, false) {
                Ok(()) => saved += 1,
                Err(error) => {
                    failed += 1;
                    self.console.error(format!("Can't save {}: {error}", row.url.as_deref().unwrap_or(&row.name)));
                }
            }
        }
        if saved > 0 { self.refresh_assets(); }
        self.console.info(format!("Save documents: {saved} saved, {failed} failed"));
        failed == 0
    }

    pub fn save_all_scene_documents(&mut self) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        let ids: Vec<_> = self.scene_document_info().iter().map(|r|r.id).collect();
        self.save_document_ids(&ids)
    }

    fn record_closed_url(&mut self, url: Option<String>) {
        if let Some(url) = url {
            self.documents.recently_closed.retain(|u|!same_url(u,&url));
            self.documents.recently_closed.push(url);
            if self.documents.recently_closed.len() > MAX_DOCUMENTS { self.documents.recently_closed.remove(0); }
        }
    }

    pub fn reopen_last_closed_scene(&mut self) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        let Some(url) = self.documents.recently_closed.last().cloned() else { return false };
        self.refresh_assets();
        if !self.open_scene_document(&url) { return false; }
        self.documents.recently_closed.pop();
        true
    }

    fn close_stamps(&self, ids: &[SceneDocumentId]) -> Option<Vec<CloseStamp>> {
        let rows = self.scene_document_info();
        ids.iter().map(|id| rows.iter().find(|r|r.id==*id).map(|r| CloseStamp {
            id: *id, url: r.url.clone(), version: r.version, dirty: r.dirty,
        })).collect()
    }

    fn stage_document_close(&mut self, ids: Vec<SceneDocumentId>, quitting: bool) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        if ids.is_empty() { return true; }
        let Some(stamps) = self.close_stamps(&ids) else { return false; };
        if !stamps.iter().any(|s|s.dirty) && !quitting { return self.close_document_ids(&ids); }
        let token = self.documents.next_close_token;
        self.documents.next_close_token = token.checked_add(1).expect("close token exhaustion");
        self.outbox.clear();
        self.documents.pending = Some(PendingClose { token, targets: stamps, quitting, error: None });
        true
    }

    pub fn request_close_scene_document(&mut self, id: SceneDocumentId) -> bool {
        self.stage_document_close(vec![id], false)
    }
    pub fn request_close_other_scenes(&mut self, keep: SceneDocumentId) -> bool {
        let rows = self.scene_document_info();
        if !rows.iter().any(|r|r.id == keep) { return false; }
        self.stage_document_close(rows.into_iter().filter(|r|r.id!=keep).map(|r|r.id).collect(), false)
    }
    pub fn request_quit_scene_documents(&mut self) -> bool {
        if self.prefab_edit.is_some(){ return self.request_close_prefab(true); }
        let ids = self.scene_document_info().iter().map(|r|r.id).collect();
        self.stage_document_close(ids,true)
    }

    pub(super) fn close_confirmation_pending(&self) -> bool { self.documents.pending.is_some() }

    pub fn pending_scene_close(&self) -> Option<SceneClosePrompt> {
        let pending = self.documents.pending.as_ref()?;
        let rows = self.scene_document_info();
        let documents = pending.targets.iter().filter_map(|s|rows.iter().find(|r|r.id==s.id).cloned()).collect();
        Some(SceneClosePrompt { token: pending.token, documents, quitting: pending.quitting, error: pending.error.clone() })
    }

    pub fn resolve_scene_close(&mut self, token:u64, decision:SceneCloseDecision)->bool {
        if self.documents.pending.as_ref().is_none_or(|p|p.token!=token) { return false; }
        let pending = self.documents.pending.take().expect("verified close token");
        if decision == SceneCloseDecision::Cancel { return true; }
        if !self.allow_scene_document_switch() { return false; }
        let ids: Vec<_> = pending.targets.iter().map(|s|s.id).collect();
        if self.close_stamps(&ids).as_ref()!=Some(&pending.targets) {
            self.console.warn("Scene changed after close confirmation; review again");
            return false;
        }
        if decision == SceneCloseDecision::Save && !self.save_document_ids(&ids) {
            self.console.warn("Some scenes could not be saved; all documents remain open");
            // Successful saves remain clean. Re-stage with fresh stamps.
            self.stage_document_close(ids, pending.quitting);
            if let Some(retry)=self.documents.pending.as_mut() {
                retry.error=Some("Some scenes could not be saved. All documents remain open. Cancel to inspect Scene Safety or Console, or retry.".into());
            }
            return false;
        }
        if pending.quitting {
            for id in &ids {self.remove_own_recovery(*id);}
            self.documents.quit_approved = true;
            return true;
        }
        self.close_document_ids(&ids)
    }

    fn close_document_ids(&mut self, ids: &[SceneDocumentId]) -> bool {
        // Choose a nearby surviving tab before removing active state.
        let rows = self.scene_document_info();
        if ids.contains(&self.documents.active) {
            let active = self.documents.active;
            let next = rows.iter().filter(|r|!ids.contains(&r.id) && r.id>active).map(|r|r.id).next()
                .or_else(||rows.iter().rev().filter(|r|!ids.contains(&r.id)).map(|r|r.id).next());
            if let Some(next) = next {
                if !self.activate_scene_document(next) { return false; }
            } else {
                let (id, incoming) = self.new_empty_document();
                self.switch_document(id,incoming);
                self.documents.engaged = false;
            }
        }
        for id in ids {
            if let Some(doc) = self.documents.parked.remove(id) { self.documents.references.remove(id); self.record_closed_url(doc.url); self.remove_own_recovery(*id); }
        }
        true
    }

}

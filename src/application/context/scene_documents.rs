//! Session-local scene workspace. The active graph stays in EditorContext so
//! existing commands keep their single-authority API; inactive documents own
//! the detached graph, history, selection and view as one move-only value.
use super::{EditorContext, History, Scene, SelectionService, UiRequest};
use crate::application::camera_bookmarks::CameraView;
use std::collections::BTreeMap;

const MAX_DOCUMENTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SceneDocumentId(pub u64);

pub struct SceneDocumentInfo {
    pub id: SceneDocumentId,
    pub url: Option<String>,
    pub name: String,
    pub dirty: bool,
    pub active: bool,
}

struct ParkedScene {
    scene: Scene,
    url: Option<String>,
    history: History,
    selection: SelectionService,
    view: Option<CameraView>,
}

pub(super) struct SceneDocuments {
    active: SceneDocumentId,
    next: u64,
    epoch: u64,
    engaged: bool,
    parked: BTreeMap<SceneDocumentId, ParkedScene>,
    view: Option<CameraView>,
}

impl Default for SceneDocuments {
    fn default() -> Self {
        Self { active: SceneDocumentId(1), next: 2, epoch: 1, engaged: false, parked: BTreeMap::new(), view: None }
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

fn same_url(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

impl EditorContext {
    pub fn active_scene_document_id(&self) -> SceneDocumentId { self.documents.active }
    /// Changes on every scene/prefab activation, even if a URL or history version repeats.
    pub fn scene_document_epoch(&self) -> u64 { self.documents.epoch }
    pub fn scene_document_view(&self) -> Option<CameraView> { self.documents.view }
    pub fn set_scene_document_view(&mut self, view: CameraView) {
        if let Ok(view) = view.validate() { self.documents.view = Some(view); }
    }
    pub fn scene_workspace_active(&self) -> bool { !self.documents.parked.is_empty() }
    pub(super) fn engaged_workspace_dirty(&self) -> bool {
        self.documents.engaged && self.history.is_dirty()
    }

    pub fn scene_document_info(&self) -> Vec<SceneDocumentInfo> {
        let mut rows: Vec<_> = self.documents.parked.iter().map(|(id, p)| SceneDocumentInfo {
            id: *id, url: p.url.clone(), name: p.scene.name.clone(), dirty: p.history.is_dirty(), active: false,
        }).collect();
        // When a prefab stage is open, its owner scene is parked separately.
        let (scene, url, history) = match &self.prefab_edit {
            Some(s) => (&s.scene, &s.scene_url, &s.history),
            None => (&self.scene, &self.scene_url, &self.history),
        };
        rows.push(SceneDocumentInfo { id: self.documents.active, url: url.clone(),
            name: scene.name.clone(), dirty: history.is_dirty(), active: true });
        rows.sort_by_key(|r| r.id);
        rows
    }

    pub fn workspace_has_dirty_documents(&self) -> bool {
        self.documents.engaged && (self.history.is_dirty()
            || self.prefab_edit.as_ref().is_some_and(|s| s.history.is_dirty())
            || self.documents.parked.values().any(|p| p.history.is_dirty()))
    }

    pub fn scene_document_switch_reason(&self) -> Option<&'static str> {
        if self.prefab_edit.is_some() { Some("Save/exit the prefab stage first") }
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
        self.documents.bump();
        self.invalidate_layout_import_preview();
    }

    pub(super) fn enter_prefab_view(&mut self) -> Option<CameraView> {
        self.documents.bump();
        self.documents.view.take()
    }
    pub(super) fn return_prefab_view(&mut self, view: Option<CameraView>) {
        self.documents.view = view;
        self.documents.bump();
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
        let scene = match self.scenes.load(url) {
            Ok(scene) => scene,
            Err(error) => { self.console.warn(format!("Can't open scene document: {error}")); return false; }
        };
        let id = self.documents.allocate();
        let incoming = ParkedScene { scene, url: Some(url.into()),
            history: History::new(self.profile.history.limit, self.profile.history.merge_window_ms),
            selection: SelectionService::default(), view: None };
        self.switch_document(id, incoming);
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

    fn switch_document(&mut self, id: SceneDocumentId, incoming: ParkedScene) {
        let old_id = self.documents.active;
        self.history.end_gesture();
        let previous = ParkedScene {
            scene: std::mem::replace(&mut self.scene, incoming.scene),
            url: std::mem::replace(&mut self.scene_url, incoming.url),
            history: std::mem::replace(&mut self.history, incoming.history),
            selection: std::mem::replace(&mut self.selection, incoming.selection),
            view: std::mem::replace(&mut self.documents.view, incoming.view),
        };
        self.documents.parked.insert(old_id, previous);
        self.documents.engaged = true;
        self.documents.active = id;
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
        self.ui_requests.push(UiRequest::OpenPanel("scene".into()));
        self.console.info(format!("Active scene document: {}", self.scene.name));
    }

    pub fn close_parked_scene_document(&mut self, id: SceneDocumentId) -> bool {
        if !self.allow_scene_document_switch() { return false; }
        let Some(doc) = self.documents.parked.get(&id) else { return false; };
        if doc.history.is_dirty() {
            self.console.warn("Activate and save or undo this scene before closing");
            return false;
        }
        self.documents.parked.remove(&id);
        true
    }

    pub(super) fn parked_document_owns_url(&self, url: &str) -> bool {
        self.documents.parked.values().any(|p| p.url.as_deref().is_some_and(|u| same_url(u, url)))
    }

    /// Prevent losing an open document's backing file when the workspace
    /// contains multiple documents. Includes rename/delete of parent folders.
    pub(super) fn workspace_owns_path(&self, url: &str) -> bool {
        if !self.scene_workspace_active() { return false; }
        let path = url.trim_end_matches('/').to_lowercase();
        let prefix = format!("{path}/");
        self.scene_document_info().iter().any(|d| d.url.as_ref().is_some_and(|u| {
            let u = u.to_lowercase(); u == path || u.starts_with(&prefix)
        }))
    }
}

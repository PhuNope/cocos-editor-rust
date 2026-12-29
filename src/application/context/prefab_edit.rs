//! Edit the resolved graph separately from the user's scene. A variant
//! stays a delta against its immediate base, even when that base is a variant.
use super::{EditorContext, History, PrefabEditSession, Scene, SceneCloseDecision, SceneDocumentId, UiRequest};
use crate::application::ports::SceneRevision;

/// A scene document remains the owner while a separate prefab graph is active.
/// Local NodeIds are never a stage identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthoringStageId {
    Scene(SceneDocumentId),
    Prefab { owner: SceneDocumentId, activation: u64 },
}

#[derive(Clone, Debug)]
pub struct PrefabClosePrompt {
    pub token: u64,
    pub stage: AuthoringStageId,
    pub url: String,
    pub quitting: bool,
    pub error: Option<String>,
    version: u64,
    revision: SceneRevision,
    dirty: bool,
}
use crate::domain::prefab::{PrefabAsset, PrefabFile, PrefabVariant, apply_overrides, diff_prefabs};

impl EditorContext {
    pub fn authoring_stage_id(&self) -> AuthoringStageId {
        self.prefab_edit.as_ref().map(|s|s.stage)
            .unwrap_or(AuthoringStageId::Scene(self.active_scene_document_id()))
    }

    pub fn prefab_owner_label(&self) -> Option<String> {
        self.prefab_edit.as_ref().map(|s|s.scene_url.clone().unwrap_or_else(||s.scene.name.clone()))
    }

    pub fn enter_prefab_edit(&mut self, url: &str) -> bool {
        if self.prefab_edit.is_some() {
            self.console.error("Already editing a prefab. Save or exit first.");
            return false;
        }
        if let Some(reason)=self.scene_document_switch_reason() {
            self.console.error(reason);
            return false;
        }
        match self.open_prefab_document(url) {
            Ok(())=>true,
            Err(error)=>{self.console.error(error);false}
        }
    }

    fn variant_base(&self, variant: &PrefabVariant) -> Result<PrefabAsset, String> {
        let info = self.asset(&variant.base).or_else(|| self.asset(&variant.base_url))
            .ok_or_else(|| format!("Missing prefab base {}", variant.base_url))?;
        self.resolve_prefab(&info.uuid, None)
    }

    fn open_prefab_document(&mut self, key: &str) -> Result<(), String> {
        let info = self.asset(key).filter(|a| a.asset_type == "prefab")
            .ok_or_else(|| format!("Prefab {key} not found"))?;
        let url = info.url.clone();
        let source = self.asset_repo.read_text(&url)?;
        let (asset, base) = match PrefabFile::from_json(&source)? {
            PrefabFile::Prefab(asset) => (asset, None),
            PrefabFile::Variant(variant) => {
                let base = self.variant_base(&variant)?;
                (apply_overrides(&base, &variant.overrides), Some(base))
            }
        };
        // Validate before parking anything. No instantiation or id remapping.
        let scene = Scene::from_prefab(&info.name, asset.root, asset.nodes)?;
        scene.validate_loaded_graph()?;
        let history = History::new(self.profile.history.limit, self.profile.history.merge_window_ms);
        self.history.end_gesture();
        let view = self.enter_prefab_view();
        let stage=AuthoringStageId::Prefab{owner:self.active_scene_document_id(),activation:self.scene_document_epoch()};
        self.prefab_edit = Some(PrefabEditSession {
            stage, view, source, base, url: url.clone(),
            editor_nodes:std::mem::take(&mut self.editor_nodes),
            scene: std::mem::replace(&mut self.scene, scene),
            scene_url: self.scene_url.take(),
            history: std::mem::replace(&mut self.history, history),
            selection: std::mem::take(&mut self.selection),
        });
        self.selection.select_node(self.scene.root);
        self.ui_requests.push(UiRequest::OpenPanel("scene".into()));
        self.console.info(format!("Editing prefab {url}"));
        Ok(())
    }

    fn encode_prefab_edit(&self, session: &PrefabEditSession) -> Result<String, String> {
        if self.asset_repo.read_text(&session.url)? != session.source {
            return Err("The prefab changed outside this session. Reopen it before saving".into());
        }
        self.scene.validate_loaded_graph()?;
        let (root, nodes) = self.scene.prefab_parts();
        let asset = PrefabAsset { kind: "prefab".into(), root, nodes };
        let Some(base) = &session.base else {
            return serde_json::to_string_pretty(&asset).map_err(|e| e.to_string());
        };
        let PrefabFile::Variant(mut variant) = PrefabFile::from_json(&session.source)? else {
            return Err("Expected a prefab variant".into());
        };
        if &self.variant_base(&variant)? != base {
            return Err("The base prefab changed. Reopen the variant before saving".into());
        }
        variant.overrides = diff_prefabs(base, &asset);
        // The override format cannot represent every graph operation, e.g.
        // reparenting inherited nodes. Never silently lose edits on Save.
        let text = serde_json::to_string_pretty(&variant).map_err(|e| e.to_string())?;
        let saved: PrefabVariant = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let mut restored = apply_overrides(base, &saved.overrides);
        restored.nodes.sort_by_key(|node| node.id.0);
        if restored != asset {
            return Err("These edits cannot be represented as variant overrides. Undo them before saving".into());
        }
        Ok(text)
    }

    pub fn save_prefab_edit(&mut self) {
        let Some(session) = &self.prefab_edit else { return };
        if !self.history.is_dirty() { return; }
        let url = session.url.clone();
        let result = self.encode_prefab_edit(session).and_then(|text| {
            self.asset_repo.write_text_checked(&url, &session.source, &text)?;
            Ok(text)
        });
        match result {
            Ok(text) => {
                if let Some(session) = &mut self.prefab_edit {
                    session.source = text;
                }
                self.history.mark_saved();
                self.refresh_assets();
                self.console.info(format!("Saved prefab {url}"));
            }
            Err(e) => self.console.error(format!("Can't save prefab {url}: {e}")),
        }
    }

    fn prefab_scene_revision(&self) -> Option<SceneRevision> {
        serde_json::to_vec(&self.scene).ok().map(|bytes|SceneRevision::of_bytes(&bytes))
    }

    pub fn pending_prefab_close(&self) -> Option<PrefabClosePrompt> { self.prefab_close.clone() }

    pub fn request_close_prefab(&mut self, quitting: bool) -> bool {
        if self.prefab_close.is_some() || self.close_confirmation_pending() { return false; }
        let Some(url)=self.prefab_edit_url().map(str::to_owned) else {return false};
        if !self.history.is_dirty() {
            self.exit_prefab_edit(false);
            return !quitting || self.request_quit_scene_documents();
        }
        let Some(revision)=self.prefab_scene_revision() else {return false};
        self.history.end_gesture();
        let token=self.next_prefab_close_token;
        self.next_prefab_close_token=token.checked_add(1).expect("prefab close token exhaustion");
        self.outbox.clear();
        self.prefab_close=Some(PrefabClosePrompt {token, stage:self.authoring_stage_id(),url,quitting,error:None,
            version:self.history.version(),revision,dirty:self.history.is_dirty()});
        true
    }

    pub fn resolve_prefab_close(&mut self,token:u64,decision:SceneCloseDecision)->bool {
        if self.prefab_close.as_ref().is_none_or(|p|p.token!=token) {return false;}
        let prompt=self.prefab_close.take().expect("checked prefab close token");
        if decision==SceneCloseDecision::Cancel {return true;}
        if self.authoring_stage_id()!=prompt.stage || self.prefab_edit_url()!=Some(prompt.url.as_str())
            || self.history.version()!=prompt.version || self.history.is_dirty()!=prompt.dirty
            || self.prefab_scene_revision()!=Some(prompt.revision) {
            self.console.warn("Prefab stage changed after confirmation; review again");
            return false;
        }
        if decision==SceneCloseDecision::Save {
            self.save_prefab_edit();
            if self.history.is_dirty() {
                self.request_close_prefab(prompt.quitting);
                if let Some(retry)=self.prefab_close.as_mut() {
                    retry.error=Some("Prefab was not saved. The draft is still open. Cancel to inspect Console, or discard explicitly.".into());
                }
                return false;
            }
        }
        self.exit_prefab_edit(false);
        !prompt.quitting || self.request_quit_scene_documents()
    }

    /// Explicit trusted Save or Discard. UI requests must go through the close prompt.
    pub fn exit_prefab_edit(&mut self, save: bool) {
        if self.prefab_close.is_some() {return;}
        if save && self.history.is_dirty() {
            self.save_prefab_edit();
            if self.history.is_dirty() { return; }
        }
        let Some(session) = self.prefab_edit.take() else { return };
        self.history.end_gesture();
        self.scene = session.scene;
        self.editor_nodes=session.editor_nodes;
        self.scene_url = session.scene_url;
        self.history = session.history;
        self.selection = session.selection;
        self.return_prefab_view(session.view);
        self.ui_requests.push(UiRequest::OpenPanel("scene".into()));
        self.console.info(format!("Closed prefab {}", session.url));
    }
}

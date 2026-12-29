//! Edit the resolved graph separately from the user's scene. A variant
//! stays a delta against its immediate base, even when that base is a variant.
use super::{EditorContext, History, PrefabEditSession, Scene};
use crate::domain::prefab::{PrefabAsset, PrefabFile, PrefabVariant, apply_overrides, diff_prefabs};

impl EditorContext {
    pub fn enter_prefab_edit(&mut self, url: &str) -> bool {
        if self.prefab_edit.is_some() {
            self.console.error("Already editing a prefab. Save or exit first.");
            return false;
        }
        if self.playing || self.runtime_reserved() {
            self.console.error("Stop the preview before editing a prefab");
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
        let history = History::new(self.profile.history.limit, self.profile.history.merge_window_ms);
        self.invalidate_layout_import_preview();
        self.history.end_gesture();
        let view = self.enter_prefab_view();
        self.prefab_edit = Some(PrefabEditSession {
            view, source, base, url: url.clone(),
            scene: std::mem::replace(&mut self.scene, scene),
            scene_url: self.scene_url.take(),
            history: std::mem::replace(&mut self.history, history),
            selection: std::mem::take(&mut self.selection),
        });
        self.selection.select_node(self.scene.root);
        self.console.info(format!("Editing prefab {url}"));
        Ok(())
    }

    fn encode_prefab_edit(&self, session: &PrefabEditSession) -> Result<String, String> {
        if self.asset_repo.read_text(&session.url)? != session.source {
            return Err("The prefab changed outside this session. Reopen it before saving".into());
        }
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
            self.asset_repo.write_text(&url, &text)?;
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

    pub fn exit_prefab_edit(&mut self, save: bool) {
        if save && self.history.is_dirty() {
            self.save_prefab_edit();
            if self.history.is_dirty() { return; }
        }
        let Some(session) = self.prefab_edit.take() else { return };
        self.scene = session.scene;
        self.scene_url = session.scene_url;
        self.history = session.history;
        self.selection = session.selection;
        self.return_prefab_view(session.view);
        self.console.info(format!("Closed prefab {}", session.url));
    }
}

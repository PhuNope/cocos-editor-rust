//! Opt-in semantic refresh use case. Run on an application worker, never the UI thread.
use std::path::{Path, PathBuf};
use crate::domain::semantic::SemanticIndex;

#[derive(Clone, Debug)]
pub struct GeneratedSemanticSnapshot {
    pub index: SemanticIndex,
    /// Staged TypeScript source for temp/generated/serialization-bindings.ts.
    /// The build must typecheck and compile it before use.
    pub bindings_source: String,
    /// SHA-256 of compiler-visible inputs and generated output (host-local).
    pub fingerprint: String,
}

pub trait SemanticGenerator {
    fn generate(&self, project_root: &Path) -> Result<GeneratedSemanticSnapshot, String>;
    /// Read-only re-analysis. Must not allocate persistent IDs or publish output.
    fn is_current(&self, project_root: &Path, fingerprint: &str) -> Result<bool, String>;
}

#[derive(Default)]
pub struct SemanticGenerationService {
    current: Option<(PathBuf, GeneratedSemanticSnapshot)>,
}

impl SemanticGenerationService {
    /// Invalidate on project/source/config/dependency changes. No implicit cache reuse.
    pub fn invalidate(&mut self) {
        self.current = None;
    }

    /// Presence only, not proof of freshness.
    pub fn has_snapshot(&self, project_root: &Path) -> bool {
        self.current.as_ref().is_some_and(|(root, _)| root == project_root)
    }

    /// Revalidate before consumption; invalidate on mismatch or failed check.
    /// Call on a worker. Source edits after the check still require coordination.
    pub fn checked_snapshot(
        &mut self, project_root: &Path, generator: &dyn SemanticGenerator,
    ) -> Result<Option<&GeneratedSemanticSnapshot>, String> {
        let Some((root, snapshot)) = &self.current else { return Ok(None) };
        if root != project_root { return Ok(None); }
        match generator.is_current(project_root, &snapshot.fingerprint) {
            Ok(true) => Ok(self.current.as_ref().map(|(_, snapshot)| snapshot)),
            Ok(false) => { self.invalidate(); Ok(None) }
            Err(error) => { self.invalidate(); Err(error) }
        }
    }

    /// Always request fresh generation. On any error the previous snapshot is unavailable.
    /// Callers must invalidate when inputs change after this call; no watcher yet.
    pub fn refresh(
        &mut self, project_root: &Path, generator: &dyn SemanticGenerator,
    ) -> Result<&GeneratedSemanticSnapshot, String> {
        self.invalidate();
        let snapshot = generator.generate(project_root)?;
        if !snapshot.index.binding_ready() {
            return Err("Expected binding-ready semantic metadata".into());
        }
        if !valid_fingerprint(&snapshot.fingerprint) {
            return Err("Invalid semantic fingerprint".into());
        }
        self.current = Some((project_root.to_path_buf(), snapshot));
        Ok(&self.current.as_ref().expect("snapshot just stored").1)
    }
}

pub(crate) fn valid_fingerprint(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

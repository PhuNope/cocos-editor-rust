//! Opt-in semantic refresh use case. Run on an application worker, never the UI thread.
use std::path::{Path, PathBuf};
use crate::domain::semantic::SemanticIndex;

#[derive(Clone, Debug)]
pub struct GeneratedSemanticSnapshot {
    pub index: SemanticIndex,
    /// Staged TypeScript source for temp/generated/serialization-bindings.ts.
    /// The build must typecheck and compile it before use.
    pub bindings_source: String,
}

pub trait SemanticGenerator {
    fn generate(&self, project_root: &Path) -> Result<GeneratedSemanticSnapshot, String>;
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

    pub fn snapshot(&self, project_root: &Path) -> Option<&GeneratedSemanticSnapshot> {
        self.current.as_ref().filter(|(root, _)| root == project_root).map(|(_, snapshot)| snapshot)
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
        self.current = Some((project_root.to_path_buf(), snapshot));
        Ok(&self.current.as_ref().expect("snapshot just stored").1)
    }
}

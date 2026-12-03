//! Build & preview use cases. The pipeline itself is behind the `Builder` port (infrastructure);
//! the editor only decides what goes in: the open scene, defines, and what the scripts declare.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::Scene;
use super::semantic_generation::{SemanticGenerationService, SemanticGenerator};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BuildMode {
    #[default]
    Debug,
    Release,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildOptions {
    /// Platform id (`web`).
    pub platform: String,
    pub mode: BuildMode,
    /// A preview build (adds the `PREVIEW` define, goes to its own folder).
    pub preview: bool,
    /// Extra defines for `#if` (besides the ones the mode and platform add).
    pub defines: Vec<String>,
    /// Opt-in strict Cocos 3.8 scene artifact for non-preview builds.
    #[serde(default)]
    pub native_scene: bool,
    /// Explicitly flatten prefab variants and nested snapshots in native outputs.
    #[serde(default)]
    pub native_prefabs: bool,
    /// Opt-in strict project-source metadata validation (not runtime activation).
    #[serde(default)]
    pub semantic_preflight: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self { platform: "web".into(), mode: BuildMode::Debug, preview: false, defines: Vec::new(), native_scene: false, native_prefabs: false, semantic_preflight: false }
    }
}

impl BuildOptions {
    /// Defines that are true for this build. `EDITOR` is never one of them.
    pub fn effective_defines(&self) -> BTreeSet<String> {
        let mut d: BTreeSet<String> =
            self.defines.iter().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty() && s != "EDITOR").collect();
        d.insert("BUILD".into());
        d.insert(self.platform.to_uppercase());
        if self.mode == BuildMode::Debug {
            d.insert("DEBUG".into());
        }
        if self.preview {
            d.insert("PREVIEW".into());
        }
        d
    }
}

/// Everything the pipeline needs from the editor.
pub struct BuildInput<'a> {
    pub project_name: String,
    pub scene: &'a Scene,
    pub scene_url: Option<String>,
    pub design: (f64, f64),
    pub interfaces: BTreeSet<String>,
    /// interface -> component classes implementing it.
    pub implementations: BTreeMap<String, Vec<String>>,
}

/// Validated project-source metadata summary, not a target bundle or runtime registry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticPreflightReport {
    pub fingerprint: String,
    pub classes: usize,
    pub managed_candidates: usize,
}

/// Always generate and recheck immediately before the caller's output mutation.
pub fn semantic_preflight(
    project_root: &Path,
    generator: &dyn SemanticGenerator,
) -> Result<SemanticPreflightReport, String> {
    let mut service = SemanticGenerationService::default();
    service.refresh(project_root, generator)?;
    let snapshot = service.checked_snapshot(project_root, generator)?
        .ok_or_else(|| "Semantic inputs changed; retry build".to_owned())?;
    Ok(SemanticPreflightReport {
        fingerprint: snapshot.fingerprint.clone(),
        classes: snapshot.index.classes().count(),
        managed_candidates: snapshot.index.classes().filter(|class| class.managed_eligible).count(),
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BuildReport {
    pub out_dir: PathBuf,
    /// Page to open for a web build/preview.
    pub entry: Option<PathBuf>,
    /// Native scene artifact (not an engine-load guarantee).
    #[serde(default)]
    pub native_scene: Option<PathBuf>,
    /// Standalone native prefab artifacts; source editor assets stay unchanged.
    #[serde(default)]
    pub native_prefabs: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_preflight: Option<SemanticPreflightReport>,
    pub files_copied: usize,
    pub scripts: usize,
    pub scenes: usize,
    /// Editor-only folders left out of the build.
    pub editor_folders_skipped: usize,
    pub directive_lines_removed: usize,
    pub editor_blocks_removed: usize,
    pub generic_calls_rewritten: usize,
    pub interface_calls_rewritten: usize,
    pub warnings: Vec<String>,
    pub millis: u128,
    pub defines: Vec<String>,
}

pub trait Builder {
    fn build(&self, input: &BuildInput, opts: &BuildOptions) -> Result<BuildReport, String>;
}

/// Starts outside programs: the system file viewer, the web browser, the code editor (IDE).
pub trait Launcher {
    /// Open a file or folder with the system.
    fn open(&self, path: &std::path::Path) -> Result<(), String>;
    /// Open a page in `browser` (an executable path), or the system's default web browser when
    /// empty. Returns what was started, for the log.
    fn open_in_browser(&self, page: &std::path::Path, browser: &str, args: &str) -> Result<String, String>;
    /// Open the project folder (and optionally a file) in a code editor: `auto`, `vscode`,
    /// `webstorm` or `custom` (then `ide_path` + `args` with ${project} / ${file}).
    fn open_in_ide(&self, project: &std::path::Path, file: Option<&std::path::Path>, ide: &str, ide_path: &str, args: &str) -> Result<String, String>;
}

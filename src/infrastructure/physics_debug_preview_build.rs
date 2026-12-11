//! Explicit trusted, physics-only build-to-preview request. All I/O and
//! compilation run on the debug worker; no publication into project build/.
use std::{fs::{self, File}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use crate::application::build::{BuildControl, BuildSnapshot};
use super::{
    build::stage_authored_preview_solver,
    host_process::{RunDirectory, diagnostics, wait_controlled_checked},
    physics_debug_authored_binding::AuthoredPreviewBinding,
    physics_debug_preview_assets::{AuthoredPreviewMode, PreviewAssets, VerifiedPlaybackAssets},
    physics_debug_preview_launch::{PreviewBrowserMode, TrustedCompiledPreview},
};

const STAGE_TIMEOUT: Duration = Duration::from_secs(300);
const LOG_LIMIT: u64 = 4 * 1024 * 1024;

/// Keep the verified control capability intact across the owned build
/// boundary. A frame-only artifact cannot be promoted by a launch flag.
pub(super) enum PreparedAuthoredAssets {
    Frames(PreviewAssets),
    Playback(VerifiedPlaybackAssets),
}

#[derive(Clone)]
pub struct TrustedAuthoredPreviewBuild {
    node: PathBuf,
    engine: PathBuf,
    browser: PathBuf,
    mode: PreviewBrowserMode,
    simulation: AuthoredPreviewMode,
    #[cfg(test)]
    ci_no_sandbox: bool,
}

impl TrustedAuthoredPreviewBuild {
    /// Lexical checks only. Explicit trusted tools, never PATH discovery.
    pub fn new(node: PathBuf, engine: PathBuf, browser: PathBuf, mode: PreviewBrowserMode) -> Result<Self, String> {
        if [&node, &engine, &browser].iter().any(|p| !p.is_absolute()) {
            return Err("Authored preview requires absolute executable and Engine paths".into());
        }
        Ok(Self { node, engine, browser, mode, simulation: AuthoredPreviewMode::Finite,
            #[cfg(test)] ci_no_sandbox: false })
    }

    /// Explicit trusted caller opt-in. Host tools are still independent
    /// of the session's non-persisted UI mode selection.
    pub fn with_continuous_simulation(self) -> Self {
        self.with_simulation_mode(AuthoredPreviewMode::Continuous)
    }

    pub fn with_simulation_mode(mut self, mode: AuthoredPreviewMode) -> Self {
        self.simulation = mode;
        self
    }

    pub fn with_playback(self) -> Self {
        self.with_simulation_mode(AuthoredPreviewMode::Playback)
    }

    pub(super) fn simulation(&self) -> AuthoredPreviewMode { self.simulation }

    /// Explicit opt-in from the trusted host environment, never project data.
    /// No PATH lookup, filesystem probing or inherited CI sandbox override.
    pub fn from_host_environment() -> Result<Self, String> {
        let required = |key: &str| std::env::var_os(key).map(PathBuf::from)
            .ok_or_else(|| format!("Configure {key} with an absolute trusted host path"));
        Self::new(required("COCOS_PHYSICS_PREVIEW_NODE")?,
            required("COCOS_PHYSICS_PREVIEW_ENGINE")?,
            required("COCOS_PHYSICS_PREVIEW_CHROMIUM")?, PreviewBrowserMode::Headless)
    }

    #[cfg(test)]
    pub(crate) fn with_ci_no_sandbox(mut self) -> Self {
        self.ci_no_sandbox = true;
        self
    }

    /// Stage exclusively in a fresh owned directory. The immutable assets
    /// outlive the directory, not the other way around. Cancellation is
    /// cooperative for filesystem work and bounded for the direct stage child.
    pub(super) fn prepare(self, project: &Path, snapshot: &BuildSnapshot,
        control: &BuildControl) -> Result<(Command, PreparedAuthoredAssets), String>
    {
        control.checkpoint()?;
        let binding = AuthoredPreviewBinding::from_snapshot(snapshot).map_err(|e| format!("Authored export: {e:?}"))?;
        let stage_script = self.engine.join("scripts/physics/debug-preview/stage.mjs");
        if !self.node.is_file() || !self.browser.is_file() || !self.engine.is_dir()
            || !stage_script.is_file() {
            return Err("Missing trusted Node, Chromium, Engine or preview stage script".into());
        }
        let run = RunDirectory::create()?;
        let root = run.0.canonicalize().map_err(|e| e.to_string())?;
        let input = root.join("native-export");
        let output = root.join("compiled");
        fs::create_dir(&input).map_err(|e| e.to_string())?;
        fs::create_dir(input.join("scenes")).map_err(|e| e.to_string())?;
        fs::write(input.join("scenes/current.cocos.scene"), binding.native_scene()).map_err(|e| e.to_string())?;
        let (digest, expected_physics) = stage_authored_preview_solver(project, &input, control)?;
        control.checkpoint()?;
        let stdout = root.join("stage.stdout");
        let stderr = root.join("stage.stderr");
        let mut command = Command::new(&self.node);
        command.arg(stage_script).arg(input.join("physics")).arg(&digest).arg(&output).arg(&input)
            .current_dir(&self.engine).stdin(Stdio::null())
            .stdout(File::create(&stdout).map_err(|e| e.to_string())?)
            .stderr(File::create(&stderr).map_err(|e| e.to_string())?)
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").env_remove("COCOS_CHROMIUM_NO_SANDBOX");
        match self.simulation {
            AuthoredPreviewMode::Finite => {}
            AuthoredPreviewMode::Continuous => { command.arg("--continuous"); }
            AuthoredPreviewMode::Playback => { command.arg("--playback"); }
        }
        let mut child = command.spawn().map_err(|e| format!("Start authored preview stage: {e}"))?;
        let result = wait_controlled_checked(&mut child, Some(control), STAGE_TIMEOUT, "Authored preview stage", || {
            for path in [&stdout, &stderr] {
                if fs::metadata(path).map_err(|e| e.to_string())?.len() > LOG_LIMIT {
                    return Err("Authored preview stage diagnostic budget exceeded".into());
                }
            }
            Ok(())
        });
        let status = result.map_err(|e| format!("{e}; {}", diagnostics(&stderr)))?;
        if !status.success() { return Err(format!("Authored preview stage failed: {}", diagnostics(&stderr))); }
        control.checkpoint()?;
        let assets = match self.simulation {
            AuthoredPreviewMode::Playback => PreparedAuthoredAssets::Playback(
                PreviewAssets::from_verified_playback(&output, &binding, &expected_physics, &digest)
                    .map_err(|e| format!("Authored playback verification: {e:?}"))?),
            mode => {
                let assets = PreviewAssets::from_authored_preview_mode(&output, &binding, mode)
                    .map_err(|e| format!("Authored receipt: {e:?}"))?;
                assets.verify_authored_settings(&expected_physics, &digest, mode)
                    .map_err(|e| format!("Authored settings: {e:?}"))?;
                PreparedAuthoredAssets::Frames(assets)
            }
        };
        control.checkpoint()?;
        let request = TrustedCompiledPreview::new(self.node, self.engine, self.browser, output, self.mode)
            .map_err(|e| format!("Authored launch: {e:?}"))?;
        #[cfg(test)]
        let request = if self.ci_no_sandbox { request.with_ci_no_sandbox() } else { request };
        let (command, _) = request.into_command().map_err(|e| format!("Authored launch: {e:?}"))?;
        Ok((command, assets))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_rejects_relative_tool_paths() {
        let path = std::env::temp_dir().canonicalize().unwrap();
        assert!(TrustedAuthoredPreviewBuild::new("node".into(), path.clone(), path, PreviewBrowserMode::Headless).is_err());
    }

    #[test]
    fn continuous_is_explicit_and_not_default() {
        let path = std::env::temp_dir().canonicalize().unwrap();
        let request = TrustedAuthoredPreviewBuild::new(path.clone(), path.clone(), path, PreviewBrowserMode::Headless).unwrap();
        assert_eq!(request.simulation(), AuthoredPreviewMode::Finite);
        assert_eq!(request.with_continuous_simulation().simulation(), AuthoredPreviewMode::Continuous);
    }

    #[test]
    fn playback_request_is_explicit_and_requires_trusted_tools() {
        let directory = RunDirectory::create().unwrap();
        let path = directory.0.canonicalize().unwrap();
        let request = TrustedAuthoredPreviewBuild::new(path.join("missing-node"), path.clone(), path.clone(), PreviewBrowserMode::Headless).unwrap();
        assert_eq!(request.simulation(), AuthoredPreviewMode::Finite);
        let request = request.with_playback();
        assert_eq!(request.simulation(), AuthoredPreviewMode::Playback);
        let snapshot = super::super::physics_debug_authored_binding::test_snapshot();
        let error = match request.prepare(&path, &snapshot, &BuildControl::default()) {
            Ok(_) => panic!("Missing tools admitted"),
            Err(error) => error,
        };
        assert_eq!(error, "Missing trusted Node, Chromium, Engine or preview stage script");
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
    }

    #[test]
    fn cancelled_stage_never_touches_tools_or_project() {
        let path = std::env::temp_dir().canonicalize().unwrap();
        let request = TrustedAuthoredPreviewBuild::new(path.join("missing-node"), path.clone(), path.clone(), PreviewBrowserMode::Headless).unwrap();
        let control = BuildControl::default();
        assert!(control.cancel());
        let snapshot = super::super::physics_debug_authored_binding::test_snapshot();
        let error = match request.prepare(&path, &snapshot, &control) {
            Ok(_) => panic!("Cancelled stage launched"),
            Err(error) => error,
        };
        assert_eq!(error, "Build cancelled");
    }
}

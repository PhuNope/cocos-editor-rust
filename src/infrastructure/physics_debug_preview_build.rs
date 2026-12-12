//! Explicit trusted, physics-only build-to-preview request. All I/O and
//! compilation run on the debug worker; no publication into project build/.
use std::{fs::{self, File}, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use crate::application::build::{BuildControl, BuildSnapshot};
use super::{
    build::stage_authored_preview_solver,
    host_process::{RunDirectory, diagnostics, wait_controlled_checked},
    physics_debug_authored_binding::AuthoredPreviewBinding,
    physics_debug_preview_assets::{AuthoredPreviewMode, PreviewAssets, VerifiedPlaybackAssets, PreviewSettingsProvenance},
    physics_debug_preview_launch::{PreviewBrowserMode, TrustedCompiledPreview},
};

const STAGE_TIMEOUT: Duration = Duration::from_secs(300);
const LOG_LIMIT: u64 = 4 * 1024 * 1024;
const SHUTDOWN_CONTRACT: &str = include_str!("../../docs/contracts/physics-debug-preview-shutdown-v1.md");
const SHUTDOWN_CONTRACT_LIMIT: u64 = 16 * 1024;

/// Trusted checkout compatibility declaration, not executable attestation.
/// Bound reads and normalize only checkout line endings. Old or unknown
/// Playback hosts must fail before staging, not silently downgrade Stop.
fn require_cooperative_shutdown_contract(engine: &Path) -> Result<(), String> {
    let path = engine.join("docs/contracts/physics-debug-preview-shutdown-v1.md");
    let error = || "Playback requires a compatible Engine cooperative shutdown contract".to_owned();
    let metadata = fs::metadata(&path).map_err(|_| error())?;
    if !metadata.is_file() || metadata.len() > SHUTDOWN_CONTRACT_LIMIT { return Err(error()); }
    let mut actual = String::new();
    File::open(path).map_err(|_| error())?.take(SHUTDOWN_CONTRACT_LIMIT + 1)
        .read_to_string(&mut actual).map_err(|_| error())?;
    if actual.len() as u64 > SHUTDOWN_CONTRACT_LIMIT
        || actual.replace("\r\n", "\n") != SHUTDOWN_CONTRACT.replace("\r\n", "\n") {
        return Err(error());
    }
    Ok(())
}

/// Keep the verified control capability intact across the owned build
/// boundary. A frame-only artifact cannot be promoted by a launch flag.
pub(super) enum PreparedAuthoredAssets {
    Frames(PreviewAssets),
    Playback(VerifiedPlaybackAssets),
}

impl PreparedAuthoredAssets {
    pub(super) fn settings_provenance(&self) -> Option<&PreviewSettingsProvenance> {
        match self {
            Self::Frames(assets) => assets.settings_provenance(),
            Self::Playback(assets) => assets.settings_provenance(),
        }
    }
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

    pub(crate) fn simulation(&self) -> AuthoredPreviewMode { self.simulation }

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
        if self.simulation == AuthoredPreviewMode::Playback {
            require_cooperative_shutdown_contract(&self.engine)?;
        }
        control.checkpoint()?;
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
                let assets = PreviewAssets::from_verified_authored_settings(
                    &output, &binding, &expected_physics, &digest, mode)
                    .map_err(|e| format!("Authored receipt/settings: {e:?}"))?;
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
    fn playback_shutdown_contract_requires_exact_bounded_declaration() {
        let directory = RunDirectory::create().unwrap();
        let root = &directory.0;
        let path = root.join("docs/contracts/physics-debug-preview-shutdown-v1.md");
        assert!(require_cooperative_shutdown_contract(root).is_err());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"old contract").unwrap();
        assert!(require_cooperative_shutdown_contract(root).is_err());
        fs::write(&path, vec![b'x'; SHUTDOWN_CONTRACT_LIMIT as usize + 1]).unwrap();
        assert!(require_cooperative_shutdown_contract(root).is_err());
        fs::write(&path, SHUTDOWN_CONTRACT).unwrap();
        assert!(require_cooperative_shutdown_contract(root).is_ok());
        fs::write(&path, SHUTDOWN_CONTRACT.replace("\r\n", "\n").replace("\n", "\r\n")).unwrap();
        assert!(require_cooperative_shutdown_contract(root).is_ok());
    }

    #[test]
    fn playback_rejects_incompatible_engine_before_stage() {
        let directory = RunDirectory::create().unwrap();
        let root = directory.0.canonicalize().unwrap();
        let node = root.join("node");
        let browser = root.join("browser");
        let stage = root.join("scripts/physics/debug-preview/stage.mjs");
        fs::create_dir_all(stage.parent().unwrap()).unwrap();
        for file in [&node, &browser, &stage] { fs::write(file, []).unwrap(); }
        let request = TrustedAuthoredPreviewBuild::new(node, root.clone(), browser,
            PreviewBrowserMode::Headless).unwrap().with_playback();
        let snapshot = super::super::physics_debug_authored_binding::test_snapshot();
        let error = match request.prepare(&root, &snapshot, &BuildControl::default()) {
            Ok(_) => panic!("Incompatible Engine admitted"),
            Err(error) => error,
        };
        assert_eq!(error, "Playback requires a compatible Engine cooperative shutdown contract");
        assert!(!root.join("build").exists());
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

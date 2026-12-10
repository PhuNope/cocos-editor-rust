//! Explicit trusted compiled preview launch description. No shell, PATH
//! discovery, persisted commands or scene identity claim. Caller must trust
//! the Engine checkout, executables and completed stable staged output.
use std::{fs, io, path::{Path, PathBuf}, process::Command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewBrowserMode { Windowed, Headless }

impl PreviewBrowserMode {
    fn flag(self) -> &'static str {
        match self { Self::Windowed => "--windowed", Self::Headless => "--headless" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewLaunchPath { Node, EngineRoot, Browser, CompiledOutput, HostScript }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewLaunchError {
    RelativePath(PreviewLaunchPath),
    WrongFileKind(PreviewLaunchPath),
    Io(PreviewLaunchPath, io::ErrorKind),
}

pub struct TrustedCompiledPreview {
    node: PathBuf,
    engine: PathBuf,
    browser: PathBuf,
    output: PathBuf,
    mode: PreviewBrowserMode,
    #[cfg(test)]
    ci_no_sandbox: bool,
}

impl TrustedCompiledPreview {
    /// Lexical validation only, suitable for the UI thread. No stat calls.
    pub fn new(node: PathBuf, engine: PathBuf, browser: PathBuf, output: PathBuf,
        mode: PreviewBrowserMode) -> Result<Self, PreviewLaunchError>
    {
        for (kind, path) in [(PreviewLaunchPath::Node, &node),
            (PreviewLaunchPath::EngineRoot, &engine), (PreviewLaunchPath::Browser, &browser),
            (PreviewLaunchPath::CompiledOutput, &output)] {
            if !path.is_absolute() { return Err(PreviewLaunchError::RelativePath(kind)); }
        }
        Ok(Self { node, engine, browser, output, mode,
            #[cfg(test)] ci_no_sandbox: false,
        })
    }

    /// Explicit qualification-only override, absent from production builds.
    /// Never inherit it from the environment on a normal launch.
    #[cfg(test)]
    pub(super) fn with_ci_no_sandbox(mut self) -> Self {
        self.ci_no_sandbox = true;
        self
    }

    /// Worker-only filesystem validation; a trusted caller supplies stable
    /// files (not a sandbox, integrity verifier or TOCTOU boundary).
    pub(super) fn into_command(self) -> Result<(Command, PathBuf), PreviewLaunchError> {
        let host = self.engine.join("scripts/physics/physics-debug-chromium-host.cjs");
        for (kind, path, directory) in [
            (PreviewLaunchPath::Node, self.node.as_path(), false),
            (PreviewLaunchPath::EngineRoot, self.engine.as_path(), true),
            (PreviewLaunchPath::Browser, self.browser.as_path(), false),
            (PreviewLaunchPath::CompiledOutput, self.output.as_path(), true),
            (PreviewLaunchPath::HostScript, host.as_path(), false),
        ] {
            validate_kind(path, kind, directory)?;
        }
        let mut command = Command::new(self.node);
        command.arg(host).arg(self.browser).arg(self.mode.flag()).current_dir(self.engine);
        // Production opt-in seam must not accidentally inherit the CI
        // sandbox override or Node preload flags from its environment.
        command.env_remove("COCOS_CHROMIUM_NO_SANDBOX").env_remove("NODE_OPTIONS").env_remove("NODE_PATH");
        #[cfg(test)]
        if self.ci_no_sandbox { command.env("COCOS_CHROMIUM_NO_SANDBOX", "1"); }
        Ok((command, self.output))
    }
}

fn validate_kind(path: &Path, kind: PreviewLaunchPath, directory: bool) -> Result<(), PreviewLaunchError> {
    let metadata = fs::metadata(path).map_err(|e| PreviewLaunchError::Io(kind, e.kind()))?;
    if if directory { metadata.is_dir() } else { metadata.is_file() } {
        Ok(())
    } else { Err(PreviewLaunchError::WrongFileKind(kind)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    use std::ffi::OsStr;

    #[test]
    fn rejects_relative_paths_without_touching_filesystem() {
        let absolute = std::env::temp_dir().canonicalize().unwrap();
        let result = TrustedCompiledPreview::new(PathBuf::from("node"), absolute.clone(),
            absolute.clone(), absolute, PreviewBrowserMode::Windowed);
        assert!(matches!(result, Err(PreviewLaunchError::RelativePath(PreviewLaunchPath::Node))));
    }

    #[test]
    fn fixed_cli_arguments_preserve_paths_with_spaces_and_remove_ci_override() {
        let root = RunDirectory::create().unwrap();
        let root_path = root.0.canonicalize().unwrap();
        let engine = root_path.join("engine checkout");
        let host = engine.join("scripts/physics/physics-debug-chromium-host.cjs");
        let node = root_path.join("node executable");
        let browser = root_path.join("browser executable");
        let output = root_path.join("compiled output");
        fs::create_dir_all(host.parent().unwrap()).unwrap();
        fs::create_dir(&output).unwrap();
        for file in [&node, &browser, &host] { fs::write(file, []).unwrap(); }
        let request = TrustedCompiledPreview::new(node.clone(), engine.clone(), browser.clone(),
            output.clone(), PreviewBrowserMode::Windowed).unwrap();
        let (command, staged) = request.into_command().unwrap();
        assert_eq!(command.get_program(), node.as_os_str());
        assert_eq!(command.get_current_dir(), Some(engine.as_path()));
        assert_eq!(command.get_args().collect::<Vec<_>>(),
            vec![host.as_os_str(), browser.as_os_str(), OsStr::new("--windowed")]);
        assert_eq!(staged, output);
        for name in ["COCOS_CHROMIUM_NO_SANDBOX", "NODE_OPTIONS", "NODE_PATH"] {
            assert!(command.get_envs().any(|(key, value)| key == OsStr::new(name) && value.is_none()));
        }
        let request = TrustedCompiledPreview::new(node, engine, browser, output,
            PreviewBrowserMode::Headless).unwrap();
        let (command, _) = request.with_ci_no_sandbox().into_command().unwrap();
        assert_eq!(command.get_args().last(), Some(OsStr::new("--headless")));
        assert!(command.get_envs().any(|(key, value)| key == OsStr::new("COCOS_CHROMIUM_NO_SANDBOX") && value == Some(OsStr::new("1"))));
        assert!(command.get_envs().any(|(key, value)| key == OsStr::new("NODE_OPTIONS") && value.is_none()));
    }

    #[test]
    fn missing_or_wrong_kind_paths_fail_closed() {
        let root = RunDirectory::create().unwrap();
        let dir = root.0.canonicalize().unwrap();
        let request = TrustedCompiledPreview::new(dir.clone(), dir.clone(), dir.clone(), dir.clone(),
            PreviewBrowserMode::Headless).unwrap();
        assert!(matches!(request.into_command(), Err(PreviewLaunchError::WrongFileKind(PreviewLaunchPath::Node))));
        let request = TrustedCompiledPreview::new(dir.join("missing"), dir.clone(), dir.clone(), dir,
            PreviewBrowserMode::Headless).unwrap();
        assert!(matches!(request.into_command(), Err(PreviewLaunchError::Io(PreviewLaunchPath::Node, io::ErrorKind::NotFound))));
    }
}

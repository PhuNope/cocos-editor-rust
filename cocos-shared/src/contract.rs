//! The contract between the Dashboard and the editor. They are separate programs (and separate
//! repositories) and only meet here:
//!
//! - The Dashboard starts the editor as `<editor> --project <folder> --engine <folder> --from-dashboard`
//!   ([`EditorArgs`]). The editor started without `--project` starts the Dashboard instead.
//! - Both keep per-user files in [`config_dir`] (`dashboard.json` is the Dashboard's).
//! - Each finds the other with [`locate_program`]: beside itself first, then in a sibling
//!   checkout (`<parent>/<repo>/target/{release,debug}/<program>`).
//!
//! Change these only together with both programs.

use std::path::{Path, PathBuf};

pub const FLAG_PROJECT: &str = "--project";
pub const FLAG_ENGINE: &str = "--engine";
pub const FLAG_FROM_DASHBOARD: &str = "--from-dashboard";

/// Program and repository folder names.
pub const EDITOR_PROGRAM: &str = "cocos_editor_rs";
pub const EDITOR_REPO: &str = "app";
pub const DASHBOARD_PROGRAM: &str = "dashboard";
pub const DASHBOARD_REPO: &str = "dashboard";

/// What the Dashboard passes to the editor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorArgs {
    pub project: Option<PathBuf>,
    pub engine: Option<PathBuf>,
    pub from_dashboard: bool,
}

impl EditorArgs {
    /// Read them from a command line (other flags are ignored).
    pub fn parse(args: &[String]) -> Self {
        let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(PathBuf::from);
        Self { project: value(FLAG_PROJECT), engine: value(FLAG_ENGINE), from_dashboard: args.iter().any(|a| a == FLAG_FROM_DASHBOARD) }
    }

    /// The command-line arguments for these values.
    pub fn to_args(&self) -> Vec<std::ffi::OsString> {
        let mut out = Vec::new();
        if let Some(p) = &self.project {
            out.push(FLAG_PROJECT.into());
            out.push(p.into());
        }
        if let Some(e) = &self.engine {
            out.push(FLAG_ENGINE.into());
            out.push(e.into());
        }
        if self.from_dashboard {
            out.push(FLAG_FROM_DASHBOARD.into());
        }
        out
    }
}

/// `program.exe` on Windows, `program` elsewhere.
pub fn exe_name(program: &str) -> String {
    if cfg!(windows) { format!("{program}.exe") } else { program.to_owned() }
}

/// Per-user settings folder shared by both programs: `%APPDATA%/cocos-editor-rs` (or
/// `~/.config/cocos-editor-rs`).
pub fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_default()
        .join("cocos-editor-rs")
}

/// Where another program could be, best first: beside `from` (an executable path), then in a
/// sibling checkout of `repo` next to any folder above `from`
/// (`<ancestor>/<repo>/target/release/<exe>`, then `debug`).
pub fn program_candidates(from: &Path, program: &str, repo: &str) -> Vec<PathBuf> {
    let exe = exe_name(program);
    let mut out = Vec::new();
    if let Some(dir) = from.parent() {
        out.push(dir.join(&exe));
    }
    for a in from.ancestors().skip(1).take(6) {
        for profile in ["release", "debug"] {
            out.push(a.join(repo).join("target").join(profile).join(&exe));
        }
    }
    out
}

/// The first existing candidate from the running program (see [`program_candidates`]).
pub fn locate_program(program: &str, repo: &str) -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    program_candidates(&me, program, repo).into_iter().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_roundtrip() {
        let a = EditorArgs { project: Some("D:/p".into()), engine: Some("D:/e".into()), from_dashboard: true };
        let line: Vec<String> = std::iter::once("editor".to_owned()).chain(a.to_args().into_iter().map(|s| s.to_string_lossy().into_owned())).collect();
        assert_eq!(EditorArgs::parse(&line), a);
    }

    #[test]
    fn sibling_checkouts_are_candidates() {
        let c = program_candidates(Path::new("/w/dashboard/target/debug/dashboard"), "cocos_editor_rs", "app");
        assert_eq!(c[0], Path::new("/w/dashboard/target/debug").join(exe_name("cocos_editor_rs")));
        assert!(c.contains(&Path::new("/w/app/target/release").join(exe_name("cocos_editor_rs"))));
    }
}

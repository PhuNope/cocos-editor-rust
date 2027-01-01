//! Shared resource ownership for trusted compiler subprocesses.
use std::{
    fs::{self, File, OpenOptions}, io::Read, path::{Path, PathBuf},
    process::{Child, ExitStatus},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use crate::application::build::BuildControl;

const MAX_DIAGNOSTIC_BYTES: u64 = 16 * 1024;
static NEXT_RUN: AtomicU64 = AtomicU64::new(0);

pub(super) struct ProjectLock(PathBuf);
impl ProjectLock {
    pub(super) fn acquire(path: PathBuf) -> Result<Self, String> {
        OpenOptions::new().write(true).create_new(true).open(&path)
            .map_err(|e| format!("Semantic generation lock {}: {e}", path.display()))?;
        Ok(Self(path))
    }
}
impl Drop for ProjectLock {
    fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
}

pub(super) struct RunDirectory(pub(super) PathBuf);
impl RunDirectory {
    pub(super) fn create() -> Result<Self, String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
        let path = std::env::temp_dir().join(format!(
            "cocos-semantic-{}-{now}-{}", std::process::id(), NEXT_RUN.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&path).map_err(|e| format!("Create semantic staging directory: {e}"))?;
        Ok(Self(path))
    }
}
impl Drop for RunDirectory {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

/// Node ESM normalizes its module URL to an ordinary Windows path, while
/// Rust canonicalize returns a verbatim path. Preserve the validated target
/// but avoid silently skipping a CLI guarded by argv[1] == import.meta.url.
pub(super) fn node_entry_path(path: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)] {
        if let Some(s) = path.to_str() {
            let ordinary = if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
                Some(PathBuf::from(format!(r"\\{unc}")))
            } else {
                s.strip_prefix(r"\\?\").map(PathBuf::from)
            };
            if let Some(ordinary) = ordinary {
                if ordinary.canonicalize().map_err(|e| e.to_string())? != path {
                    return Err("Node entry path identity changed".into());
                }
                return Ok(ordinary);
            }
        }
    }
    Ok(path.to_path_buf())
}

pub(super) fn diagnostics(path: &Path) -> String {
    let mut bytes = Vec::new();
    if File::open(path).and_then(|f| f.take(MAX_DIAGNOSTIC_BYTES + 1).read_to_end(&mut bytes)).is_err() {
        return String::new();
    }
    let truncated = bytes.len() as u64 > MAX_DIAGNOSTIC_BYTES;
    bytes.truncate(MAX_DIAGNOSTIC_BYTES as usize);
    let mut message = String::from_utf8_lossy(&bytes).into_owned();
    if truncated { message.push_str("\n[diagnostic truncated]"); }
    message
}

/// Stop and reap the owned direct child before dropping the project lock and
/// staging directory. If kill races with normal exit, try_wait may reap it.
fn stop_child(child: &mut std::process::Child, reason: &str) -> String {
    match child.kill() {
        Ok(()) => match child.wait() {
            Ok(_) => reason.to_owned(),
            Err(e) => format!("{reason}; failed to reap host compiler: {e}"),
        },
        Err(kill_error) => match child.try_wait() {
            Ok(Some(_)) => reason.to_owned(),
            _ => format!("{reason}; failed to stop host compiler: {kill_error}"),
        },
    }
}

/// Poll an owned child and attempt to stop/reap it before returning on error.
pub(super) fn wait_controlled(child: &mut Child, control: Option<&BuildControl>, timeout: Duration, label: &str) -> Result<ExitStatus, String> {
    wait_controlled_checked(child, control, timeout, label, || Ok(()))
}

/// Optional resource checks run on every poll and after normal exit. File
/// length checks are sampled limits, not a hard disk quota.
pub(super) fn wait_controlled_checked(child: &mut Child, control: Option<&BuildControl>, timeout: Duration,
    label: &str, check: impl Fn() -> Result<(), String>) -> Result<ExitStatus, String> {
    let start = Instant::now();
    loop {
        if let Err(reason) = check() { return Err(stop_child(child, &reason)); }
        match child.try_wait() {
            Ok(Some(status)) => { check()?; return Ok(status); },
            Ok(None) => {
                let reason = if control.is_some_and(BuildControl::is_cancelled) {
                    Some("Build cancelled".to_owned())
                } else if start.elapsed() >= timeout {
                    Some(format!("{label} timed out"))
                } else { None };
                if let Some(reason) = reason { return Err(stop_child(child, &reason)); }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(stop_child(child, &format!("Wait for {label}: {e}"))),
        }
    }
}

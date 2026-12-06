//! Machine-local trust anchor for the most recent successful shader batch
//! publication. Never recover a receipt from project settings or build output.
use std::{
    fs::{self, OpenOptions}, io::{ErrorKind, Write}, path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use serde::{Deserialize, Serialize};
use crate::application::semantic_generation::valid_fingerprint;
use super::{shader_discovery::digest, web_compilation::read_plain};

const MAX_RECEIPT: u64 = 4096;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    version: u32,
    project_key: String,
    index_sha256: String,
}

pub(super) struct ReceiptStore {
    project: PathBuf,
    base: PathBuf,
    prefix: Vec<String>,
    project_key: String,
}

fn plain_directory(path: &Path) -> Result<(), String> {
    if !fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Expected plain shader receipt directory".into());
    }
    Ok(())
}

impl ReceiptStore {
    pub(super) fn machine(project: &Path) -> Result<Self, String> {
        // Same user configuration convention as FsSettingsStore, deliberately
        // without its project-local fallback. Environment is host-owned.
        if let Some(base) = std::env::var_os("APPDATA") {
            Self::new(project, &PathBuf::from(base), &[])
        } else if let Some(home) = std::env::var_os("HOME") {
            Self::new(project, &PathBuf::from(home), &[".config"])
        } else {
            Err("No machine-local shader receipt directory configured".into())
        }
    }

    pub(super) fn new(project: &Path, base: &Path, prefix: &[&str]) -> Result<Self, String> {
        if !base.is_absolute() { return Err("Expected absolute user configuration directory".into()); }
        let project = fs::canonicalize(project).map_err(|e| e.to_string())?;
        let base = fs::canonicalize(base).map_err(|e| e.to_string())?;
        plain_directory(&project)?;
        plain_directory(&base)?;
        if base.starts_with(&project) {
            return Err("Shader receipt directory must be outside the project".into());
        }
        let project_key = digest(project.to_str().ok_or("Non-UTF-8 canonical project path")?.as_bytes());
        if prefix.iter().any(|p| *p != ".config") {
            return Err("Unsupported user configuration prefix".into());
        }
        let prefix = prefix.iter().chain(["cocos-editor-rs", "shader-receipts-v1"].iter())
            .map(|s| (*s).to_owned()).collect();
        Ok(Self { project, base, prefix, project_key })
    }

    /// Read does not create directories. Existing symlinks/non-directories
    /// are rejected; host configuration and OS user account are trusted.
    fn file(&self, create: bool) -> Result<Option<PathBuf>, String> {
        let mut dir = self.base.clone();
        for component in &self.prefix {
            dir.push(component);
            if dir.starts_with(&self.project) {
                return Err("Shader receipt directory must be outside the project".into());
            }
            match fs::symlink_metadata(&dir) {
                Ok(m) if m.file_type().is_dir() => {}
                Ok(_) => return Err("Expected plain shader receipt directory".into()),
                Err(e) if e.kind() == ErrorKind::NotFound && !create => return Ok(None),
                Err(e) if e.kind() == ErrorKind::NotFound => {
                    match fs::create_dir(&dir) {
                        Ok(()) => {}
                        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                        Err(e) => return Err(e.to_string()),
                    }
                    plain_directory(&dir)?;
                }
                Err(e) => return Err(e.to_string()),
            }
            let actual = fs::canonicalize(&dir).map_err(|e| e.to_string())?;
            if actual.starts_with(&self.project) {
                return Err("Shader receipt directory resolves inside the project".into());
            }
            dir = actual;
        }
        if self.project.starts_with(&dir) {
            return Err("Project cannot be inside the shader receipt directory".into());
        }
        Ok(Some(dir.join(format!("{}.json", self.project_key))))
    }

    pub(super) fn load(&self) -> Result<Option<String>, String> {
        let Some(file) = self.file(false)? else { return Ok(None); };
        match fs::symlink_metadata(&file) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
            Ok(m) if !m.file_type().is_file() => return Err("Expected plain shader receipt file".into()),
            Ok(_) => {}
        }
        let receipt: Receipt = serde_json::from_slice(&read_plain(&file, MAX_RECEIPT)?)
            .map_err(|e| format!("Invalid shader receipt: {e}"))?;
        if receipt.version != 1 || receipt.project_key != self.project_key
            || !valid_fingerprint(&receipt.index_sha256) {
            return Err("Shader receipt version, project or digest mismatch".into());
        }
        Ok(Some(receipt.index_sha256))
    }

    /// Only call with the digest returned by a successful staged publication.
    /// Replace a previous plain receipt atomically; never delete it first.
    pub(super) fn save(&self, index_sha256: &str) -> Result<(), String> {
        if !valid_fingerprint(index_sha256) { return Err("Invalid published index digest".into()); }
        let file = self.file(true)?.ok_or("Missing shader receipt directory")?;
        match fs::symlink_metadata(&file) {
            Ok(m) if !m.file_type().is_file() => return Err("Expected plain shader receipt file".into()),
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
        let bytes = serde_json::to_vec(&Receipt {
            version: 1, project_key: self.project_key.clone(), index_sha256: index_sha256.into(),
        }).map_err(|e| e.to_string())?;
        let temp = file.with_file_name(format!(".{}.{}-{}.tmp", self.project_key,
            std::process::id(), NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut output = options.open(&temp).map_err(|e| e.to_string())?;
        let cleanup = TempFile(temp);
        output.write_all(&bytes).and_then(|_| output.sync_all()).map_err(|e| e.to_string())?;
        drop(output);
        // Unique temp files isolate concurrent cooperating writers. Last
        // writer wins; a stale receipt is rejected by the output verifier.
        fs::rename(&cleanup.0, &file).map_err(|e| format!("Cannot replace shader receipt: {e}"))?;
        Ok(())
    }
}
struct TempFile(PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;

    #[test]
    fn receipt_survives_reopen_and_is_bound_to_canonical_project() {
        let run = RunDirectory::create().unwrap();
        let user = run.0.join("user");
        let a = run.0.join("project-a");
        let b = run.0.join("project-b");
        for p in [&user, &a, &b] { fs::create_dir(p).unwrap(); }
        let first = ReceiptStore::new(&a, &user, &[".config"]).unwrap();
        assert_eq!(first.load().unwrap(), None);
        assert!(!user.join(".config").exists());
        first.save(&"a".repeat(64)).unwrap();
        let reopened = ReceiptStore::new(&a.join("."), &user, &[".config"]).unwrap();
        assert_eq!(reopened.load().unwrap(), Some("a".repeat(64)));
        let other = ReceiptStore::new(&b, &user, &[".config"]).unwrap();
        assert_eq!(other.load().unwrap(), None);
        reopened.save(&"b".repeat(64)).unwrap();
        assert!(reopened.save("bad").is_err());
        assert_eq!(first.load().unwrap(), Some("b".repeat(64)));
        let source = first.file(false).unwrap().unwrap();
        let dest = other.file(false).unwrap().unwrap();
        fs::copy(source, dest).unwrap();
        assert!(other.load().is_err());
    }

    #[test]
    fn corrupt_or_project_local_receipt_cannot_be_used() {
        let run = RunDirectory::create().unwrap();
        let user = run.0.join("user");
        let project = run.0.join("project");
        fs::create_dir(&user).unwrap();
        fs::create_dir(&project).unwrap();
        assert!(ReceiptStore::new(&project, &project, &[]).is_err());
        let store = ReceiptStore::new(&project, &user, &[]).unwrap();
        store.save(&"c".repeat(64)).unwrap();
        let file = store.file(false).unwrap().unwrap();
        fs::write(&file, vec![b'x'; MAX_RECEIPT as usize + 1]).unwrap();
        assert!(store.load().is_err());
        store.save(&"d".repeat(64)).unwrap(); // successful full build can repair a plain receipt
        assert_eq!(store.load().unwrap(), Some("d".repeat(64)));
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        assert!(store.load().is_err());
        assert!(store.save(&"e".repeat(64)).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn receipt_directory_and_file_symlinks_are_rejected() {
        use std::os::unix::fs::symlink;
        let run = RunDirectory::create().unwrap();
        let user = run.0.join("user");
        let project = run.0.join("project");
        fs::create_dir(&user).unwrap();
        fs::create_dir(&project).unwrap();
        symlink(&project, user.join("cocos-editor-rs")).unwrap();
        let store = ReceiptStore::new(&project, &user, &[]).unwrap();
        assert!(store.load().is_err());
        assert!(store.save(&"a".repeat(64)).is_err());
        fs::remove_file(user.join("cocos-editor-rs")).unwrap();
        store.save(&"a".repeat(64)).unwrap();
        let file = store.file(false).unwrap().unwrap();
        let foreign = project.join("foreign");
        fs::write(&foreign, b"untouched").unwrap();
        fs::remove_file(&file).unwrap();
        symlink(&foreign, &file).unwrap();
        assert!(store.load().is_err());
        assert!(store.save(&"b".repeat(64)).is_err());
        assert_eq!(fs::read(foreign).unwrap(), b"untouched");
    }
}

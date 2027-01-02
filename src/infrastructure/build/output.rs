//! Same-filesystem staging and rollback for a single published build directory.
//! A directory lock serializes cooperating writers. A crash leaves the lock in
//! place deliberately: never automatically delete a possibly recoverable backup.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) struct StagedOutput {
    destination: PathBuf,
    lock: PathBuf,
    stage: PathBuf,
    backup: PathBuf,
    preserve: bool,
}

fn directory_exists(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_dir() => Ok(true),
        Ok(_) => Err(format!("Build path is not a plain directory: {}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

impl StagedOutput {
    pub(super) fn begin(destination: &Path) -> Result<Self, String> {
        let parent = destination.parent().ok_or("Build output has no parent")?;
        let name = destination.file_name().and_then(|n| n.to_str()).ok_or("Invalid output name")?;
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        directory_exists(parent)?;
        let lock = parent.join(format!(".{name}.publish"));
        fs::create_dir(&lock).map_err(|e| format!(
            "Cannot acquire build output lock {}: {e}. If it is stale, inspect stage and previous before recovery.",
            lock.display()
        ))?;
        let transaction = Self {
            destination: destination.to_path_buf(),
            stage: lock.join("stage"),
            backup: lock.join("previous"),
            lock,
            preserve: false,
        };
        directory_exists(destination)?;
        fs::create_dir(&transaction.stage).map_err(|e| format!("{}: {e}", transaction.stage.display()))?;
        Ok(transaction)
    }

    pub(super) fn stage(&self) -> &Path {
        &self.stage
    }

    pub(super) fn publish(self) -> Result<(), String> { self.publish_checked(|_| Ok(())) }

    pub(super) fn publish_checked(mut self, verify: impl FnOnce(&Path)->Result<(),String>) -> Result<(), String> {
        let had_previous = directory_exists(&self.destination)?;
        if had_previous {
            fs::rename(&self.destination, &self.backup)
                .map_err(|e| format!("Cannot move previous build {}: {e}", self.destination.display()))?;
            // From this point, an unexpected failure must never delete the backup.
            self.preserve = true;
        }
        if let Err(error) = fs::rename(&self.stage, &self.destination) {
            if had_previous {
                if let Err(rollback) = fs::rename(&self.backup, &self.destination) {
                    return Err(format!(
                        "Build publication failed: {error}; rollback failed: {rollback}. Previous output preserved at {}",
                        self.backup.display()
                    ));
                }
                self.preserve = false;
            }
            return Err(format!("Build publication failed for {}: {error}", self.destination.display()));
        }
        // Verify after promotion while previous verified output still exists.
        if let Err(error)=verify(&self.destination){
            self.preserve=true;
            fs::rename(&self.destination,&self.stage).map_err(|e|format!("Publication verification failed: {error}; new output preserved, previous at {}: {e}",self.backup.display()))?;
            if had_previous{fs::rename(&self.backup,&self.destination).map_err(|e|format!("Publication verification failed: {error}; previous retained at {}: {e}",self.backup.display()))?;}
            self.preserve=false;
            return Err(error);
        }
        // New output is visible. Any remaining backup is now safe to clean.
        self.preserve = false;
        Ok(())
    }
}

impl Drop for StagedOutput {
    fn drop(&mut self) {
        if !self.preserve {
            // Best effort, including during unwinding. On cleanup failure a
            // remaining lock blocks the next build rather than stealing it.
            let _ = fs::remove_dir_all(&self.lock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "cocos-output-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Root {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn stages_are_exclusive_and_drop_without_publishing() {
        let root = Root::new();
        let dest = root.0.join("web");
        let first = StagedOutput::begin(&dest).unwrap();
        assert!(StagedOutput::begin(&dest).is_err());
        assert!(!dest.exists());
        drop(first);
        assert!(StagedOutput::begin(&dest).is_ok());
    }

    #[test]
    fn failed_stage_rename_restores_previous_directory() {
        let root = Root::new();
        let dest = root.0.join("web");
        fs::create_dir(&dest).unwrap();
        fs::write(dest.join("keep"), "old").unwrap();
        let transaction = StagedOutput::begin(&dest).unwrap();
        fs::remove_dir(transaction.stage()).unwrap();
        assert!(transaction.publish().is_err());
        assert_eq!(fs::read_to_string(dest.join("keep")).unwrap(), "old");
        assert!(!root.0.join(".web.publish").exists());
    }

    #[test]
    fn ab5_failed_final_verification_rolls_back_previous(){
        let root=Root::new();let dest=root.0.join("packed");fs::create_dir(&dest).unwrap();fs::write(dest.join("old"),"previous").unwrap();
        let tx=StagedOutput::begin(&dest).unwrap();fs::write(tx.stage().join("new"),"candidate").unwrap();
        assert!(tx.publish_checked(|p|{assert!(p.join("new").is_file());Err("failed digest".into())}).is_err());
        assert_eq!(fs::read_to_string(dest.join("old")).unwrap(),"previous");assert!(!dest.join("new").exists());assert!(!root.0.join(".packed.publish").exists());
    }

    #[test]
    fn refuses_existing_non_directory_and_does_not_steal_stale_lock() {
        let root = Root::new();
        let dest = root.0.join("web");
        fs::write(&dest, "user data").unwrap();
        assert!(StagedOutput::begin(&dest).is_err());
        assert_eq!(fs::read_to_string(&dest).unwrap(), "user data");
        fs::remove_file(&dest).unwrap();
        let lock = root.0.join(".web.publish");
        fs::create_dir(&lock).unwrap();
        fs::write(lock.join("sentinel"), "recovery").unwrap();
        assert!(StagedOutput::begin(&dest).is_err());
        assert_eq!(fs::read_to_string(lock.join("sentinel")).unwrap(), "recovery");
    }
}

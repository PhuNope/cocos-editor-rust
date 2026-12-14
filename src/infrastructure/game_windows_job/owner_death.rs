//! Windows-only qualification. An outer Job observes the entire subtree.
//! Only the Rust worker owns the inner Job that contains the runtime.
use super::tests::{LEAF, launch_fixture, wait_members};
use super::{DEADLINE, TICK, WindowsGameJob, remove_private_temp};
use std::{
    env, ffi::OsStr, fs, io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const OWNER_DEATH_EXIT: u32 = 0x43574f44;
const KERNEL_OWNER: &str = "infrastructure::game_windows_job::owner_death::nested_job_owner_fixture";
const CAMERA_OWNER: &str = "infrastructure::game_runtime_stage::tests::windows_camera_owner_fixture";

/// Only a child with the observer's fresh, isolated temp layout can signal.
pub(in crate::infrastructure) struct OwnerSignal(PathBuf);

impl OwnerSignal {
    pub(in crate::infrastructure) fn from_fixture() -> Self {
        let temporary = PathBuf::from(env::var_os("TMPDIR").expect("Missing observer temp root"));
        assert!(temporary.is_absolute() && temporary.ends_with("tmp"));
        assert_eq!(env::temp_dir().canonicalize().unwrap(), temporary.canonicalize().unwrap());
        let control = temporary.parent().unwrap().join("control");
        for dir in [&control, &temporary] {
            assert!(fs::symlink_metadata(dir).unwrap().file_type().is_dir());
            assert!(fs::read_dir(dir).unwrap().next().is_none());
        }
        Self(control.join("owner-ready"))
    }

    pub(in crate::infrastructure) fn publish(self) {
        fs::File::create_new(self.0).unwrap();
    }
}

fn wait_for_ready(observer: &WindowsGameJob, marker: &Path, timeout: Duration) {
    let start = Instant::now();
    loop {
        if let Some(exit) = observer.try_wait().unwrap() {
            panic!("Rust owner exited before readiness: {exit}");
        }
        match fs::symlink_metadata(marker) {
            Ok(info) => {
                assert!(info.file_type().is_file() && info.len() == 0, "Invalid owner readiness");
                return;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => panic!("Cannot inspect owner readiness: {error}"),
        }
        assert!(start.elapsed() < timeout, "Rust owner readiness deadline");
        thread::sleep(TICK);
    }
}

fn observe_owner_death(fixture: &str, members: u32, timeout: Duration) {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).unwrap();
    let root = env::temp_dir().join(format!("cw-{:032x}", u128::from_ne_bytes(random)));
    let control = root.join("control");
    let temporary = root.join("tmp");
    for dir in [&root, &control, &temporary] {
        fs::create_dir(dir).unwrap();
    }

    let mut observer = WindowsGameJob::create().unwrap();
    let args = [OsStr::new("--ignored"), OsStr::new("--exact"), OsStr::new(fixture)];
    // No inherited handles. The observer never opens the inner Job.
    observer.launch_inner(&env::current_exe().unwrap(), &args, None,
        Some((&env::current_dir().unwrap(), &temporary))).unwrap();
    wait_for_ready(&observer, &control.join("owner-ready"), timeout);

    let mut sibling = WindowsGameJob::create().unwrap();
    launch_fixture(&mut sibling, LEAF);
    wait_members(&sibling, 1);
    assert!(observer.active_processes().unwrap() >= members, "Missing nested Job members");
    observer.inject_direct_exit(OWNER_DEATH_EXIT).unwrap();
    let start = Instant::now();
    loop {
        if let Some(exit) = observer.try_wait().unwrap() {
            assert_eq!(exit.code(), Some(OWNER_DEATH_EXIT as i32));
            if observer.active_processes().unwrap() == 0 { break; }
        }
        assert!(start.elapsed() < DEADLINE, "Rust owner or nested Job still active");
        thread::sleep(TICK);
    }

    // Never use TerminateJobObject or last-close on the observer as proof.
    // Release its handles only after independently witnessing zero members.
    drop(observer);
    remove_private_temp(&root).unwrap();
    assert!(sibling.try_wait().unwrap().is_none());
    assert!(sibling.active_processes().unwrap() >= 1);
    sibling.close().unwrap();
}

#[test]
#[ignore = "internal Rust owner fixture for the nested Windows Job test"]
fn nested_job_owner_fixture() {
    let ready = OwnerSignal::from_fixture();
    fs::write(env::temp_dir().join("inner.tmp"), b"owned").unwrap();
    let mut inner = WindowsGameJob::create().unwrap();
    launch_fixture(&mut inner, LEAF);
    wait_members(&inner, 1);
    ready.publish();
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(20), "Observer missed owner death");
        assert!(inner.try_wait().unwrap().is_none());
        thread::sleep(TICK);
    }
}

#[test]
fn actual_nested_job_drains_after_rust_owner_death() {
    observe_owner_death(KERNEL_OWNER, 2, DEADLINE);
}

#[test]
#[ignore = "requires actual trusted Engine, Node, Chromium and Windows nested Jobs"]
fn actual_camera_job_drains_after_rust_owner_death() {
    observe_owner_death(CAMERA_OWNER, 3, Duration::from_secs(400));
}

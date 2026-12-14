//! Qualification-only owner-held Linux cgroup v2 scope.
//! Trusted local subprocesses only; not a sandbox against same-user migration.
use std::{
    ffi::OsStr, fs::{self, DirBuilder, OpenOptions}, io::{Read, Write},
    os::unix::fs::DirBuilderExt, path::{Component, Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio}, thread,
    time::{Duration, Instant},
};

const MOUNT: &str = "/sys/fs/cgroup";
const JOIN_AND_EXEC: &str = r#"printf '%s\n' "$$" > "$1/cgroup.procs" || exit 125; shift; exec "$@""#;
const LIMIT: u64 = 1024 * 1024;
const TICK: Duration = Duration::from_millis(20);
const DEADLINE: Duration = Duration::from_secs(5);

fn read_control(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    fs::File::open(path).and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("Read scope control: {error}"))?;
    if bytes.len() as u64 > LIMIT { return Err("Scope control exceeds budget".into()); }
    String::from_utf8(bytes).map_err(|_| "Invalid scope control encoding".into())
}

fn write_kill(path: &Path) -> Result<(), String> {
    OpenOptions::new().write(true).open(path.join("cgroup.kill"))
        .and_then(|mut file| file.write_all(b"1"))
        .map_err(|error| format!("Kill owned scope: {error}"))
}

fn populated(events: &str) -> Result<bool, String> {
    let mut matches = events.lines().filter(|line| line.split_ascii_whitespace().next() == Some("populated"));
    let value = match matches.next() {
        Some("populated 0") => false,
        Some("populated 1") => true,
        _ => return Err("Invalid populated evidence".into()),
    };
    if matches.next().is_some() { return Err("Duplicate populated evidence".into()); }
    Ok(value)
}

fn group_relative(text: &str) -> Result<&Path, String> {
    let mut groups = text.lines().filter_map(|line| line.strip_prefix("0::"));
    let group = groups.next().ok_or("Unified cgroup v2 required")?;
    if groups.next().is_some() || !group.starts_with('/') { return Err("Invalid unified cgroup".into()); }
    let relative = Path::new(group).strip_prefix("/").map_err(|_| "Invalid cgroup path")?;
    if relative.as_os_str().is_empty() || !relative.components().all(|part| matches!(part, Component::Normal(_))) {
        return Err("Dedicated delegated group required".into());
    }
    Ok(relative)
}

fn unified_mount(text: &str) -> bool {
    // Refuse a subtree-mounted or non-cgroup filesystem. This adapter needs
    // the real unified hierarchy rooted at the standard Linux mount.
    let mut matches = text.lines().filter_map(|line| {
        let (left, right) = line.split_once(" - ")?;
        let fields: Vec<_> = left.split_ascii_whitespace().collect();
        (fields.get(4) == Some(&MOUNT)).then_some(
            fields.get(3) == Some(&"/") && right.split_ascii_whitespace().next() == Some("cgroup2")
        )
    });
    matches.next() == Some(true) && matches.next().is_none()
}

fn current_group() -> Result<PathBuf, String> {
    if !unified_mount(&read_control(Path::new("/proc/self/mountinfo"))?) {
        return Err("Standard unified cgroup2 mount required".into());
    }
    let group = read_control(Path::new("/proc/self/cgroup"))?;
    let mount = Path::new(MOUNT);
    let parent = mount.join(group_relative(&group)?).canonicalize()
        .map_err(|error| format!("Resolve delegated cgroup: {error}"))?;
    if parent == mount || !parent.starts_with(mount) || read_control(&parent.join("cgroup.type"))?.trim() != "domain" {
        return Err("Dedicated domain cgroup required".into());
    }
    Ok(parent)
}

fn scope_nonce() -> Result<u128, String> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| "Scope entropy unavailable")?;
    Ok(u128::from_ne_bytes(random))
}

fn private_temp_path(parent: &Path, nonce: u128) -> PathBuf {
    // Chromium creates a pathname Unix socket below TMPDIR. Keep the
    // full 128 bits while leaving room for the supervisor and socket.
    parent.join(format!("{nonce:032x}"))
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ScopeCleanup {
    pub(super) direct_child_exited: bool,
    pub(super) subtree_empty: bool,
    pub(super) scope_removed: bool,
    pub(super) temporary_root_removed: bool,
}

/// Owns the direct child, kernel subtree and private temp root. A failed
/// explicit close keeps the paths for retry; Drop is only best effort.
pub(super) struct LinuxGameScope {
    path: PathBuf,
    temporary_root: PathBuf,
    child: Option<Child>,
    launched: bool,
    scope_removed: bool,
    closed: bool,
}

impl LinuxGameScope {
    pub(super) fn create() -> Result<Self, String> {
        let parent = current_group()?;
        let nonce = scope_nonce()?;
        let path = parent.join(format!("cocos-qualification-{nonce}"));
        let temp_parent = std::env::temp_dir().canonicalize()
            .map_err(|error| format!("Resolve temporary root: {error}"))?;
        let temporary_root = private_temp_path(&temp_parent, nonce);
        fs::create_dir(&path).map_err(|error| format!("Create owned cgroup: {error}"))?;
        let prepare = (|| {
            if read_control(&path.join("cgroup.type"))?.trim() != "domain"
                || populated(&read_control(&path.join("cgroup.events"))?)? {
                return Err("Fresh empty domain cgroup required".into());
            }
            // Verify capability before launching anything.
            write_kill(&path)?;
            DirBuilder::new().mode(0o700).create(&temporary_root)
                .map_err(|error| format!("Create private scope temp root: {error}"))?;
            Ok::<(), String>(())
        })();
        if let Err(error) = prepare {
            return match fs::remove_dir(&path) {
                Ok(()) => Err(error),
                Err(cleanup) => Err(format!("{error}; remove unlaunched scope: {cleanup}")),
            };
        }
        Ok(Self { path, temporary_root, child: None, launched: false, scope_removed: false, closed: false })
    }

    pub(super) fn temporary_root(&self) -> &Path { &self.temporary_root }

    pub(super) fn launch(&mut self, executable: &Path, args: &[&OsStr]) -> Result<(), String> {
        self.launch_in(executable, args, None)
    }

    pub(super) fn launch_in(&mut self, executable: &Path, args: &[&OsStr], cwd: Option<&Path>) -> Result<(), String> {
        if self.launched || self.closed || self.scope_removed { return Err("Scope launch unavailable".into()); }
        if !executable.is_absolute() || !executable.is_file() { return Err("Absolute trusted executable required".into()); }
        self.launched = true;
        // Fixed wrapper admits itself before exec; all caller args are
        // positional. No caller-selected PID, shell code or cgroup path.
        let mut command = Command::new("/bin/sh");
        command.args(["-c", JOIN_AND_EXEC, "cocos-scope"])
            .arg(&self.path).arg(executable).args(args)
            .env("TMPDIR", &self.temporary_root).env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        if let Some(cwd) = cwd { command.current_dir(cwd); }
        let child = command.spawn().map_err(|error| format!("Launch owned runtime: {error}"))?;
        self.child = Some(child);
        Ok(())
    }

    pub(super) fn is_closed(&self) -> bool { self.closed }

    pub(super) fn child_mut(&mut self) -> Result<&mut Child, String> {
        self.child.as_mut().ok_or_else(|| "No owned child".into())
    }

    pub(super) fn has_additional_members(&self) -> Result<bool, String> {
        if self.closed || self.scope_removed { return Err("Scope observation unavailable".into()); }
        let child = self.child.as_ref().ok_or("No owned child")?;
        let direct = child.id().to_string();
        let data = read_control(&self.path.join("cgroup.procs"))?;
        let members: Vec<_> = data.split_ascii_whitespace().collect();
        if members.iter().any(|pid| pid.parse::<u32>().ok().is_none_or(|value| value == 0)) {
            return Err("Invalid scope membership".into());
        }
        Ok(members.contains(&direct.as_str()) && members.iter().any(|pid| *pid != direct.as_str()))
    }

    /// Explicit direct child termination, including the pre-admission race.
    /// No numeric PID is accepted. Reap before subtree kill.
    pub(super) fn terminate_host(&mut self) -> Result<ExitStatus, String> {
        let child = self.child_mut()?;
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? { return Ok(status); }
        if let Err(error) = child.kill() {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? { return Ok(status); }
            return Err(format!("Terminate owned runtime: {error}"));
        }
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? { return Ok(status); }
            if start.elapsed() >= DEADLINE { return Err("Owned runtime exit unconfirmed".into()); }
            thread::sleep(TICK);
        }
    }

    pub(super) fn close(&mut self) -> Result<ScopeCleanup, String> {
        if self.closed { return Err("Scope already closed".into()); }
        if !self.scope_removed {
            if self.child.is_some() { self.terminate_host()?; }
            // Direct child cannot migrate late after the reap boundary.
            write_kill(&self.path)?;
            let start = Instant::now();
            while populated(&read_control(&self.path.join("cgroup.events"))?)? {
                if start.elapsed() >= DEADLINE { return Err("Owned scope remains populated".into()); }
                thread::sleep(TICK);
            }
            fs::remove_dir(&self.path).map_err(|error| format!("Remove empty scope: {error}"))?;
            self.scope_removed = true;
        }
        match fs::remove_dir_all(&self.temporary_root) {
            Ok(()) => {},
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(error) => return Err(format!("Remove private scope temp root: {error}")),
        }
        self.closed = true;
        Ok(ScopeCleanup { direct_child_exited: true, subtree_empty: true,
            scope_removed: true, temporary_root_removed: true })
    }
}

impl Drop for LinuxGameScope {
    fn drop(&mut self) {
        if !self.closed { let _ = self.close(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn linux_private_temp_preserves_entropy_and_chromium_socket_budget() {
        use std::os::unix::net::SocketAddr;

        let parent = Path::new("/tmp/tmp.0123456789/tmp");
        let root = private_temp_path(parent, u128::MAX);
        assert_eq!(root, parent.join("ffffffffffffffffffffffffffffffff"));
        assert_eq!(private_temp_path(parent, 1), parent.join("00000000000000000000000000000001"));
        for socket in [".com.google.Chrome.ABC123/SingletonSocket",
                       ".org.chromium.Chromium.ABC123/SingletonSocket"] {
            let old = parent.join(format!("cocos-qualification-{}", u128::MAX));
            assert!(SocketAddr::from_pathname(old.join(socket)).is_err());
            assert!(SocketAddr::from_pathname(root.join(socket)).is_ok());
        }
    }

    #[test]
    fn linux_scope_requires_exact_unified_membership_and_populated_evidence() {
        assert_eq!(group_relative("0::/system.slice/fixture.service\n").unwrap(), Path::new("system.slice/fixture.service"));
        for value in ["", "0::/\n", "0::/../other\n", "0::relative\n", "0::/a\n0::/b\n"] {
            assert!(group_relative(value).is_err(), "{value}");
        }
        assert!(unified_mount("10 1 0:1 / /sys/fs/cgroup rw - cgroup2 cgroup rw\n"));
        assert!(!unified_mount("10 1 0:1 /subtree /sys/fs/cgroup rw - cgroup2 cgroup rw\n"));
        assert!(!unified_mount("10 1 0:1 / /sys/fs/cgroup rw - tmpfs tmpfs rw\n"));
        assert_eq!(populated("populated 0\nfrozen 0\n"), Ok(false));
        assert_eq!(populated("populated 1\nfrozen 0\n"), Ok(true));
        for value in ["", "populated 2", "populated 0\npopulated 1", "populated  0", "populated 0 extra"] {
            assert!(populated(value).is_err(), "{value}");
        }
    }

    #[test]
    #[ignore = "requires actual delegated Linux cgroup v2 and trusted Node"]
    fn actual_rust_outer_scope_cleans_node_host_death_and_preserves_sibling() {
        let node = PathBuf::from(std::env::var_os("COCOS_MANAGED_GAME_NODE").expect("trusted Node required"));
        let fixture = r#"const {spawn}=require('node:child_process');
const fs=require('node:fs'),path=require('node:path');
const child=spawn(process.execPath,['-e','setInterval(()=>{},1000)'],{detached:true,stdio:'ignore'});
child.once('spawn',()=>{child.unref();fs.writeFileSync(path.join(process.env.TMPDIR,'ready'),'',{flag:'wx'});});
setInterval(()=>{},1000);"#;
        let args = [OsStr::new("-e"), OsStr::new(fixture)];
        let mut owned = LinuxGameScope::create().unwrap();
        let mut sibling = LinuxGameScope::create().unwrap();
        let temp = owned.temporary_root().to_path_buf();
        let scope_path = owned.path.clone();
        owned.launch(&node, &args).unwrap();
        sibling.launch(&node, &args).unwrap();
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < DEADLINE, "Node membership deadline");
            assert!(owned.child_mut().unwrap().try_wait().unwrap().is_none());
            assert!(sibling.child_mut().unwrap().try_wait().unwrap().is_none());
            if temp.join("ready").is_file() && sibling.temporary_root().join("ready").is_file()
                && owned.has_additional_members().unwrap() && sibling.has_additional_members().unwrap() { break; }
            thread::sleep(TICK);
        }
        assert!(owned.launch(&node, &args).is_err());
        assert_eq!(owned.terminate_host().unwrap().signal(), Some(9));
        assert!(populated(&read_control(&scope_path.join("cgroup.events")).unwrap()).unwrap(),
            "Detached fixture must remain in scope after Node death");
        // A detached descendant may outlive Node, but no cleanup result is
        // accepted until the recursive kernel scope is empty and removed.
        assert_eq!(owned.close().unwrap(), ScopeCleanup { direct_child_exited: true,
            subtree_empty: true, scope_removed: true, temporary_root_removed: true });
        assert!(!scope_path.exists() && !temp.exists());
        assert!(owned.close().is_err());
        assert!(sibling.child_mut().unwrap().try_wait().unwrap().is_none());
        assert!(sibling.has_additional_members().unwrap());
        sibling.close().unwrap();
    }
}

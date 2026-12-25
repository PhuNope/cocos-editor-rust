//! Managed Camera Windows 10+/Server 2016+ owned process tree.
//! No inherited Job handle, no breakaway, no post-launch assignment fallback.
#[cfg(test)]
pub(super) mod owner_death;

use std::{
    ffi::{OsStr, OsString, c_void}, fs::{self, File}, io, mem::{size_of, size_of_val, zeroed}, os::windows::{
        ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::ExitStatusExt,
    }, path::Path, process::ExitStatus, ptr::{null, null_mut}, thread, time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT, SetHandleInformation, HANDLE_FLAG_INHERIT},
    Security::SECURITY_ATTRIBUTES,
    System::{
        JobObjects::{CreateJobObjectW, SetInformationJobObject, QueryInformationJobObject,
            TerminateJobObject, IsProcessInJob, JobObjectExtendedLimitInformation, JobObjectBasicAccountingInformation,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE},
        Pipes::CreatePipe,
        Threading::{CreateProcessW, InitializeProcThreadAttributeList, UpdateProcThreadAttribute,
            DeleteProcThreadAttributeList, ResumeThread, WaitForSingleObject, TerminateProcess, GetExitCodeProcess, GetProcessId,
            CREATE_SUSPENDED, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, EXTENDED_STARTUPINFO_PRESENT,
            PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
            STARTF_USESTDHANDLES, PROCESS_INFORMATION, STARTUPINFOEXW,
            LPPROC_THREAD_ATTRIBUTE_LIST},
    },
};

const DEADLINE: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(20);
const TEMP_RETRY_BUDGET: Duration = Duration::from_secs(2);
// Reserved for the qualification-only, directly owned host death injection.
pub(super) const HOST_DEATH_EXIT: u32 = 0x43574844;

fn error(label: &str) -> String { format!("{label}: {}", io::Error::last_os_error()) }

// Only contention errors are retryable. Access denied, invalid paths and
// other failures never become a successful cleanup receipt.
fn retryable_temp_error(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(32 | 33 | 145))
}

/// Called only after the owner confirms the Job is empty and closed.
/// Retry transient Windows filesystem contention within a separate budget;
/// verify absence rather than trusting a partial recursive delete.
pub(super) fn remove_private_temp(root: &Path) -> Result<(), String> {
    let start = Instant::now();
    loop {
        let removal = fs::remove_dir_all(root);
        match fs::symlink_metadata(root) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                eprintln!("Windows private temp cleanup: phase=verify-absence os-code={:?}", error.raw_os_error());
                return Err("Windows private temp absence unconfirmed".into());
            }
            Ok(_) => {}
        }
        match removal {
            Err(error) if retryable_temp_error(&error) && start.elapsed() < TEMP_RETRY_BUDGET => {
                thread::sleep(TICK);
            }
            Err(error) => {
                eprintln!("Windows private temp cleanup: phase=remove os-code={:?}", error.raw_os_error());
                return Err("Windows private temp removal failed".into());
            }
            Ok(()) => {
                eprintln!("Windows private temp cleanup: phase=still-present");
                return Err("Windows private temp still present".into());
            }
        }
    }
}

fn wide(value: &OsStr) -> Result<Vec<u16>, String> {
    let mut result: Vec<_> = value.encode_wide().collect();
    if result.contains(&0) { return Err("Embedded NUL in process argument".into()); }
    result.push(0);
    Ok(result)
}

/// Encode the Microsoft C runtime argv convention without invoking a shell.
/// Quote every argument, double backslashes before quotes and closing quote.
fn append_arg(line: &mut Vec<u16>, arg: &OsStr) -> Result<(), String> {
    if !line.is_empty() { line.push(b' ' as u16); }
    let quote = b'"' as u16;
    let slash = b'\\' as u16;
    line.push(quote);
    let mut pending = 0;
    for unit in arg.encode_wide() {
        if unit == 0 { return Err("Embedded NUL in command line".into()); }
        if unit == slash { pending += 1; continue; }
        line.extend(std::iter::repeat_n(slash, if unit == quote { pending * 2 + 1 } else { pending }));
        pending = 0;
        line.push(unit);
    }
    line.extend(std::iter::repeat_n(slash, pending * 2));
    line.push(quote);
    Ok(())
}

fn command_line(executable: &Path, args: &[&OsStr]) -> Result<Vec<u16>, String> {
    let mut line = Vec::new();
    append_arg(&mut line, executable.as_os_str())?;
    for arg in args { append_arg(&mut line, arg)?; }
    line.push(0);
    if line.len() > 32767 { return Err("Windows command line exceeds limit".into()); }
    Ok(line)
}

/// Build an explicit Unicode environment without mutating the owner's
/// process-global environment. Windows names are case insensitive.
fn runtime_environment(temporary: &Path) -> Result<Vec<u16>, String> {
    let mut entries: Vec<(OsString, OsString)> = std::env::vars_os().filter(|(key, _)| {
        !["NODE_OPTIONS", "NODE_PATH", "TEMP", "TMP", "TMPDIR"].iter()
            .any(|name| key.to_string_lossy().eq_ignore_ascii_case(name))
    }).collect();
    for name in ["TEMP", "TMP", "TMPDIR"] {
        entries.push((name.into(), temporary.as_os_str().to_owned()));
    }
    entries.sort_by_key(|(key, _)| key.to_string_lossy().to_uppercase());
    let mut block = Vec::new();
    for (key, value) in entries {
        let key = wide(&key)?;
        let value = wide(&value)?;
        block.extend_from_slice(&key[..key.len()-1]);
        block.push(b'=' as u16);
        block.extend(value);
    }
    block.push(0);
    Ok(block)
}

fn raw(handle: &OwnedHandle) -> HANDLE { handle.as_raw_handle() as HANDLE }

fn own(handle: HANDLE) -> Result<OwnedHandle, String> {
    if handle.is_null() || handle as isize == -1 { return Err(error("Invalid Windows handle")); }
    // SAFETY: successful Win32 creation returns a unique owned handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// The attribute list requires stable aligned memory and explicit deletion.
/// Keep the backing allocation and the referenced Job HANDLE alive until
/// CreateProcessW returns. Windows initializes the opaque list in place.
struct JobAttributes {
    storage: Vec<usize>,
    list: LPPROC_THREAD_ATTRIBUTE_LIST,
    job: Box<HANDLE>,
    inherited: Option<Box<[HANDLE; 3]>>,
}

impl JobAttributes {
    fn new(job: HANDLE, inherited: Option<[HANDLE; 3]>) -> Result<Self, String> {
        let count = if inherited.is_some() { 2 } else { 1 };
        let mut bytes = 0usize;
        // SAFETY: documented sizing call, no attribute list supplied.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut bytes); }
        if bytes == 0 || bytes > 1024 * 1024 { return Err(error("Attribute list size")); }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let list = storage.as_mut_ptr().cast();
        // SAFETY: suitably aligned allocated buffer of at least bytes.
        if unsafe { InitializeProcThreadAttributeList(list, count, 0, &mut bytes) } == 0 {
            return Err(error("Initialize Job attribute list"));
        }
        let mut result = Self { storage, list, job: Box::new(job), inherited: inherited.map(Box::new) };
        // SAFETY: initialized list and stable one-element HANDLE array.
        if unsafe { UpdateProcThreadAttribute(result.list, 0, PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
            (&mut *result.job as *mut HANDLE).cast::<c_void>(), size_of::<HANDLE>(), null_mut(), null_mut()) } == 0 {
            return Err(error("Set creation-time Job association"));
        }
        if let Some(handles) = &mut result.inherited {
            // SAFETY: stable three-element array of inheritable stdio handles.
            if unsafe { UpdateProcThreadAttribute(result.list, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_mut_ptr().cast(), size_of::<[HANDLE; 3]>(), null_mut(), null_mut()) } == 0 {
                return Err(error("Set exact inherited stdio handle list"));
            }
        }
        Ok(result)
    }
}

impl Drop for JobAttributes {
    fn drop(&mut self) {
        // SAFETY: initialized exactly once, storage remains live.
        unsafe { DeleteProcThreadAttributeList(self.list); }
        debug_assert!(!self.storage.is_empty());
    }
}

/// Parent endpoints are not inheritable. The short-lived child endpoints
/// are the only handles explicitly listed for this CreateProcessW call.
/// This is not a process-wide guarantee against unrelated concurrent
/// broad-inheritance launchers; production integration must avoid those.
fn pipe(parent_reads: bool) -> Result<(OwnedHandle, OwnedHandle), String> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: null_mut(),
        bInheritHandle: 1,
    };
    let (mut read, mut write) = (null_mut(), null_mut());
    // SAFETY: valid out pointers and security attributes.
    if unsafe { CreatePipe(&mut read, &mut write, &attributes, 0) } == 0 {
        return Err(error("Create private anonymous pipe"));
    }
    let read = own(read)?;
    let write = own(write)?;
    let (parent, child) = if parent_reads { (read, write) } else { (write, read) };
    // SAFETY: owned valid parent endpoint. Clear only inheritance flag.
    if unsafe { SetHandleInformation(raw(&parent), HANDLE_FLAG_INHERIT, 0) } == 0 {
        return Err(error("Make parent pipe non-inheritable"));
    }
    Ok((parent, child))
}

pub(super) struct JobPipes {
    pub(super) stdin: File,
    pub(super) stdout: File,
    pub(super) stderr: File,
}

struct ChildPipes([OwnedHandle; 3]);

impl ChildPipes {
    fn create() -> Result<(JobPipes, Self), String> {
        let (stdin, child_stdin) = pipe(false)?;
        let (stdout, child_stdout) = pipe(true)?;
        let (stderr, child_stderr) = pipe(true)?;
        Ok((JobPipes { stdin: stdin.into(), stdout: stdout.into(), stderr: stderr.into() },
            Self([child_stdin, child_stdout, child_stderr])))
    }

    fn handles(&self) -> [HANDLE; 3] { self.0.each_ref().map(raw) }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct JobCleanup {
    pub(super) direct_child_exited: bool,
    pub(super) active_processes_zero: bool,
    pub(super) job_closed: bool,
}

pub(super) struct WindowsGameJob {
    job: Option<OwnedHandle>,
    child: Option<OwnedHandle>,
    launched: bool,
}

impl WindowsGameJob {
    pub(super) fn create() -> Result<Self, String> {
        // SAFETY: unnamed, non-inheritable job; no security attributes.
        let job = own(unsafe { CreateJobObjectW(null(), null()) })?;
        // SAFETY: zero initializes all numeric limits and unused fields.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: exact information structure for the requested class.
        if unsafe { SetInformationJobObject(raw(&job), JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), size_of_val(&limits) as u32) } == 0 {
            return Err(error("Configure kill-on-close Job"));
        }
        Ok(Self { job: Some(job), child: None, launched: false })
    }

    fn handle(&self) -> Result<HANDLE, String> {
        self.job.as_ref().map(raw).ok_or_else(|| "Job already closed".into())
    }

    pub(super) fn launch(&mut self, executable: &Path, args: &[&OsStr]) -> Result<(), String> {
        self.launch_inner(executable, args, None, None)
    }

    pub(super) fn launch_piped(&mut self, executable: &Path, args: &[&OsStr]) -> Result<JobPipes, String> {
        let (parent, child) = ChildPipes::create()?;
        self.launch_inner(executable, args, Some(child), None)?;
        Ok(parent)
    }

    pub(super) fn launch_runtime(&mut self, executable: &Path, args: &[&OsStr],
        cwd: &Path, temporary: &Path) -> Result<JobPipes, String> {
        if !cwd.is_absolute() || !cwd.is_dir() || !temporary.is_absolute() || !temporary.is_dir() {
            return Err("Absolute runtime directories required".into());
        }
        let (parent, child) = ChildPipes::create()?;
        self.launch_inner(executable, args, Some(child), Some((cwd, temporary)))?;
        Ok(parent)
    }

    fn launch_inner(&mut self, executable: &Path, args: &[&OsStr], pipes: Option<ChildPipes>,
        runtime: Option<(&Path, &Path)>) -> Result<(), String> {
        if self.launched { return Err("Job launch unavailable".into()); }
        if !executable.is_absolute() || !executable.is_file() { return Err("Absolute trusted executable required".into()); }
        let job = self.handle()?;
        let application = wide(executable.as_os_str())?;
        let mut line = command_line(executable, args)?;
        let handles = pipes.as_ref().map(ChildPipes::handles);
        let attributes = JobAttributes::new(job, handles)?;
        let cwd = runtime.map(|(cwd, _)| wide(cwd.as_os_str())).transpose()?;
        let environment = runtime.map(|(_, temporary)| runtime_environment(temporary)).transpose()?;
        let flags = CREATE_SUSPENDED | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT
            | if environment.is_some() { CREATE_UNICODE_ENVIRONMENT } else { 0 };
        self.launched = true;
        // SAFETY: both structs are initialized to zeros; cb and list set below.
        let mut startup: STARTUPINFOEXW = unsafe { zeroed() };
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = attributes.list;
        if let Some([stdin, stdout, stderr]) = handles {
            startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            startup.StartupInfo.hStdInput = stdin;
            startup.StartupInfo.hStdOutput = stdout;
            startup.StartupInfo.hStdError = stderr;
        }
        let mut process: PROCESS_INFORMATION = unsafe { zeroed() };
        // SAFETY: all input buffers are valid during the call. Association is
        // part of creation. Only the explicit stdio list may be inherited.
        if unsafe { CreateProcessW(application.as_ptr(), line.as_mut_ptr(), null(), null(), i32::from(handles.is_some()),
            flags, environment.as_ref().map_or(null(), |v| v.as_ptr().cast()),
            cwd.as_ref().map_or(null(), |v| v.as_ptr()), &startup.StartupInfo, &mut process) } == 0 {
            return Err(error("Create process inside Job"));
        }
        // Close parent's copies of child pipe ends before resume, so
        // stdout EOF depends on the peer rather than our own handles.
        drop(attributes);
        drop(pipes);
        let child = own(process.hProcess)?;
        let primary = own(process.hThread)?;
        self.child = Some(child);
        let mut member = 0;
        // SAFETY: owned process and job handles, valid BOOL output.
        if unsafe { IsProcessInJob(raw(self.child.as_ref().unwrap()), job, &mut member) } == 0 || member == 0 {
            // The process has not executed user code. Never resume on error.
            let _ = self.terminate_direct();
            return Err("Creation-time Job membership unconfirmed".into());
        }
        // SAFETY: primary thread belongs to the suspended owned child.
        if unsafe { ResumeThread(raw(&primary)) } != 1 {
            let _ = self.terminate_direct();
            return Err(error("Resume owned process"));
        }
        Ok(())
    }

    pub(super) fn active_processes(&self) -> Result<u32, String> {
        let job = self.handle()?;
        // SAFETY: zero-initialized output of matching structure size.
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { zeroed() };
        if unsafe { QueryInformationJobObject(job, JobObjectBasicAccountingInformation,
            (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
            size_of_val(&info) as u32, null_mut()) } == 0 {
            return Err(error("Query Job active processes"));
        }
        Ok(info.ActiveProcesses)
    }

    fn child_exited(&self, timeout_ms: u32) -> Result<bool, String> {
        let Some(child) = &self.child else { return Ok(true); };
        // SAFETY: the owned process handle is waitable for its lifetime.
        match unsafe { WaitForSingleObject(raw(child), timeout_ms) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(error("Wait for owned process")),
        }
    }

    pub(super) fn child_pid(&self) -> Result<u32, String> {
        let child = self.child.as_ref().ok_or("No owned child")?;
        // SAFETY: retained direct process handle; never accepts a PID.
        let pid = unsafe { GetProcessId(raw(child)) };
        if pid == 0 { return Err(error("Read owned process identity")); }
        Ok(pid)
    }

    pub(super) fn is_closed(&self) -> bool { self.job.is_none() }

    pub(super) fn try_wait(&self) -> Result<Option<ExitStatus>, String> {
        let child = self.child.as_ref().ok_or("No owned child")?;
        if !self.child_exited(0)? { return Ok(None); }
        let mut code = 0;
        // SAFETY: signaled owned process, valid output pointer.
        if unsafe { GetExitCodeProcess(raw(child), &mut code) } == 0 {
            return Err(error("Read owned process exit code"));
        }
        Ok(Some(ExitStatus::from_raw(code)))
    }

    pub(super) fn inject_host_death(&self) -> Result<(), String> {
        self.inject_direct_exit(HOST_DEATH_EXIT)
    }

    fn inject_direct_exit(&self, code: u32) -> Result<(), String> {
        let child = self.child.as_ref().ok_or("No owned child")?;
        if self.child_exited(0)? { return Err("Child exited before death injection".into()); }
        // SAFETY: only the retained direct process handle, with a fixed
        // qualification exit code. No PID lookup or whole-Job termination.
        if unsafe { TerminateProcess(raw(child), code) } == 0 {
            return Err(error("Inject owned Windows child death"));
        }
        // The worker observes the signaled handle and exact exit code.
        Ok(())
    }

    pub(super) fn terminate_direct(&self) -> Result<(), String> {
        let child = self.child.as_ref().ok_or("No owned child")?;
        if !self.child_exited(0)? {
            // SAFETY: only the retained direct process HANDLE is terminated.
            if unsafe { TerminateProcess(raw(child), 1) } == 0 && !self.child_exited(0)? {
                return Err(error("Terminate owned process"));
            }
        }
        if !self.child_exited(DEADLINE.as_millis() as u32)? { return Err("Direct process exit unconfirmed".into()); }
        Ok(())
    }

    pub(super) fn close(&mut self) -> Result<JobCleanup, String> {
        let job = self.handle()?;
        // SAFETY: private owned job only; no externally supplied handle.
        if unsafe { TerminateJobObject(job, 1) } == 0 {
            let failure = io::Error::last_os_error();
            eprintln!("Windows Job cleanup: phase=terminate os-code={:?}", failure.raw_os_error());
            return Err(format!("Terminate owned Job: {failure}"));
        }
        let start = Instant::now();
        loop {
            let active = self.active_processes().inspect_err(|_| eprintln!("Windows Job cleanup: phase=query-members"))?;
            let direct_exited = self.child_exited(0).inspect_err(|_| eprintln!("Windows Job cleanup: phase=wait-direct"))?;
            if active == 0 && direct_exited { break; }
            if start.elapsed() >= DEADLINE {
                eprintln!("Windows Job cleanup: phase=deadline members-present={} direct-exited={direct_exited}", active != 0);
                return Err("Job cleanup unconfirmed".into());
            }
            thread::sleep(TICK);
        }
        drop(self.job.take());
        Ok(JobCleanup { direct_child_exited: true, active_processes_zero: true, job_closed: true })
    }
}
// OwnedHandle Drop provides kill-on-last-close fallback, not explicit proof.

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::windows::process::CommandExt, process::{Command, Stdio}};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
    use super::super::host_process::RunDirectory;
    pub(super) const LEAF: &str = "infrastructure::game_windows_job::tests::job_fixture_leaf";
    const PARENT: &str = "infrastructure::game_windows_job::tests::job_fixture_parent";
    const READY_LEAF: &str = "infrastructure::game_windows_job::tests::job_fixture_ready_leaf";
    const READY_PREFIX: &str = "leaf-ready-";

    #[test]
    #[ignore = "internal isolated Job fixture, launched only by actual Job test"]
    fn job_fixture_leaf() { thread::sleep(Duration::from_secs(60)); }

    #[test]
    #[ignore = "internal isolated Job fixture, launched only by actual Job test"]
    fn job_fixture_ready_leaf() {
        // The observer supplies a fresh private directory; never publish
        // into a normal user temp directory when run outside the fixture.
        let temporary = std::path::PathBuf::from(std::env::var_os("TMPDIR").expect("Missing fixture temp"));
        assert!(temporary.is_absolute() && temporary.ends_with("job-fixture"));
        assert_eq!(std::env::temp_dir().canonicalize().unwrap(), temporary.canonicalize().unwrap());
        // Creating an empty PID-named marker publishes identity atomically,
        // after this specific descendant has actually entered its test.
        fs::File::create_new(temporary.join(format!("{READY_PREFIX}{}", std::process::id()))).unwrap();
        thread::sleep(Duration::from_secs(60));
    }

    #[test]
    #[ignore = "internal isolated Job fixture, launched only by actual Job test"]
    fn job_fixture_parent() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", READY_LEAF]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn().unwrap();
        assert!(child.wait().unwrap().success());
    }

    /// A process count alone is not a readiness barrier: a runner may attach
    /// incidental Job members before the intended Rust descendant exists.
    /// Hold a query/wait-only handle to the exact self-reporting leaf.
    fn launch_ready_descendant(job: &mut WindowsGameJob, run: &RunDirectory) -> OwnedHandle {
        let temporary = run.0.join("job-fixture");
        fs::create_dir(&temporary).unwrap();
        let args = [OsStr::new("--ignored"), OsStr::new("--exact"), OsStr::new(PARENT)];
        job.launch_inner(&std::env::current_exe().unwrap(), &args, None,
            Some((&std::env::current_dir().unwrap(), &temporary))).unwrap();
        let start = Instant::now();
        loop {
            assert!(!job.child_exited(0).unwrap(), "Fixture parent exited before leaf readiness");
            for entry in fs::read_dir(&temporary).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name();
                let name = name.to_str().expect("Fixture marker must be UTF-8");
                let Some(suffix) = name.strip_prefix(READY_PREFIX) else { continue; };
                let pid: u32 = suffix.parse().expect("Invalid fixture leaf PID");
                assert!(pid != 0 && pid != job.child_pid().unwrap());
                assert!(entry.file_type().unwrap().is_file());
                // SAFETY: PID supplied by this test's private fixture only.
                // No termination rights; verify actual Job membership before use.
                let leaf = own(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, pid) }).unwrap();
                let mut member = 0;
                assert_ne!(unsafe { IsProcessInJob(raw(&leaf), job.handle().unwrap(), &mut member) }, 0);
                assert_ne!(member, 0, "Ready descendant is not in the owned Job");
                assert_eq!(unsafe { GetProcessId(raw(&leaf)) }, pid);
                assert_eq!(unsafe { WaitForSingleObject(raw(&leaf), 0) }, WAIT_TIMEOUT, "Ready descendant exited early");
                assert!(job.active_processes().unwrap() >= 2);
                eprintln!("Windows Job fixture: exact leaf ready, confirmed member and live");
                return leaf;
            }
            assert!(start.elapsed() < DEADLINE, "Fixture leaf readiness deadline");
            thread::sleep(TICK);
        }
    }

    fn assert_leaf_alive(leaf: &OwnedHandle) {
        // SAFETY: retained query/wait-only handle to the known fixture leaf.
        assert_eq!(unsafe { WaitForSingleObject(raw(leaf), 0) }, WAIT_TIMEOUT,
            "Known orphan descendant must survive direct host exit");
    }

    fn assert_leaf_exited(leaf: &OwnedHandle) {
        // SAFETY: the retained handle remains valid even after process exit.
        assert_eq!(unsafe { WaitForSingleObject(raw(leaf), DEADLINE.as_millis() as u32) }, WAIT_OBJECT_0,
            "Known orphan descendant must exit during Job cleanup");
    }

    pub(super) fn launch_fixture(job: &mut WindowsGameJob, name: &str) {
        job.launch(&std::env::current_exe().unwrap(),
            &[OsStr::new("--ignored"), OsStr::new("--exact"), OsStr::new(name)]).unwrap();
    }

    pub(super) fn wait_members(job: &WindowsGameJob, count: u32) {
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < DEADLINE, "Job membership deadline");
            assert!(!job.child_exited(0).unwrap());
            if job.active_processes().unwrap() >= count { break; }
            thread::sleep(TICK);
        }
    }

    #[test]
    fn windows_private_temp_retries_only_contention_errors() {
        for code in [32, 33, 145] {
            assert!(retryable_temp_error(&io::Error::from_raw_os_error(code)));
        }
        for code in [2, 3, 5, 87, 123] {
            assert!(!retryable_temp_error(&io::Error::from_raw_os_error(code)));
        }
    }

    #[test]
    fn windows_private_temp_cleanup_verifies_absence_and_preserves_sibling() {
        let run = super::super::host_process::RunDirectory::create().unwrap();
        let root = run.0.join("host-tmp");
        let sibling = run.0.join("sibling");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("private"), b"temporary").unwrap();
        fs::write(&sibling, b"preserve").unwrap();
        remove_private_temp(&root).unwrap();
        assert_eq!(fs::symlink_metadata(&root).unwrap_err().kind(), io::ErrorKind::NotFound);
        remove_private_temp(&root).unwrap();
        assert_eq!(fs::read(&sibling).unwrap(), b"preserve");
    }

    #[test]
    fn windows_job_command_line_preserves_quoted_arguments() {
        let mut line = Vec::new();
        for arg in ["", "a b", r#"a"b"#, r"C:\folder\"] { append_arg(&mut line, OsStr::new(arg)).unwrap(); }
        assert_eq!(String::from_utf16(&line).unwrap(), r#""" "a b" "a\"b" "C:\folder\\""#);
        assert!(append_arg(&mut Vec::new(), OsStr::new("a\0b")).is_err());
    }

    #[test]
    fn actual_windows_job_terminates_orphan_descendants_and_preserves_sibling() {
        let run = RunDirectory::create().unwrap();
        let mut owned = WindowsGameJob::create().unwrap();
        let mut sibling = WindowsGameJob::create().unwrap();
        let leaf = launch_ready_descendant(&mut owned, &run);
        launch_fixture(&mut sibling, LEAF);
        wait_members(&sibling, 1);
        owned.terminate_direct().unwrap();
        assert_leaf_alive(&leaf);
        assert!(owned.active_processes().unwrap() >= 1, "Orphan descendant must remain in Job");
        assert_eq!(owned.close().unwrap(), JobCleanup {
            direct_child_exited: true, active_processes_zero: true, job_closed: true });
        assert_leaf_exited(&leaf);
        assert!(owned.close().is_err());
        assert!(!sibling.child_exited(0).unwrap());
        // The runner observed additional members in the sibling Job.
        // Isolation requires its direct handle alive and nonempty Job,
        // not an exact incidental number of members.
        assert!(sibling.active_processes().unwrap() >= 1);
        sibling.close().unwrap();
    }

    #[test]
    #[ignore = "requires trusted Node executable and actual Windows Job/private pipes"]
    fn actual_windows_job_private_pipe_readiness_eof() {
        use std::{io::{Read, Write}, sync::atomic::AtomicBool};
        use crate::infrastructure::game_windows_readiness_pipe::WindowsReadinessPipe;
        let node = std::path::PathBuf::from(std::env::var_os("COCOS_MANAGED_GAME_NODE")
            .expect("Trusted Node executable required"));
        let pipe = WindowsReadinessPipe::create().unwrap();
        // Node's Windows fs.closeSync(1) intentionally does not close fd 1.
        // The dedicated named connection provides a real response EOF.
        let script = r#"const fs=require('node:fs'),net=require('node:net');const chunks=[];
process.stdin.on('data',b=>chunks.push(b));
process.stdin.on('end',()=>{const b=Buffer.concat(chunks);
if(b.length!==172||b.subarray(0,4).toString()!=='GRC1')process.exit(2);
b.write('GRR1');fs.writeSync(2,'private diagnostic');
const socket=net.createConnection(process.argv[1]);
socket.once('error',()=>process.exit(3));
socket.once('data',token=>{if(!token.equals(Buffer.from('R')))process.exit(4);
socket.write(b,()=>socket.destroy());});
socket.once('close',()=>setInterval(()=>{},1000));});"#;
        let mut job = WindowsGameJob::create().unwrap();
        let JobPipes { mut stdin, stdout, stderr } = job.launch_piped(&node,
            &[OsStr::new("-e"), OsStr::new(script), OsStr::new(pipe.name())]).unwrap();
        drop(stdout);
        let mut challenge = [0x5au8; 172];
        challenge[..4].copy_from_slice(b"GRC1");
        stdin.write_all(&challenge).unwrap();
        drop(stdin);
        let diagnostic = thread::spawn(move || {
            let mut data = Vec::new();
            stderr.take(1024).read_to_end(&mut data).map(|_| data)
        });
        let reply = pipe.read_response(job.child_pid().unwrap(), &AtomicBool::new(false), DEADLINE);
        let alive = !job.child_exited(0).unwrap();
        job.close().unwrap();
        let diagnostic = diagnostic.join().unwrap().unwrap();
        assert!(alive, "Private EOF must precede peer exit");
        challenge[..4].copy_from_slice(b"GRR1");
        assert_eq!(reply.expect("Private response EOF deadline"), challenge);
        assert_eq!(diagnostic, b"private diagnostic");
    }

    #[test]
    fn actual_windows_job_host_death_exit_is_distinct_and_cleanup_is_explicit() {
        let run = RunDirectory::create().unwrap();
        let mut job = WindowsGameJob::create().unwrap();
        let leaf = launch_ready_descendant(&mut job, &run);
        job.inject_host_death().unwrap();
        assert!(job.child_exited(DEADLINE.as_millis() as u32).unwrap());
        assert_eq!(job.try_wait().unwrap().unwrap().code(), Some(HOST_DEATH_EXIT as i32));
        assert_leaf_alive(&leaf);
        assert!(job.active_processes().unwrap() >= 1);
        assert!(job.inject_host_death().is_err());
        assert_eq!(job.close().unwrap(), JobCleanup {
            direct_child_exited: true, active_processes_zero: true, job_closed: true });
        assert_leaf_exited(&leaf);
    }

    #[test]
    fn actual_windows_job_last_handle_close_terminates_owned_process() {
        let mut job = WindowsGameJob::create().unwrap();
        launch_fixture(&mut job, LEAF);
        wait_members(&job, 1);
        // Keep only the process handle, never duplicate the Job handle.
        drop(job.job.take());
        assert!(job.child_exited(DEADLINE.as_millis() as u32).unwrap());
    }
}

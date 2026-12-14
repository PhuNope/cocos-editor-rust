//! Qualification-only Windows 10+/Server 2016+ owned process tree.
//! No inherited Job handle, no breakaway, no post-launch assignment fallback.
use std::{
    ffi::{OsStr, c_void}, io, mem::{size_of, size_of_val, zeroed}, os::windows::{
        ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle},
    }, path::Path, ptr::{null, null_mut}, thread, time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        JobObjects::{CreateJobObjectW, SetInformationJobObject, QueryInformationJobObject,
            TerminateJobObject, IsProcessInJob, JobObjectExtendedLimitInformation, JobObjectBasicAccountingInformation,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE},
        Threading::{CreateProcessW, InitializeProcThreadAttributeList, UpdateProcThreadAttribute,
            DeleteProcThreadAttributeList, ResumeThread, WaitForSingleObject, TerminateProcess,
            CREATE_SUSPENDED, CREATE_NO_WINDOW, EXTENDED_STARTUPINFO_PRESENT,
            PROC_THREAD_ATTRIBUTE_JOB_LIST, PROCESS_INFORMATION, STARTUPINFOEXW,
            LPPROC_THREAD_ATTRIBUTE_LIST},
    },
};

const DEADLINE: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(20);

fn error(label: &str) -> String { format!("{label}: {}", io::Error::last_os_error()) }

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
}

impl JobAttributes {
    fn new(job: HANDLE) -> Result<Self, String> {
        let mut bytes = 0usize;
        // SAFETY: documented sizing call, no attribute list supplied.
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut bytes); }
        if bytes == 0 || bytes > 1024 * 1024 { return Err(error("Attribute list size")); }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let list = storage.as_mut_ptr().cast();
        // SAFETY: suitably aligned allocated buffer of at least bytes.
        if unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut bytes) } == 0 {
            return Err(error("Initialize Job attribute list"));
        }
        let mut result = Self { storage, list, job: Box::new(job) };
        // SAFETY: initialized list and stable one-element HANDLE array.
        if unsafe { UpdateProcThreadAttribute(result.list, 0, PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
            (&mut *result.job as *mut HANDLE).cast::<c_void>(), size_of::<HANDLE>(), null_mut(), null_mut()) } == 0 {
            return Err(error("Set creation-time Job association"));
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
        if self.launched { return Err("Job launch unavailable".into()); }
        if !executable.is_absolute() || !executable.is_file() { return Err("Absolute trusted executable required".into()); }
        let job = self.handle()?;
        let application = wide(executable.as_os_str())?;
        let mut line = command_line(executable, args)?;
        let attributes = JobAttributes::new(job)?;
        self.launched = true;
        // SAFETY: both structs are initialized to zeros; cb and list set below.
        let mut startup: STARTUPINFOEXW = unsafe { zeroed() };
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = attributes.list;
        let mut process: PROCESS_INFORMATION = unsafe { zeroed() };
        // SAFETY: all input buffers are valid during the call. Association is
        // part of creation, with no inheritable handles or breakaway flags.
        if unsafe { CreateProcessW(application.as_ptr(), line.as_mut_ptr(), null(), null(), 0,
            CREATE_SUSPENDED | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
            null(), null(), &startup.StartupInfo, &mut process) } == 0 {
            return Err(error("Create process inside Job"));
        }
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
        if unsafe { TerminateJobObject(job, 1) } == 0 { return Err(error("Terminate owned Job")); }
        let start = Instant::now();
        loop {
            if self.active_processes()? == 0 && self.child_exited(0)? { break; }
            if start.elapsed() >= DEADLINE { return Err("Job cleanup unconfirmed".into()); }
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
    use std::process::{Command, Stdio};
    const LEAF: &str = "infrastructure::game_windows_job::tests::job_fixture_leaf";
    const PARENT: &str = "infrastructure::game_windows_job::tests::job_fixture_parent";

    #[test]
    #[ignore = "internal isolated Job fixture, launched only by actual Job test"]
    fn job_fixture_leaf() { thread::sleep(Duration::from_secs(60)); }

    #[test]
    #[ignore = "internal isolated Job fixture, launched only by actual Job test"]
    fn job_fixture_parent() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", LEAF]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn().unwrap();
        thread::sleep(Duration::from_secs(60));
        let _ = child.kill();
        let _ = child.wait();
    }

    fn launch_fixture(job: &mut WindowsGameJob, name: &str) {
        job.launch(&std::env::current_exe().unwrap(),
            &[OsStr::new("--ignored"), OsStr::new("--exact"), OsStr::new(name)]).unwrap();
    }

    fn wait_members(job: &WindowsGameJob, count: u32) {
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < DEADLINE, "Job membership deadline");
            assert!(!job.child_exited(0).unwrap());
            if job.active_processes().unwrap() >= count { break; }
            thread::sleep(TICK);
        }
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
        let mut owned = WindowsGameJob::create().unwrap();
        let mut sibling = WindowsGameJob::create().unwrap();
        launch_fixture(&mut owned, PARENT);
        launch_fixture(&mut sibling, LEAF);
        wait_members(&owned, 2);
        wait_members(&sibling, 1);
        owned.terminate_direct().unwrap();
        assert!(owned.active_processes().unwrap() >= 1, "Orphan descendant must remain in Job");
        assert_eq!(owned.close().unwrap(), JobCleanup {
            direct_child_exited: true, active_processes_zero: true, job_closed: true });
        assert!(owned.close().is_err());
        assert!(!sibling.child_exited(0).unwrap());
        assert_eq!(sibling.active_processes().unwrap(), 1);
        sibling.close().unwrap();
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

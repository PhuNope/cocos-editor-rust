//! Windows-only one-shot readiness response. Node 22/libuv intentionally
//! does not close CRT descriptors 0..=2 via fs.closeSync on Windows.
use std::{
    ffi::OsStr, io, os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}},
    ptr::{null, null_mut}, sync::atomic::{AtomicBool, Ordering}, thread, time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile},
    System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
        PIPE_NOWAIT, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE},
};

const LIMIT: usize = 173;
const TICK: Duration = Duration::from_millis(20);

pub(super) struct WindowsReadinessPipe {
    name: String,
    handle: OwnedHandle,
}

impl WindowsReadinessPipe {
    pub(super) fn create() -> Result<Self, String> {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| "Readiness pipe entropy unavailable")?;
        let name = format!(r"\\.\pipe\cocos-game-ready-{:032x}", u128::from_be_bytes(random));
        let wide: Vec<_> = OsStr::new(&name).encode_wide().chain(Some(0)).collect();
        // SAFETY: valid UTF-16 path, one non-inheritable local instance.
        // Default Windows DACL is not a hostile-local security boundary.
        let raw = unsafe { CreateNamedPipeW(wide.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1, 256, 256, 0, null()) };
        if raw == INVALID_HANDLE_VALUE || raw.is_null() {
            return Err(format!("Create private readiness pipe: {}", io::Error::last_os_error()));
        }
        // SAFETY: successful creation returns unique owned handle.
        Ok(Self { name, handle: unsafe { OwnedHandle::from_raw_handle(raw) } })
    }

    pub(super) fn name(&self) -> &str { &self.name }

    /// No reconnect. The peer must wait for the single admission byte before
    /// writing; this prevents a connect/write/close race with NOWAIT polling.
    pub(super) fn read_response(self, expected_pid: u32, cancelled: &AtomicBool,
        timeout: Duration) -> io::Result<Vec<u8>> {
        let start = Instant::now();
        let raw = self.handle.as_raw_handle();
        let check = || {
            if cancelled.load(Ordering::Acquire) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Readiness pipe cancelled"));
            }
            if start.elapsed() >= timeout {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "Readiness pipe deadline"));
            }
            Ok(())
        };
        loop {
            check()?;
            // SAFETY: nonblocking synchronous pipe, no overlapped operation.
            let result = unsafe { ConnectNamedPipe(raw, null_mut()) };
            if result == 0 {
                let error = io::Error::last_os_error();
                match error.raw_os_error().map(|code| code as u32) {
                    Some(ERROR_PIPE_CONNECTED) => break,
                    Some(ERROR_PIPE_LISTENING) => {},
                    _ => return Err(error),
                }
            }
            // Initial NOWAIT success may only mean listening.
            thread::sleep(TICK);
        }
        let mut pid = 0;
        // SAFETY: connected instance and valid output pointer.
        if unsafe { GetNamedPipeClientProcessId(raw, &mut pid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if pid != expected_pid || expected_pid == 0 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Unexpected readiness pipe peer"));
        }
        let mut written = 0;
        // SAFETY: one byte in valid buffer, synchronous nonblocking write.
        if unsafe { WriteFile(raw, b"R".as_ptr(), 1, &mut written, null_mut()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if written != 1 { return Err(io::Error::new(io::ErrorKind::WriteZero, "Pipe admission byte")); }

        let mut data = Vec::with_capacity(LIMIT);
        let mut chunk = [0u8; LIMIT];
        loop {
            check()?;
            let mut count = 0;
            // SAFETY: remaining buffer capacity is bounded to LIMIT.
            let result = unsafe { ReadFile(raw, chunk.as_mut_ptr(), (LIMIT - data.len()) as u32,
                &mut count, null_mut()) };
            if result != 0 {
                if count == 0 { return Err(io::Error::new(io::ErrorKind::InvalidData, "Empty pipe read")); }
                data.extend_from_slice(&chunk[..count as usize]);
                if data.len() == LIMIT { return Ok(data); } // rejected by admission
            } else {
                let error = io::Error::last_os_error();
                match error.raw_os_error().map(|code| code as u32) {
                    Some(ERROR_BROKEN_PIPE) => return Ok(data),
                    Some(ERROR_NO_DATA) => thread::sleep(TICK),
                    _ => return Err(error),
                }
            }
        }
    }
}

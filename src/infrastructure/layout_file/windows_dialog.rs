//! Windows desktop open-file dialog. No file is opened by the dialog itself.
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows_sys::Win32::UI::{
    Controls::Dialogs::{CommDlgExtendedError, GetOpenFileNameW, OPENFILENAMEW,
        OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
        OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST},
    Input::KeyboardAndMouse::GetActiveWindow,
};

/// The chooser runs only in response to a user click on the UI thread.
/// A cancel is distinct from a dialog failure and leaves the current preview unchanged.
pub fn choose_layout_file() -> Result<Option<PathBuf>, String> {
    let filter: Vec<u16> = "Layout JSON (*.json)\0*.json\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Open viewer layout\0".encode_utf16().collect();
    let mut file = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        // SAFETY: GetActiveWindow returns a borrowed window handle for this UI thread.
        hwndOwner: unsafe { GetActiveWindow() },
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    // SAFETY: all pointers in OPENFILENAMEW refer to live, correctly sized buffers.
    // No multi-select flag or hook is used; the function is synchronous.
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        // SAFETY: query the extended error immediately after the failed dialog.
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(None) } else { Err(format!("Windows file chooser failed (0x{error:04x})")) };
    }
    let end = file.iter().position(|&unit| unit == 0).ok_or("Windows chooser returned an unterminated path")?;
    if end == 0 {
        return Err("Windows chooser returned an empty path".into());
    }
    Ok(Some(PathBuf::from(OsString::from_wide(&file[..end]))))
}

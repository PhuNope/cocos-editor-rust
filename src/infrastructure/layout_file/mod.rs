//! Read-only adapter for explicitly selected desktop layout JSON files.
//! LayoutImportPlan remains responsible for JSON and scene validation.
use crate::application::layout_import::MAX_LAYOUT_BYTES;
use std::{fs, io::Read, path::Path};

/// Read at most 1 MiB + one sentinel byte, even if a file grows after stat.
/// Never read a directory/device or call the unbounded egui file handle.
pub fn read_layout_file(path: &Path) -> Result<String, String> {
    if !path.is_absolute() {
        return Err("Choose an absolute file path".into());
    }
    if !path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("json")) {
        return Err("Choose a .json layout file".into());
    }
    let meta = fs::metadata(path).map_err(|e| format!("Cannot access the layout file: {e}"))?;
    if !meta.is_file() {
        return Err("Layout must be a regular file".into());
    }
    if meta.len() > MAX_LAYOUT_BYTES as u64 {
        return Err("Layout exceeds 1 MiB".into());
    }
    let file = fs::File::open(path).map_err(|e| format!("Cannot open the layout file: {e}"))?;
    if !file.metadata().map_err(|e| format!("Cannot inspect the layout file: {e}"))?.is_file() {
        return Err("Layout must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_LAYOUT_BYTES as u64 + 1).read_to_end(&mut bytes)
        .map_err(|e| format!("Cannot read the layout file: {e}"))?;
    if bytes.len() > MAX_LAYOUT_BYTES {
        return Err("Layout exceeds 1 MiB".into());
    }
    String::from_utf8(bytes).map_err(|_| "Layout file must be valid UTF-8".into())
}

#[cfg(windows)]
mod windows_dialog;
#[cfg(windows)]
pub use windows_dialog::choose_layout_file;

#[cfg(test)]
mod tests;

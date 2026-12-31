//! Bounded adapter for explicitly selected desktop layout JSON files.
//! LayoutImportPlan remains responsible for JSON and scene validation.
use crate::application::layout_import::MAX_LAYOUT_BYTES;
use std::{fs, io::{Read, Write}, path::Path};

fn validate_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("Choose an absolute file path".into());
    }
    if !path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("json")) {
        return Err("Choose a .json layout file".into());
    }
    Ok(())
}

/// Read at most 1 MiB + one sentinel byte, even if a file grows after stat.
/// Never read a directory/device or call the unbounded egui file handle.
pub fn read_layout_file(path: &Path) -> Result<String, String> {
    validate_path(path)?;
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

/// Publish to a new file only. Existing files, including symlinks, are
/// never truncated. If writing fails, remove the partial newly-created file.
pub fn write_layout_file(path: &Path, json: &str) -> Result<(), String> {
    validate_path(path)?;
    if json.len() > MAX_LAYOUT_BYTES {
        return Err("Layout exceeds 1 MiB".into());
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)
        .map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists {
            "File already exists; choose a new .json destination".to_owned()
        } else { format!("Cannot create layout file: {e}") })?;
    if let Err(error) = file.write_all(json.as_bytes()).and_then(|_| file.sync_all()) {
        drop(file);
        return match fs::remove_file(path) {
            Ok(()) => Err(format!("Cannot write layout file: {error}")),
            Err(cleanup) => Err(format!("Cannot write layout file: {error}; partial file cleanup failed: {cleanup}")),
        };
    }
    Ok(())
}

#[cfg(windows)]
mod windows_dialog;
#[cfg(windows)]
pub use windows_dialog::{choose_layout_file, choose_layout_export_file, choose_bundle_report_file, choose_plugin_manifest};

#[cfg(test)]
mod tests;

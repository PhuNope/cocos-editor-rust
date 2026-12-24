use super::read_layout_file;
use crate::application::layout_import::MAX_LAYOUT_BYTES;
use std::{fs, path::PathBuf, sync::atomic::{AtomicUsize, Ordering}};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("cocos-layout-file-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn reads_exact_utf8_file_case_insensitive_extension_and_unicode_path() {
    let tmp = Temp::new();
    let path = tmp.0.join("bố-cục.JSON");
    let text = "{\"scene\":\"Bố cục\"}\n";
    fs::write(&path, text).unwrap();
    assert_eq!(read_layout_file(&path).unwrap(), text);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn rejects_oversize_and_invalid_utf8_before_json_validation() {
    let tmp = Temp::new();
    let path = tmp.0.join("large.json");
    fs::write(&path, vec![b' '; MAX_LAYOUT_BYTES]).unwrap();
    assert_eq!(read_layout_file(&path).unwrap().len(), MAX_LAYOUT_BYTES);
    fs::write(&path, vec![b' '; MAX_LAYOUT_BYTES + 1]).unwrap();
    assert!(read_layout_file(&path).unwrap_err().contains("1 MiB"));
    fs::write(&path, [0xff, 0xfe]).unwrap();
    assert!(read_layout_file(&path).unwrap_err().contains("UTF-8"));
}

#[test]
fn rejects_missing_wrong_extension_and_directory() {
    let tmp = Temp::new();
    let txt = tmp.0.join("layout.txt");
    fs::write(&txt, "{}").unwrap();
    assert!(read_layout_file(&txt).unwrap_err().contains(".json"));
    assert!(read_layout_file(&tmp.0.join("missing.json")).is_err());
    let dir = tmp.0.join("folder.json");
    fs::create_dir(&dir).unwrap();
    assert!(read_layout_file(&dir).unwrap_err().contains("regular file"));
}

#[test]
fn layout_export_writes_only_a_new_bounded_json_file() {
    use super::write_layout_file;
    let tmp = Temp::new();
    let path = tmp.0.join("bố-cục.JSON");
    let text = "{\"name\":\"Bố cục\"}\n";
    write_layout_file(&path, text).unwrap();
    assert_eq!(read_layout_file(&path).unwrap(), text);
    assert!(write_layout_file(&path, "{}").is_err());
    assert_eq!(read_layout_file(&path).unwrap(), text);
    assert!(write_layout_file(&tmp.0.join("wrong.txt"), "{}").is_err());
    assert!(write_layout_file(&PathBuf::from("relative.json"), "{}").is_err());
    let big = tmp.0.join("large.json");
    assert!(write_layout_file(&big, &" ".repeat(MAX_LAYOUT_BYTES + 1)).is_err());
    assert!(!big.exists());
    let dir = tmp.0.join("dir.json");
    fs::create_dir(&dir).unwrap();
    assert!(write_layout_file(&dir, "{}").is_err());
    assert!(dir.is_dir());
}

#[cfg(unix)]
#[test]
fn layout_export_never_follows_even_a_dangling_destination_symlink() {
    use super::write_layout_file;
    let tmp = Temp::new();
    let target = tmp.0.join("target.json");
    let link = tmp.0.join("link.json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(write_layout_file(&link, "{}").is_err());
    assert!(!target.exists());
    fs::write(&target, "original").unwrap();
    assert!(write_layout_file(&link, "{}").is_err());
    assert_eq!(fs::read_to_string(&target).unwrap(), "original");
}

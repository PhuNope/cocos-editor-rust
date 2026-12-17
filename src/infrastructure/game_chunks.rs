//! Bounded Camera V2 include graph. The Engine expands the captured bytes.
use std::{collections::{BTreeMap, BTreeSet}, path::Path};
use crate::application::build::BuildControl;
use super::{shader_catalog::resolve_file, web_compilation::read_plain};

#[derive(Default)]
struct Chunks {
    files: BTreeMap<String, String>,
    active: BTreeSet<String>,
    size: usize,
}

impl Chunks {
    fn collect(&mut self, root: &Path, text: &str, control: &BuildControl) -> Result<(), String> {
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("#include") else { continue };
            let id = rest.trim().strip_prefix('<').and_then(|s| s.strip_suffix('>'))
                .ok_or("Use #include <name> on its own line")?;
            if id.len() > 128 || id.split('/').any(|part| part.is_empty()
                || !part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))) {
                return Err("Invalid shader chunk ID".into());
            }
            if self.files.contains_key(id) { continue; }
            if !self.active.insert(id.into()) { return Err(format!("Shader include cycle at {id}")); }
            if self.active.len() > 8 || self.active.len() + self.files.len() > 32 {
                return Err("Shader include depth or count exceeded".into());
            }
            control.checkpoint()?;
            let path = resolve_file(root, &format!("chunks/{id}.chunk"))?;
            let source = String::from_utf8(read_plain(&path, 32 * 1024)?).map_err(|_| "Chunk must be UTF-8")?;
            self.size += source.len();
            if self.size > 128 * 1024 { return Err("Shader chunks exceed 128 KiB".into()); }
            self.collect(root, &source, control)?;
            self.active.remove(id);
            self.files.insert(id.into(), source);
        }
        Ok(())
    }
}

pub(super) fn capture(root: &Path, effect: &str, control: &BuildControl) -> Result<BTreeMap<String, String>, String> {
    let mut graph = Chunks::default();
    graph.collect(root, effect, control)?;
    Ok(graph.files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    use std::fs;

    #[test]
    fn nested_chunks_are_unique_and_reject_escape_cycles_and_editor_only_folders() {
        let dir = RunDirectory::create().unwrap();
        let chunks = dir.0.join("chunks");
        fs::create_dir(&chunks).unwrap();
        let read = |s: &str| capture(&dir.0, s, &BuildControl::default());
        let entry = "#include <a>";
        assert!(read("#include <../a>").is_err());
        fs::write(chunks.join("a.chunk"), "#include <b>").unwrap();
        assert!(read(entry).is_err());
        fs::write(chunks.join("b.chunk"), entry).unwrap();
        assert!(read(entry).is_err());
        fs::write(chunks.join("b.chunk"), "vec3 color;").unwrap();
        assert_eq!(read("#include <a>\n#include <b>").unwrap().len(), 2);
        fs::write(chunks.join(".editor-only"), "").unwrap();
        assert!(read(entry).is_err());
    }
}

//! Reads a bounded semantic-index JSON artifact. Does not run scripts or
//! infer freshness; the caller must supply output from a successful generation.
use std::{fs::File, io::Read, path::{Path, PathBuf}};
use crate::application::ports::SemanticMetadataSource;
use crate::domain::semantic::{SemanticDocument, SemanticIndex};

const MAX_METADATA_BYTES: u64 = 8 * 1024 * 1024;

pub struct JsonSemanticMetadataSource {
    path: PathBuf,
}

impl JsonSemanticMetadataSource {
    pub fn new(path: impl Into<PathBuf>) -> Self { Self { path: path.into() } }
    pub fn path(&self) -> &Path { &self.path }
}

impl SemanticMetadataSource for JsonSemanticMetadataSource {
    fn load(&self) -> Result<SemanticIndex, String> {
        let context = |message: String| format!("{}: {message}", self.path.display());
        let meta=std::fs::symlink_metadata(&self.path).map_err(|e|context(e.to_string()))?;
        if !meta.file_type().is_file() {
            return Err(context("semantic metadata must be a regular file".into()));
        }
        if meta.len() > MAX_METADATA_BYTES {
            return Err(context("semantic metadata exceeds 8 MiB".into()));
        }
        let file = File::open(&self.path).map_err(|e| context(e.to_string()))?;
        let mut data = Vec::new();
        file.take(MAX_METADATA_BYTES + 1).read_to_end(&mut data)
            .map_err(|e| context(e.to_string()))?;
        if data.len() as u64 > MAX_METADATA_BYTES {
            return Err(context("semantic metadata exceeds 8 MiB".into()));
        }
        let doc: SemanticDocument = serde_json::from_slice(&data)
            .map_err(|e| context(e.to_string()))?;
        SemanticIndex::try_from(doc).map_err(context)
    }
}

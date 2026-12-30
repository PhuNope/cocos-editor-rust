//! Single writer. A published packet belongs to the host until it unlinks it.
use std::{fs::{self, OpenOptions}, io::{ErrorKind, Write}, path::Path};
use crate::application::managed_game_lifecycle::GameFailure;
use super::managed_game_worker::GameWorkerContext;

#[derive(Default)]
pub(super) struct InputWriter {
    sequence: u64,
}

impl InputWriter {
    pub(super) fn flush(&mut self, dir: &Path, context: &GameWorkerContext) -> Result<(), GameFailure> {
        if context.input.is_empty() { return Ok(()); }
        let slot = dir.join("editor-input.json");
        match fs::symlink_metadata(&slot) {
            Ok(meta) if meta.is_file() => return Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            _ => return Err(GameFailure::Protocol),
        }
        let events = context.input.take();
        if events.is_empty() || context.cancelled() { return Ok(()); }
        self.sequence = self.sequence.checked_add(1).ok_or(GameFailure::Protocol)?;
        let packet = serde_json::json!({
            "session": context.session().get().to_string(),
            "sequence": self.sequence,
            "events": events,
        });
        let temp = dir.join("editor-input.tmp");
        let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)
            .map_err(|_| GameFailure::Protocol)?;
        let bytes=serde_json::to_vec(&packet).map_err(|_|GameFailure::Protocol)?;if bytes.len()>48*1024{return Err(GameFailure::Protocol)}
        file.write_all(&bytes).map_err(|_| GameFailure::Protocol)?;
        drop(file);
        fs::rename(temp, slot).map_err(|_| GameFailure::Protocol)
    }
}

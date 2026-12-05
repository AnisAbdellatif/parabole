//! Detail and online metadata command senders on `ParaboleCore`.
use crate::core::ParaboleCore;
use crate::error::CoreError;
use crate::types::MediaKind;
use parabole_core::worker::Command;

#[uniffi::export]
impl ParaboleCore {
    pub fn load_info(&self, source: i64, media: MediaKind, key: String) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.db.source(source).map_err(|_| CoreError::NotFound)?;
            c.worker.send(Command::LoadInfo {
                source,
                media: media.into(),
                key,
            });
            Ok(())
        })
    }

    pub fn load_series(&self, source: i64, key: String) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.db.source(source).map_err(|_| CoreError::NotFound)?;
            c.worker.send(Command::LoadSeries { source, key });
            Ok(())
        })
    }

    pub fn load_meta(&self, source: i64, media: MediaKind, key: String) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.db.source(source).map_err(|_| CoreError::NotFound)?;
            c.worker.send(Command::LoadMeta {
                source,
                media: media.into(),
                key,
            });
            Ok(())
        })
    }
}

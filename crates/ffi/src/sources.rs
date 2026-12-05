//! Profile and source methods of `ParaboleCore`. Credentials never leave through these.
use crate::core::{ParaboleCore, first_err};
use crate::error::{CoreError, scrub};
use crate::types::{ProfileItem, SourceDraft, SourceItem};
use parabole_core::epg::format::now_secs;
use parabole_core::sources::dialog::source_rows;
use parabole_core::worker::Command;
use std::collections::HashSet;
use std::sync::mpsc;
use std::time::Duration;

#[uniffi::export]
impl ParaboleCore {
    pub fn profiles(&self) -> Result<Vec<ProfileItem>, CoreError> {
        self.with_core(|c| {
            first_err(c.reload_profiles())?;
            Ok(c.profiles.iter().cloned().map(ProfileItem::from).collect())
        })
    }

    pub fn select_profile(&self, id: i64) -> Result<(), CoreError> {
        self.with_core(|c| {
            first_err(c.reload_profiles())?;
            let index = c.profiles.iter().position(|p| p.id == id);
            c.select_profile(index.ok_or(CoreError::NotFound)? as i32);
            first_err(c.reload_sources())
        })
    }

    /// The current profile's sources, read fresh from the database.
    pub fn sources(&self) -> Result<Vec<SourceItem>, CoreError> {
        self.with_core(|c| {
            first_err(c.reload_sources())?;
            let now = now_secs();
            let rows = source_rows(&c.db, &c.sources, &c.refreshing, &HashSet::new(), None, now);
            Ok(c.sources
                .iter()
                .zip(rows)
                .map(|(s, row)| {
                    let account = (!row.account.is_empty()).then_some(row.account);
                    SourceItem::from_source(s, account, c.refreshing.contains(&s.id), now)
                })
                .collect())
        })
    }

    /// Adds the source to the current profile and starts its first refresh; returns the new id.
    pub fn add_source(&self, draft: SourceDraft) -> Result<i64, CoreError> {
        let source = draft.into_core(None)?;
        let (tx, rx) = mpsc::channel();
        // Queued on the writer (the worker's refresh may hold the write lock for seconds),
        // so the answer is awaited with the core unlocked.
        self.with_core(|c| {
            let profile = c.profile();
            c.writer.run(move |db| {
                let _ = tx.send(
                    db.add_source(profile, &source)
                        .map_err(|e| format!("{e:#}")),
                );
            });
            Ok(())
        })?;
        let id = rx
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| CoreError::Storage {
                detail: "database busy, the source may still be added".into(),
            })?
            .map_err(|e| CoreError::Storage { detail: scrub(&e) })?;
        self.with_core(|c| {
            c.worker.send(Command::Refresh(id));
            first_err(c.reload_sources())?;
            Ok(id)
        })
    }

    pub fn delete_source(&self, id: i64) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.db.source(id).map_err(|_| CoreError::NotFound)?;
            c.worker.send(Command::DeleteSource(id));
            Ok(())
        })
    }

    pub fn refresh(&self, id: i64) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.db.source(id).map_err(|_| CoreError::NotFound)?;
            c.worker.send(Command::Refresh(id));
            Ok(())
        })
    }

    pub fn refresh_all(&self) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.worker.send(Command::RefreshAll(c.profile()));
            Ok(())
        })
    }
}

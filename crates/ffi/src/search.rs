//! Search command dispatch on `ParaboleCore`.
use crate::core::ParaboleCore;
use crate::error::CoreError;
use parabole_core::worker::Command;

#[uniffi::export]
impl ParaboleCore {
    /// Dispatches an FTS search; results arrive as `CoreEvent::SearchResults { seq, rows }`.
    /// Empty or whitespace-only queries deliver an empty `SearchResults` event for `seq`.
    pub fn search(&self, query: String, seq: u64) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.worker.send(Command::Search {
                profile: c.profile(),
                query: query.trim().to_string(),
                seq,
            });
            Ok(())
        })
    }
}

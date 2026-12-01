use super::Db;
use crate::model::SourceId;
use anyhow::Result;
use rusqlite::OptionalExtension;

/// What the guide panel can honestly say about one channel's guide.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct GuideChannelStatus {
    /// An enabled guide is linked to the channel (the `stream_epg` join).
    pub linked: bool,
    /// The latest refresh of the relevant guide failed; saved listings, if any, are kept.
    pub refresh_failed: bool,
}

impl Db {
    /// With an effective link the linked guide's error counts; without one only the channel's own
    /// source guide does, never an unrelated external guide.
    pub fn epg_channel_status(
        &self,
        stream_id: i64,
        source_id: SourceId,
    ) -> Result<GuideChannelStatus> {
        let linked: Option<bool> = self
            .conn
            .query_row(
                "SELECT g.last_error IS NOT NULL
                 FROM stream_epg e JOIN epg_guides g ON g.id = e.guide_id AND g.enabled = 1
                 WHERE e.stream_id = ?1 LIMIT 1",
                [stream_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(refresh_failed) = linked {
            return Ok(GuideChannelStatus {
                linked: true,
                refresh_failed,
            });
        }
        let refresh_failed = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM epg_guides
                           WHERE source_id = ?1 AND enabled = 1 AND last_error IS NOT NULL)",
            [source_id],
            |r| r.get(0),
        )?;
        Ok(GuideChannelStatus {
            linked: false,
            refresh_failed,
        })
    }
}

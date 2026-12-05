use super::Db;
use super::browse::{STREAM_SELECT, stream_row};
use crate::model::*;
use anyhow::Result;

const MAX_PAGE_LIMIT: usize = 1000;

impl Db {
    /// One page of a category plus the category's total row count (hidden rows excluded unless `include_hidden`).
    #[allow(clippy::too_many_arguments)]
    pub fn streams_in_category_page(
        &self,
        profile: ProfileId,
        source: SourceId,
        media: MediaKind,
        category_key: &str,
        include_hidden: bool,
        offset: usize,
        limit: usize,
    ) -> Result<(Vec<StreamRow>, usize)> {
        let limit = limit.min(MAX_PAGE_LIMIT) as i64;
        let offset = i64::try_from(offset).unwrap_or(i64::MAX);
        let mut stmt = self.conn.prepare(&format!(
            "{STREAM_SELECT}
             JOIN profile_sources ps ON ps.profile_id = ?1 AND ps.source_id = s.source_id
             WHERE s.source_id = ?2 AND s.media = ?3 AND s.category_key = ?4
               AND (?5 OR COALESCE(sp.hidden, 0) = 0)
             ORDER BY s.provider_pos
             LIMIT ?6 OFFSET ?7"
        ))?;
        let rows = stmt
            .query_map(
                (
                    profile,
                    source,
                    media.as_str(),
                    category_key,
                    include_hidden,
                    limit,
                    offset,
                ),
                stream_row(media),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let total: i64 = self.conn.query_row(
            "SELECT COUNT(*)
             FROM streams s
             LEFT JOIN stream_prefs sp ON sp.profile_id = ?1 AND sp.source_id = s.source_id
               AND sp.media = s.media AND sp.stream_key = s.ext_key
             JOIN profile_sources ps ON ps.profile_id = ?1 AND ps.source_id = s.source_id
             WHERE s.source_id = ?2 AND s.media = ?3 AND s.category_key = ?4
               AND (?5 OR COALESCE(sp.hidden, 0) = 0)",
            (
                profile,
                source,
                media.as_str(),
                category_key,
                include_hidden,
            ),
            |r| r.get(0),
        )?;

        Ok((rows, usize::try_from(total).unwrap_or(0)))
    }
}

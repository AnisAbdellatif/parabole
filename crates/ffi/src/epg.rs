//! EPG queries on `ParaboleCore`: now/next, guide grid page and per-channel schedule.
use crate::core::ParaboleCore;
use crate::error::CoreError;
use crate::types::{EpgSlotItem, GridRow, GridTick, GuidePage, NowNextItem, ProgrammeItem};
use parabole_core::epg::Window;
use parabole_core::epg::format::now_secs;
use parabole_core::epg::grid;
use parabole_core::model::MediaKind;

#[uniffi::export]
impl ParaboleCore {
    pub fn now_next(&self, stream_ids: Vec<i64>) -> Result<Vec<NowNextItem>, CoreError> {
        if stream_ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids = &stream_ids[..stream_ids.len().min(500)];
        self.with_core(|c| {
            let map = c.db.epg_now_next(ids, now_secs())?;
            Ok(ids
                .iter()
                .map(|&stream| {
                    let nn = map.get(&stream);
                    NowNextItem {
                        stream,
                        now: nn.map(|n| n.now.title.clone()),
                        next: nn.and_then(|n| n.next.as_ref().map(|p| p.title.clone())),
                    }
                })
                .collect())
        })
    }

    /// Returns one slot per requested stream, including streams without guide data.
    pub fn epg_slots(&self, stream_ids: Vec<i64>, now: i64) -> Result<Vec<EpgSlotItem>, CoreError> {
        if stream_ids.is_empty() {
            return Ok(Vec::new());
        }
        self.with_core(|c| {
            let map = c.db.epg_slots(&stream_ids, now)?;
            let horizon = now.saturating_add(12 * 3600);
            Ok(stream_ids
                .into_iter()
                .map(|stream| {
                    let slot = map.get(&stream).cloned().unwrap_or_default();
                    let next_start = slot.next_start.filter(|&start| start < horizon);
                    // Beyond the old schedule window, only the title fallback was shown.
                    let next_title = if next_start.is_some() || slot.current.is_some() {
                        slot.next_title
                    } else {
                        None
                    };
                    EpgSlotItem {
                        stream,
                        current: slot.current.map(Into::into),
                        next_title,
                        next_start,
                    }
                })
                .collect())
        })
    }

    pub fn guide_page(
        &self,
        source: i64,
        category_key: String,
        page: i64,
        later_hours: i64,
    ) -> Result<GuidePage, CoreError> {
        let req_page = usize::try_from(page.max(0)).unwrap_or(usize::MAX);
        let shift = later_hours.clamp(-48, 168) * 3600;
        self.with_core(|c| {
            let profile = c.profile();
            let (mut rows, total) = c.db.streams_in_category_page(
                profile,
                source,
                MediaKind::Live,
                &category_key,
                false,
                req_page.saturating_mul(grid::PAGE),
                grid::PAGE,
            )?;
            let span = grid::page_span(total, req_page);
            if total > 0 && span.page != req_page {
                (rows, _) = c.db.streams_in_category_page(
                    profile,
                    source,
                    MediaKind::Live,
                    &category_key,
                    false,
                    span.start,
                    grid::PAGE,
                )?;
            }
            let now = now_secs();
            let base = grid::window(now, false);
            let w = Window {
                from: base.from + shift,
                to: base.to + shift,
            };
            let grid_rows = grid::load_page(&c.db, &rows, w, now)?;
            Ok(GuidePage {
                rows: grid_rows.into_iter().map(GridRow::from).collect(),
                window_label: grid::window_label(w),
                ticks: grid::ticks(w).into_iter().map(GridTick::from).collect(),
                now_marker: grid::now_marker(w, now),
                total: total as i64,
                page: span.page as i64,
            })
        })
    }

    pub fn schedule(
        &self,
        stream_id: i64,
        from: i64,
        to: i64,
    ) -> Result<Vec<ProgrammeItem>, CoreError> {
        if from >= to {
            return Ok(Vec::new());
        }
        self.with_core(|c| {
            let progs = c.db.epg_schedule(stream_id, from, to)?;
            Ok(progs
                .into_iter()
                .take(500)
                .map(ProgrammeItem::from)
                .collect())
        })
    }
}

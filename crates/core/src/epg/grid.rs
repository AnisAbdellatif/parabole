//! Cross-channel TV guide: clips programmes to a 3 h window and projects them to 0..1 coordinates.
use super::Window;
use super::format::hm;
use crate::db::Db;
use crate::model::{Programme, StreamRow};
use anyhow::Result;
use chrono::{Local, Offset, TimeZone};

pub const SPAN: i64 = 3 * 3600;
pub const PAGE: usize = 40;
const HALF_HOUR: i64 = 1800;

/// The 3 h window starting at the current local half hour; `later` is the one after it.
pub fn window(now: i64, later: bool) -> Window {
    let off = Local
        .timestamp_opt(now, 0)
        .single()
        .map_or(0, |d| i64::from(d.offset().fix().local_minus_utc()));
    let base = (now + off).div_euclid(HALF_HOUR) * HALF_HOUR - off;
    let from = base + if later { SPAN } else { 0 };
    Window {
        from,
        to: from + SPAN,
    }
}

/// One programme clipped to the window; `start` and `width` are fractions of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub start: f32,
    pub width: f32,
    pub title: String,
    pub time: String,
    pub label: String,
    pub now: bool,
}

/// One channel row; `note` says why there are no blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct GridRow {
    pub id: i64,
    pub name: String,
    pub available: bool,
    pub blocks: Vec<Block>,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub pos: f32,
    pub label: String,
    pub major: bool,
}

/// Half-hour axis marks inside the window; labels come from the real timestamps, so DST shifts show.
pub fn ticks(w: Window) -> Vec<Tick> {
    (0..SPAN / HALF_HOUR)
        .map(|k| {
            let t = w.from + k * HALF_HOUR;
            let label = hm(t);
            Tick {
                pos: frac(t - w.from),
                major: label.ends_with(":00"),
                label,
            }
        })
        .collect()
}

/// "14:30 – 17:30".
pub fn window_label(w: Window) -> String {
    format!("{} – {}", hm(w.from), hm(w.to))
}

/// Where `now` falls in the window; None when it is outside.
pub fn now_marker(w: Window, now: i64) -> Option<f32> {
    (now >= w.from && now < w.to).then(|| frac(now - w.from))
}

fn frac(secs: i64) -> f32 {
    secs as f32 / SPAN as f32
}

/// Clipped blocks in time order. Gaps stay empty; an overlapping start moves to the previous stop.
pub fn blocks(sched: &[Programme], w: Window, now: i64) -> Vec<Block> {
    let mut sorted: Vec<&Programme> = sched.iter().collect();
    sorted.sort_by_key(|p| (p.start, p.stop));
    let mut out = Vec::new();
    let mut edge = w.from;
    for p in sorted {
        let (s, e) = (p.start.max(w.from).max(edge), p.stop.min(w.to));
        if p.stop <= p.start || e <= s {
            continue;
        }
        edge = e;
        let airing = p.start <= now && now < p.stop;
        let time = format!("{} – {}", hm(p.start), hm(p.stop));
        let title = if p.title.trim().is_empty() {
            "Untitled".to_string()
        } else {
            p.title.clone()
        };
        out.push(Block {
            start: frac(s - w.from),
            width: frac(e - s),
            label: format!("{title}, {time}{}", if airing { ", on now" } else { "" }),
            title,
            time,
            now: airing,
        });
    }
    out
}

/// One row; a missing favorite is unavailable and gets no programmes.
pub fn grid_row(row: &StreamRow, sched: Option<&Vec<Programme>>, w: Window, now: i64) -> GridRow {
    let blocks = match sched {
        Some(s) if !row.missing => blocks(s, w, now),
        _ => Vec::new(),
    };
    let note = if row.missing {
        "Unavailable: the provider no longer lists this channel"
    } else if blocks.is_empty() {
        "No guide data for this time"
    } else {
        ""
    };
    GridRow {
        id: row.id,
        name: row.name.clone(),
        available: !row.missing,
        blocks,
        note: note.into(),
    }
}

/// Rows for one page with a single batched query; the query is skipped when nothing is playable.
pub fn load_page(db: &Db, rows: &[StreamRow], w: Window, now: i64) -> Result<Vec<GridRow>> {
    let ids: Vec<i64> = rows.iter().filter(|r| !r.missing).map(|r| r.id).collect();
    let sched = db.epg_schedules(&ids, w.from, w.to)?;
    Ok(rows
        .iter()
        .map(|r| grid_row(r, sched.get(&r.id), w, now))
        .collect())
}

/// A page of the lineup: `start..end` are row indexes, `page` is clamped to the last page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub page: usize,
    pub pages: usize,
    pub start: usize,
    pub end: usize,
}

pub fn page_span(total: usize, page: usize) -> Span {
    let pages = total.div_ceil(PAGE).max(1);
    let page = page.min(pages - 1);
    Span {
        page,
        pages,
        start: page * PAGE,
        end: ((page + 1) * PAGE).min(total),
    }
}

/// "1–40 of 123".
pub fn range_caption(s: Span, total: usize) -> String {
    if total == 0 {
        return "No channels".into();
    }
    format!("{}–{} of {total}", s.start + 1, s.end)
}

#[cfg(test)]
mod tests;

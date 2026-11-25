//! What one list row or grid tile shows, from a stream row plus the lookups around it.
use crate::db::progress::{Watch, classify};
use crate::epg::format;
use crate::model::{MediaKind, NowNext, SourceId, StreamRow};
use crate::text::initials;
use std::collections::HashMap;

pub struct RowCtx<'a> {
    /// Several sources are mixed: name the source in the meta line.
    pub show_source: bool,
    pub source_names: &'a HashMap<SourceId, String>,
    /// Quality badge per stream id.
    pub badges: &'a HashMap<i64, String>,
    /// Now/next per live stream id.
    pub epg: &'a HashMap<i64, NowNext>,
    pub playing: Option<i64>,
    /// Unix seconds, for the airing progress.
    pub now: i64,
}

pub struct RowView<'a> {
    pub name: &'a str,
    pub meta: String,
    pub initials: String,
    pub favorite: bool,
    /// The live programme's elapsed share, else a partly watched movie/episode's.
    pub progress: f32,
    pub watched: bool,
    pub missing: bool,
    pub hidden: bool,
    pub playing: bool,
}

pub struct TileView<'a> {
    pub name: &'a str,
    /// The episode a series row resumes.
    pub sub: &'a str,
    pub initials: String,
    pub favorite: bool,
    pub progress: f32,
    pub watched: bool,
    pub hidden: bool,
    pub missing: bool,
}

/// (progress bar fraction, watched mark): the bar only while partly watched.
fn watch_marks(r: &StreamRow) -> (f32, bool) {
    let progress = if classify(r.progress) == Watch::Partial {
        r.progress.unwrap_or(0.0)
    } else {
        0.0
    };
    (progress, classify(r.progress) == Watch::Watched)
}

fn meta(r: &StreamRow, c: &RowCtx) -> String {
    if r.missing {
        return "No longer listed by the provider".into();
    }
    let mut parts = Vec::new();
    if let Some(b) = c.badges.get(&r.id).filter(|b| !b.is_empty()) {
        parts.push(b.clone());
    }
    let now_line = c.epg.get(&r.id).map(format::now_line);
    parts.extend(now_line.clone());
    if c.show_source
        && let Some(n) = c.source_names.get(&r.source_id)
    {
        parts.push(n.clone());
    }
    if let (None, Some(n)) = (&now_line, r.num) {
        parts.push(format!("Channel {n}"));
    }
    parts.join(" · ")
}

pub fn row_view<'a>(r: &'a StreamRow, c: &RowCtx) -> RowView<'a> {
    let airing = (r.media == MediaKind::Live)
        .then(|| c.epg.get(&r.id).map(|n| format::fraction(&n.now, c.now)))
        .flatten();
    let (progress, watched) = watch_marks(r);
    RowView {
        name: &r.name,
        meta: meta(r, c),
        initials: initials(&r.name),
        favorite: r.favorite,
        progress: airing.unwrap_or(progress),
        watched: airing.is_none() && watched,
        missing: r.missing,
        hidden: r.hidden,
        playing: c.playing == Some(r.id),
    }
}

pub fn tile_view(r: &StreamRow) -> TileView<'_> {
    let (progress, watched) = watch_marks(r);
    TileView {
        name: &r.name,
        sub: r.resume_episode.as_ref().map_or("", |e| e.label.as_str()),
        initials: initials(&r.name),
        favorite: r.favorite,
        progress,
        watched,
        hidden: r.hidden,
        missing: r.missing,
    }
}

#[cfg(test)]
#[path = "row_view_tests.rs"]
mod tests;

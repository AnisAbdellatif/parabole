//! Guide display data for the UI: row now/next, the player now-line, the per-channel schedule.
use super::format::{fraction, hm, remaining};
use crate::db::Db;
use crate::model::{GuideId, MediaKind, NowNext, Programme, SourceId, StreamRow};
use std::collections::HashMap;

const BEFORE: i64 = 2 * 3600;
const AFTER: i64 = 24 * 3600;

/// Now/next for the live rows; DB errors give an empty map (the line is a hint).
pub fn now_next_for(db: &Db, rows: &[StreamRow], now: i64) -> HashMap<i64, NowNext> {
    let ids: Vec<i64> = rows
        .iter()
        .filter(|r| r.media == MediaKind::Live)
        .map(|r| r.id)
        .collect();
    db.epg_now_next(&ids, now).unwrap_or_default()
}

/// "title · N min left" for the playing live stream; empty without guide data.
pub fn player_line(db: &Db, id: i64, now: i64) -> String {
    db.epg_now_next(&[id], now)
        .ok()
        .and_then(|mut m| m.remove(&id))
        .map(|n| format!("{} · {}", n.now.title, remaining(&n.now, now)))
        .unwrap_or_default()
}

/// The stream whose guide is open; `hits` are the channel search results while `picking`.
pub struct OpenGuide {
    pub id: i64,
    pub name: String,
    pub source: SourceId,
    pub key: String,
    pub picking: bool,
    pub hits: Vec<(GuideId, String)>,
}

impl OpenGuide {
    pub fn new(row: &StreamRow) -> Self {
        Self {
            id: row.id,
            name: row.name.clone(),
            source: row.source_id,
            key: row.key.clone(),
            picking: false,
            hits: Vec::new(),
        }
    }
}

pub struct GuideEntry {
    pub time: String,
    pub progress: f32,
    pub now: bool,
    pub descr: String,
    pub title: String,
}

pub struct GuideView {
    pub title: String,
    pub items: Vec<GuideEntry>,
    /// Index of the airing entry, else 0.
    pub scroll_to: usize,
    pub picking: bool,
    pub has_link: bool,
}

pub fn guide_entries(programmes: Vec<Programme>, now: i64) -> Vec<GuideEntry> {
    programmes
        .into_iter()
        .map(|p| {
            let airing = p.start <= now && now < p.stop;
            GuideEntry {
                time: format!("{}–{}", hm(p.start), hm(p.stop)),
                progress: if airing { fraction(&p, now) } else { 0.0 },
                now: airing,
                descr: p.descr.unwrap_or_default(),
                title: p.title,
            }
        })
        .collect()
}

pub fn guide_view(db: &Db, g: &OpenGuide, now: i64) -> GuideView {
    let items = guide_entries(
        db.epg_schedule(g.id, now - BEFORE, now + AFTER)
            .unwrap_or_default(),
        now,
    );
    GuideView {
        title: g.name.clone(),
        scroll_to: items.iter().position(|i| i.now).unwrap_or(0),
        items,
        picking: g.picking,
        has_link: db.manual_link(g.source, &g.key).ok().flatten().is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prog(start: i64, stop: i64, descr: Option<&str>) -> Programme {
        Programme {
            channel: "c".into(),
            start,
            stop,
            title: "T".into(),
            descr: descr.map(Into::into),
        }
    }

    #[test]
    fn entries_mark_airing_and_progress() {
        let e = guide_entries(
            vec![
                prog(0, 100, None),
                prog(100, 200, Some("d")),
                prog(200, 300, None),
            ],
            150,
        );
        assert_eq!(
            e.iter().map(|x| x.now).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(
            (e[0].progress, e[1].progress, e[2].progress),
            (0.0, 0.5, 0.0)
        );
        assert_eq!((e[0].descr.as_str(), e[1].descr.as_str()), ("", "d"));
    }

    #[test]
    fn stop_is_exclusive() {
        assert!(!guide_entries(vec![prog(0, 100, None)], 100)[0].now);
    }
}

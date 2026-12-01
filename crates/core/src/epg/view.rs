//! Guide display data for the UI: row now/next, the player now-line, the per-channel schedule.
use super::format::{fraction, hm, remaining};
use crate::db::Db;
use crate::db::epg_status::GuideChannelStatus;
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
    /// What is wrong or missing, empty when the schedule speaks for itself.
    pub notice: String,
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

/// Status line for the guide panel. Priority: load error, failed refresh, unlinked, nothing airing.
pub fn guide_notice(
    status: Option<&GuideChannelStatus>,
    items: &[GuideEntry],
    load_failed: bool,
) -> String {
    let Some(st) = status.filter(|_| !load_failed) else {
        return "Couldn’t load this guide".into();
    };
    if st.refresh_failed {
        let saved = if items.is_empty() {
            ""
        } else {
            "\nShowing saved listings"
        };
        return format!("Guide update failed{saved}");
    }
    if !st.linked {
        return "No guide match for this channel\nUse “Change channel…” to pick one".into();
    }
    if items.iter().any(|i| i.now) {
        String::new()
    } else {
        "No current listings".into()
    }
}

pub fn guide_view(db: &Db, g: &OpenGuide, now: i64) -> GuideView {
    let schedule = db.epg_schedule(g.id, now - BEFORE, now + AFTER);
    let status = db.epg_channel_status(g.id, g.source);
    let load_failed = schedule.is_err();
    let items = guide_entries(schedule.unwrap_or_default(), now);
    GuideView {
        title: g.name.clone(),
        scroll_to: items.iter().position(|i| i.now).unwrap_or(0),
        notice: guide_notice(status.as_ref().ok(), &items, load_failed),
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

    fn entry(now: bool) -> GuideEntry {
        GuideEntry {
            time: String::new(),
            progress: 0.0,
            now,
            descr: String::new(),
            title: String::new(),
        }
    }

    fn notice(linked: bool, failed: bool, items: &[bool], load_failed: bool) -> String {
        let st = GuideChannelStatus {
            linked,
            refresh_failed: failed,
        };
        let items: Vec<_> = items.iter().map(|n| entry(*n)).collect();
        guide_notice(Some(&st), &items, load_failed)
    }

    #[test]
    fn notice_follows_the_status_priority() {
        assert_eq!(
            notice(true, true, &[true], true),
            "Couldn’t load this guide"
        );
        assert_eq!(guide_notice(None, &[], false), "Couldn’t load this guide");
        assert_eq!(
            notice(true, true, &[true], false),
            "Guide update failed\nShowing saved listings"
        );
        assert_eq!(notice(true, true, &[], false), "Guide update failed");
        assert!(notice(false, false, &[], false).starts_with("No guide match for this channel"));
        assert_eq!(notice(true, false, &[true, false], false), "");
    }

    #[test]
    fn upcoming_rows_without_an_airing_one_still_say_so() {
        assert_eq!(notice(true, false, &[false], false), "No current listings");
        assert_eq!(notice(true, false, &[], false), "No current listings");
    }
}

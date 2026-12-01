//! What the player pane shows, as plain values the UI copies into its widgets.
use super::session::Session;
use crate::model::MediaKind;
use crate::player::{PlayerState, TrackInfo, TrackKind};
use crate::text::fmt_time;
use std::time::Instant;

pub struct PlayerView {
    pub paused: bool,
    pub buffering: bool,
    pub is_live: bool,
    pub muted: bool,
    pub volume: f32,
    pub position: f32,
    pub duration: f32,
    pub pos_text: String,
    pub dur_text: String,
    pub tag: &'static str,
    pub title: String,
    pub meta: String,
    /// Terminal failure text; empty while a retry or an alternate source is still pending.
    pub error: String,
    /// "Reconnecting…" while a live stream is being brought back; empty otherwise.
    pub retry_hint: String,
    /// A live stream gave up with nothing pending: offer Retry and an external player.
    pub recovery: bool,
    /// Channel number being typed.
    pub zap_text: String,
    /// "Up next" label, empty when no countdown runs.
    pub next_label: String,
    pub next_secs: i32,
}

fn retry_hint(s: &Session, now: Instant) -> &'static str {
    if s.reconnecting() {
        "Reconnecting…"
    } else if s.recovering(now) {
        "Trying another source…"
    } else {
        ""
    }
}

pub fn view(s: &Session, st: &PlayerState, zap_text: Option<&str>, now: Instant) -> PlayerView {
    let recovering = s.recovering(now);
    let (next_label, next_secs) = s.autonext.as_ref().map_or((String::new(), 0), |n| {
        let left = n.deadline.saturating_duration_since(now);
        (n.label.clone(), left.as_secs() as i32 + 1)
    });
    PlayerView {
        paused: st.paused,
        // no position yet means the file has not started, or a retry is pending
        buffering: st.buffering || s.retry_at.is_some() || s.reopening || st.time_pos.is_none(),
        is_live: s.is_live(),
        muted: st.muted,
        volume: st.volume as f32,
        position: st.time_pos.unwrap_or(0.0) as f32,
        duration: st.duration.unwrap_or(0.0) as f32,
        pos_text: fmt_time(st.time_pos.unwrap_or(0.0)),
        dur_text: st.duration.map(fmt_time).unwrap_or_default(),
        tag: if s.is_live() { "LIVE" } else { "VOD" },
        title: s.req.title.clone(),
        meta: meta_line(s.req.media, st.duration),
        error: s.error.clone().filter(|_| !recovering).unwrap_or_default(),
        retry_hint: retry_hint(s, now).into(),
        recovery: s.is_live() && s.error.is_some() && !recovering,
        zap_text: zap_text.unwrap_or_default().to_string(),
        next_label,
        next_secs,
    }
}

fn meta_line(media: MediaKind, duration: Option<f64>) -> String {
    let kind = match media {
        MediaKind::Live => "Live channel",
        MediaKind::Movie => "Movie",
        MediaKind::Series => "Episode",
    };
    match duration {
        Some(d) if media != MediaKind::Live => format!("{kind} · {}", fmt_time(d)),
        _ => kind.to_string(),
    }
}

/// One entry of the audio or subtitle menu; id -1 is "Off".
pub struct TrackRow {
    pub id: i32,
    pub label: String,
    pub selected: bool,
}

/// Menu rows for one kind of track; `off` adds "Off" (selected when no track is) if any exist.
pub fn track_rows(tracks: &[TrackInfo], kind: TrackKind, off: bool) -> Vec<TrackRow> {
    let of_kind: Vec<_> = tracks.iter().filter(|t| t.kind == kind).collect();
    let mut out = Vec::new();
    if off && !of_kind.is_empty() {
        out.push(TrackRow {
            id: -1,
            label: "Off".into(),
            selected: !of_kind.iter().any(|t| t.selected),
        });
    }
    out.extend(of_kind.iter().map(|t| TrackRow {
        id: t.id as i32,
        label: t.label(),
        selected: t.selected,
    }));
    out
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

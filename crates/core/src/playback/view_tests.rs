use super::*;
use crate::model::PlayRequest;
use crate::playback::autonext::AutoNext;
use crate::worker::EmbedPlay;
use std::time::Duration;

fn session(media: MediaKind) -> Session {
    Session::new(EmbedPlay {
        req: PlayRequest {
            url: "http://x".into(),
            title: "Show".into(),
            headers: Default::default(),
            media,
            start_s: None,
        },
        track: None,
        stream_id: None,
        series: None,
    })
}

fn playing() -> PlayerState {
    PlayerState {
        time_pos: Some(65.0),
        duration: Some(3725.0),
        volume: 80.0,
        ..Default::default()
    }
}

#[test]
fn buffering_rule() {
    let now = Instant::now();
    let mut s = session(MediaKind::Movie);
    assert!(!view(&s, &playing(), None, now).buffering);
    let no_pos = PlayerState {
        time_pos: None,
        ..playing()
    };
    assert!(view(&s, &no_pos, None, now).buffering);
    let stalled = PlayerState {
        buffering: true,
        ..playing()
    };
    assert!(view(&s, &stalled, None, now).buffering);
    s.retry_at = Some(now);
    assert!(view(&s, &playing(), None, now).buffering);
}

#[test]
fn texts_and_tag() {
    let now = Instant::now();
    let v = view(&session(MediaKind::Movie), &playing(), Some("12"), now);
    assert_eq!(
        (v.pos_text.as_str(), v.dur_text.as_str()),
        ("1:05", "1:02:05")
    );
    assert_eq!(v.meta, "Movie · 1:02:05");
    assert_eq!((v.tag, v.zap_text.as_str()), ("VOD", "12"));
    let live = view(&session(MediaKind::Live), &playing(), None, now);
    assert_eq!((live.tag, live.meta.as_str()), ("LIVE", "Live channel"));
    let none = view(
        &session(MediaKind::Series),
        &PlayerState::default(),
        None,
        now,
    );
    assert_eq!(
        (none.meta.as_str(), none.dur_text.as_str()),
        ("Episode", "")
    );
}

#[test]
fn next_countdown_rounds_up_and_empties_without_one() {
    let now = Instant::now();
    let mut s = session(MediaKind::Series);
    assert_eq!(view(&s, &playing(), None, now).next_secs, 0);
    s.autonext = Some(AutoNext {
        episode_id: "1".into(),
        label: "S1E2".into(),
        deadline: now + Duration::from_millis(2500),
    });
    let v = view(&s, &playing(), None, now);
    assert_eq!((v.next_label.as_str(), v.next_secs), ("S1E2", 3));
    assert_eq!(
        view(&s, &playing(), None, now + Duration::from_secs(9)).next_secs,
        1
    );
}

fn track(id: i64, kind: TrackKind, selected: bool) -> TrackInfo {
    TrackInfo {
        id,
        kind,
        title: None,
        lang: Some("en".into()),
        selected,
    }
}

#[test]
fn track_rows_add_off_only_when_asked_and_tracks_exist() {
    let tracks = [
        track(1, TrackKind::Audio, true),
        track(2, TrackKind::Sub, false),
    ];
    let subs = track_rows(&tracks, TrackKind::Sub, true);
    assert_eq!(
        (subs[0].id, subs[0].label.as_str(), subs[0].selected),
        (-1, "Off", true)
    );
    assert_eq!(subs.len(), 2);
    assert_eq!(track_rows(&tracks, TrackKind::Audio, false).len(), 1);
    assert!(track_rows(&tracks, TrackKind::Video, true).is_empty());
    let picked = [track(2, TrackKind::Sub, true)];
    assert!(!track_rows(&picked, TrackKind::Sub, true)[0].selected);
}

fn live_terminal() -> Session {
    let mut s = session(MediaKind::Live);
    s.error = Some("The stream stopped and could not be reopened".into());
    s
}

#[test]
fn retry_pending_or_in_flight_shows_reconnecting_not_the_error() {
    let now = Instant::now();
    let mut s = session(MediaKind::Live);
    s.retry_at = Some(now + Duration::from_secs(1));
    let v = view(&s, &playing(), None, now);
    assert_eq!(v.retry_hint, "Reconnecting…");
    assert!(v.error.is_empty() && !v.recovery);
    s.retry_at = None;
    s.reopening = true;
    let v = view(&s, &playing(), None, now);
    assert_eq!(v.retry_hint, "Reconnecting…");
    assert!(v.buffering && !v.recovery);
    s.reopening = false;
    let v = view(&s, &playing(), None, now);
    assert!(v.retry_hint.is_empty() && !v.recovery);
}

#[test]
fn terminal_live_error_offers_recovery_only_without_a_pending_alternate() {
    let now = Instant::now();
    let mut s = live_terminal();
    let v = view(&s, &playing(), None, now);
    assert!(v.recovery && v.retry_hint.is_empty());
    assert_eq!(v.error, "The stream stopped and could not be reopened");
    s.alt_until = Some(now + Duration::from_secs(5));
    let v = view(&s, &playing(), None, now);
    assert!(!v.recovery && v.error.is_empty());
    assert_eq!(v.retry_hint, "Trying another source…");
    let later = now + Duration::from_secs(6);
    assert!(view(&s, &playing(), None, later).recovery);
}

#[test]
fn vod_errors_never_offer_the_live_recovery_actions() {
    let now = Instant::now();
    let mut s = session(MediaKind::Movie);
    s.error = Some("x".into());
    let v = view(&s, &playing(), None, now);
    assert!(!v.recovery && v.error == "x" && v.retry_hint.is_empty());
}

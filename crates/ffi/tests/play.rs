//! Playback through the FFI surface; the test is the fake native player (no libmpv, no network).
mod common;

use common::{report, rig, skip, track};
use parabole_core::db::Db;
use parabole_core::db::track_prefs::LangKind;
use parabole_ffi::{Directive, PlayerState, ProbeItem, TickReport, TrackKindItem};
use std::time::{Duration, Instant};

#[test]
fn play_ready_carries_a_validated_request_without_leaking_it() {
    if skip() {
        return;
    }
    let rig = rig();
    let s = rig.session("One");
    let req = s.request().unwrap();
    assert_eq!(req.url, "http://127.0.0.1:1/live/secretuser/secretpw/1.ts");
    assert_eq!(s.title(), "One");
    assert!(s.is_live());
    assert_eq!(s.stream_id(), Some(rig.id_of("One")));
    let shown = format!("{req:?} {s:?}");
    assert!(!shown.contains("secretpw"), "{shown}");
    s.shutdown();
    rig.core.shutdown();
}

#[test]
fn live_failure_reopens_with_backoff_then_gives_up() {
    if skip() {
        return;
    }
    let rig = rig();
    let s = rig.session("One");
    s.tick(report(PlayerState::Loading, None, None));
    s.tick(report(PlayerState::Playing, None, None));
    let failed = PlayerState::Failed {
        detail: "boom".into(),
    };
    let (mut reopens, mut gave_up) = (0, false);
    let end = Instant::now() + Duration::from_secs(30);
    while !gave_up && Instant::now() < end {
        for d in s.tick(report(failed.clone(), None, None)) {
            match d {
                Directive::Reopen { request } => {
                    reopens += 1;
                    assert!(!format!("{request:?}").contains("secretpw"));
                    s.tick(report(PlayerState::Loading, None, None));
                    s.tick(report(PlayerState::Playing, None, None));
                }
                Directive::GaveUp { detail } => {
                    assert!(!detail.contains("secretpw"));
                    gave_up = true;
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(reopens >= 1, "no reopen");
    assert!(gave_up, "never gave up after {reopens} reopens");
    rig.core.shutdown();
}

#[test]
fn vod_saves_position_resumes_and_stops_at_the_end() {
    if skip() {
        return;
    }
    let rig = rig();
    let s = rig.session("Film");
    assert_eq!(s.request().unwrap().start_s, None);
    assert!(!s.is_live());
    s.tick(report(PlayerState::Playing, Some(5.0), Some(1200.0)));
    s.tick(report(PlayerState::Playing, Some(600.0), Some(1200.0)));
    s.shutdown();
    rig.saved_position("Film", 600.0);

    let again = rig.session("Film");
    assert_eq!(again.request().unwrap().start_s, Some(600.0));
    again.tick(report(PlayerState::Playing, Some(1190.0), Some(1200.0)));
    let ds = again.tick(report(PlayerState::Ended, Some(1200.0), Some(1200.0)));
    assert!(ds.contains(&Directive::Stop), "{ds:?}");
    assert!(
        again
            .tick(report(PlayerState::Ended, None, None))
            .is_empty()
    );
    rig.core.shutdown();
}

#[test]
fn close_is_idempotent_and_drop_still_saves() {
    if skip() {
        return;
    }
    let rig = rig();
    let s = rig.session("Film");
    s.tick(report(PlayerState::Playing, Some(300.0), Some(1200.0)));
    s.shutdown();
    s.shutdown();
    assert!(
        s.tick(report(PlayerState::Playing, Some(400.0), Some(1200.0)))
            .is_empty()
    );
    rig.saved_position("Film", 300.0);

    let forgotten = rig.session("Film");
    forgotten.tick(report(PlayerState::Playing, Some(500.0), Some(1200.0)));
    drop(forgotten);
    rig.saved_position("Film", 500.0);
    rig.core.shutdown();
}

#[test]
fn saved_language_is_selected_once() {
    if skip() {
        return;
    }
    let rig = rig();
    let id = rig.id_of("One");
    let db = Db::open(&rig.db_path()).unwrap();
    let info = db.play_info(id).unwrap();
    let profile = rig.core.profiles().unwrap()[0].id;
    db.set_track_lang(
        profile,
        info.source_id,
        info.media,
        &info.key,
        LangKind::Audio,
        "fr",
    )
    .unwrap();
    let s = rig.session("One");
    let probe = ProbeItem {
        tracks: vec![track(1, "en", true), track(2, "fr", false)],
        time_pos: Some(1.0),
        video_codec: None,
        width: None,
        height: None,
        fps: None,
        video_bitrate: None,
        channels: None,
        buffer_s: None,
    };
    let mut picks = Vec::new();
    for _ in 0..5 {
        let r = TickReport {
            probe: Some(probe.clone()),
            ..report(PlayerState::Playing, Some(1.0), None)
        };
        for d in s.tick(r) {
            if let Directive::SelectTrack { kind, id } = d {
                picks.push((kind, id));
            }
        }
    }
    assert_eq!(picks, [(TrackKindItem::Audio, Some(2))]);
    s.shutdown();
    rig.core.shutdown();
}

#[test]
fn zap_by_number_and_neighbours() {
    if skip() {
        return;
    }
    let rig = rig();
    let s = rig.session("One");
    assert_eq!(s.zap_pending(), None);
    s.zap_digit(1);
    let view = s.zap_digit(2);
    assert_eq!(view.digits, "12");
    assert_eq!(s.zap_pending().map(|v| v.digits), Some("12".into()));
    assert_eq!(s.zap_commit(), Some(rig.id_of("Twelve")));
    assert_eq!(s.zap_pending(), None);

    s.zap_digit(5);
    s.zap_cancel();
    assert_eq!(s.zap_pending(), None);
    assert_eq!(s.zap_commit(), None);

    s.zap_digit(1);
    s.zap_digit(3);
    assert_eq!(s.zap_poll(), None);
    std::thread::sleep(Duration::from_millis(1700));
    assert_eq!(s.zap_poll(), Some(rig.id_of("Three")));

    assert_eq!(s.channel_step(1), Some(rig.id_of("Twelve")));
    assert_eq!(s.channel_step(-1), Some(rig.id_of("Three")));
    s.shutdown();
    rig.core.shutdown();
}

#[test]
fn select_category_changes_the_list_zapping_walks() {
    if skip() {
        return;
    }
    let rig = rig();
    let src = rig.core.sources().unwrap()[0].id;
    let films = rig
        .core
        .categories(src, parabole_ffi::MediaKind::Movie)
        .unwrap();
    rig.core
        .select_category(src, parabole_ffi::MediaKind::Movie, films[0].key.clone())
        .unwrap();
    let s = rig.session("Film");
    assert_eq!(s.channel_step(1), Some(rig.id_of("Film")));
    s.shutdown();
    rig.core.shutdown();
}

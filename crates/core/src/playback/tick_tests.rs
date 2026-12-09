use super::*;
use crate::model::{MediaKind, PlayRequest};
use crate::worker::{EmbedPlay, Track};
use std::time::Duration;

fn session(media: MediaKind) -> Session {
    Session::new(EmbedPlay {
        req: PlayRequest {
            url: "http://x/1".into(),
            title: "t".into(),
            headers: Default::default(),
            media,
            start_s: None,
        },
        track: Some(Track {
            profile: 1,
            source: 2,
            media,
            key: "k".into(),
        }),
        stream_id: Some(9),
        series: None,
    })
}

fn input(notices: &[Notice], time_pos: Option<f64>, duration: Option<f64>) -> TickInput<'_> {
    TickInput {
        notices,
        time_pos,
        duration,
        paused: false,
        now: Instant::now(),
    }
}

const ENDED: Notice = Notice::Ended { failed: true };

#[test]
fn live_end_schedules_a_retry_then_reopens_when_due() {
    let mut s = session(MediaKind::Live);
    let acts = step(&mut s, &input(&[ENDED], None, None));
    assert_eq!(s.attempt, 1);
    assert!(s.retry_at.is_some());
    assert!(matches!(
        acts[..],
        [TickAction::Quality, TickAction::KeepAwake, ..]
    ));
    s.retry_at = Some(Instant::now() - Duration::from_millis(1));
    let acts = step(&mut s, &input(&[], None, None));
    assert!(s.retry_at.is_none());
    assert!(matches!(
        acts[..],
        [TickAction::Quality, TickAction::Reopen, ..]
    ));
}

#[test]
fn live_gives_up_after_the_retry_budget() {
    let mut s = session(MediaKind::Live);
    s.attempt = crate::player::retry::MAX_RETRIES;
    let acts = step(&mut s, &input(&[ENDED], None, None));
    assert!(s.error.is_some());
    assert!(matches!(acts.first(), Some(TickAction::RecordFailure)));
    assert!(matches!(acts.last(), Some(TickAction::SwitchAlternate(9))));
}

#[test]
fn vod_give_up_only_sets_the_error() {
    let mut s = session(MediaKind::Movie);
    let acts = step(&mut s, &input(&[ENDED], None, None));
    assert!(s.error.is_some());
    assert!(!acts.iter().any(|a| matches!(
        a,
        TickAction::RecordFailure | TickAction::SwitchAlternate(_)
    )));
}

#[test]
fn stable_playback_resets_the_budget_and_records_position() {
    let mut s = session(MediaKind::Live);
    s.attempt = 2;
    step(&mut s, &input(&[], Some(STABLE_AFTER_S + 1.0), Some(100.0)));
    assert_eq!(s.attempt, 0);
    assert_eq!(s.known, Some((STABLE_AFTER_S + 1.0, 100.0)));
    let mut s = session(MediaKind::Live);
    s.attempt = 2;
    step(&mut s, &input(&[], Some(STABLE_AFTER_S), None));
    assert_eq!(s.attempt, 2);
}

#[test]
fn stale_position_in_the_ended_poll_keeps_the_budget_and_the_terminal_error() {
    // the end is reported while time-pos still holds the last played value
    let mut s = session(MediaKind::Live);
    s.attempt = crate::player::retry::MAX_RETRIES;
    step(&mut s, &input(&[ENDED], Some(120.0), None));
    assert_eq!(s.attempt, crate::player::retry::MAX_RETRIES);
    assert!(s.error.is_some());
    step(&mut s, &input(&[], Some(120.0), None));
    assert!(s.error.is_some(), "stale samples must not clear it");
    // a retry is not refilled by the same stale sample either
    let mut s = session(MediaKind::Live);
    step(&mut s, &input(&[ENDED], Some(120.0), None));
    assert_eq!((s.attempt, s.retry_at.is_some()), (1, true));
    step(&mut s, &input(&[], Some(120.0), None));
    assert_eq!(s.attempt, 1);
    s.retry_at = Some(Instant::now() - Duration::from_millis(1));
    step(&mut s, &input(&[], Some(120.0), None));
    assert!(
        s.reopening && s.attempt == 1,
        "in flight: still not playing"
    );
    step(&mut s, &input(&[Notice::Loaded], Some(11.0), None));
    assert_eq!(s.attempt, 0, "loaded and playing for real");
}

#[test]
fn reopen_in_flight_is_reconnecting_until_loaded_or_failed() {
    let mut s = session(MediaKind::Live);
    step(&mut s, &input(&[ENDED], None, None));
    assert!(s.reconnecting());
    s.retry_at = Some(Instant::now() - Duration::from_millis(1));
    step(&mut s, &input(&[], None, None));
    assert!(s.reopening && s.reconnecting());
    step(&mut s, &input(&[Notice::Loaded], None, None));
    assert!(!s.reconnecting());
    s.reopening = true;
    step(&mut s, &input(&[ENDED], None, None));
    assert!(!s.reopening && s.reconnecting(), "next retry queued");
    s.attempt = crate::player::retry::MAX_RETRIES;
    s.reopening = true;
    step(&mut s, &input(&[ENDED], None, None));
    assert!(
        !s.reconnecting() && s.error.is_some(),
        "budget spent: terminal"
    );
}

#[test]
fn failed_reopen_post_spends_the_bounded_budget_then_gives_up() {
    let mut s = session(MediaKind::Live);
    let now = Instant::now();
    for attempt in 1..=crate::player::retry::MAX_RETRIES {
        s.reopening = true;
        let acts = reopen_failed(&mut s, now);
        assert!(acts.is_empty());
        assert_eq!(
            (s.attempt, s.error.is_none(), s.reconnecting()),
            (attempt, true, true)
        );
        s.retry_at = None;
    }
    s.reopening = true;
    let acts = reopen_failed(&mut s, now);
    assert!(s.error.is_some() && !s.reconnecting() && !s.reopening);
    assert!(matches!(
        &acts[..],
        [TickAction::RecordFailure, TickAction::SwitchAlternate(9)]
    ));
}

#[test]
fn loaded_announces_a_source_switch_once() {
    let mut s = session(MediaKind::Live);
    s.announce = Some("Switched to B".into());
    let acts = step(&mut s, &input(&[], None, None));
    assert!(!acts.iter().any(|a| matches!(a, TickAction::Announce(_))));
    // an immediate error never claims success
    step(&mut s, &input(&[ENDED], None, None));
    assert!(s.announce.is_some());
    let acts = step(&mut s, &input(&[Notice::Loaded], None, None));
    assert!(matches!(&acts[..], [TickAction::Announce(t), ..] if t == "Switched to B"));
    let acts = step(&mut s, &input(&[Notice::Loaded], None, None));
    assert!(!acts.iter().any(|a| matches!(a, TickAction::Announce(_))));
}

#[test]
fn explicit_retry_resets_the_state() {
    let mut s = session(MediaKind::Live);
    s.attempt = 3;
    s.error = Some("x".into());
    s.alt_until = Some(Instant::now());
    s.restart();
    assert_eq!((s.attempt, s.error.is_none(), s.alt_until), (0, true, None));
    assert!(s.reconnecting());
}

#[test]
fn finish_saves_the_end_and_stops_without_a_next_episode() {
    let mut s = session(MediaKind::Movie);
    let done = Notice::Ended { failed: false };
    let acts = step(&mut s, &input(&[done], Some(50.0), Some(60.0)));
    assert_eq!(s.known, Some((60.0, 60.0)));
    assert!(matches!(
        &acts[..],
        [
            TickAction::Quality,
            TickAction::Send(save),
            TickAction::ScrobbleStop,
            TickAction::StopEmbedded
        ] if matches!(**save, Command::SavePosition { position_s: 60.0, duration_s: 60.0, .. })
    ));
}

#[test]
fn vod_saves_progress_every_interval() {
    let mut s = session(MediaKind::Movie);
    s.last_save = Instant::now() - SAVE_EVERY;
    let acts = step(&mut s, &input(&[], Some(5.0), Some(60.0)));
    assert!(matches!(
        acts.last(),
        Some(TickAction::Send(c)) if matches!(**c, Command::SavePosition { .. })
    ));
    let acts = step(&mut s, &input(&[], Some(6.0), Some(60.0)));
    assert!(!acts.iter().any(|a| matches!(a, TickAction::Send(_))));
}

#[test]
fn live_stall_triggers_fast_retry_while_paused_does_not() {
    let mut s = session(MediaKind::Live);
    let t0 = Instant::now();
    step(
        &mut s,
        &TickInput {
            notices: &[],
            time_pos: Some(20.0),
            duration: None,
            paused: false,
            now: t0,
        },
    );
    assert_eq!(s.attempt, 0);
    // Paused for longer than the stall timeout must never trigger a reconnect
    let t_paused = t0 + LIVE_STALL_TIMEOUT + Duration::from_secs(5);
    step(
        &mut s,
        &TickInput {
            notices: &[],
            time_pos: Some(20.0),
            duration: None,
            paused: true,
            now: t_paused,
        },
    );
    assert_eq!(s.attempt, 0);
    assert!(s.retry_at.is_none());
    // Unpaused with frozen position past LIVE_STALL_TIMEOUT schedules a retry
    let t_stalled = t_paused + LIVE_STALL_TIMEOUT;
    step(
        &mut s,
        &TickInput {
            notices: &[],
            time_pos: Some(20.0),
            duration: None,
            paused: false,
            now: t_stalled,
        },
    );
    assert_eq!(s.attempt, 1);
    assert!(s.retry_at.is_some());
}

#[test]
fn live_hung_open_triggers_retry_after_timeout() {
    let mut s = session(MediaKind::Live);
    let t0 = s.last_progress_at;
    step(
        &mut s,
        &TickInput {
            notices: &[],
            time_pos: None,
            duration: None,
            paused: false,
            now: t0 + LIVE_OPEN_TIMEOUT,
        },
    );
    assert_eq!(s.attempt, 1);
    assert!(s.retry_at.is_some());
}

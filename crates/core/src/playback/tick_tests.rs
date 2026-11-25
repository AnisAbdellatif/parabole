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
    s.attempt = 3;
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
    s.error = Some("x".into());
    step(&mut s, &input(&[], Some(STABLE_AFTER_S + 1.0), Some(100.0)));
    assert_eq!((s.attempt, s.error.is_none()), (0, true));
    assert_eq!(s.known, Some((STABLE_AFTER_S + 1.0, 100.0)));
    let mut s = session(MediaKind::Live);
    s.attempt = 2;
    step(&mut s, &input(&[], Some(STABLE_AFTER_S), None));
    assert_eq!(s.attempt, 2);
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

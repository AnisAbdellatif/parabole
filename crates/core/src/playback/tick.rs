//! The 250 ms housekeeping step: mpv notices, live retry, resume saves, auto-next.
//! `step` changes the session and lists the side effects; the UI runs them in order.
use super::autonext::find_next;
use super::session::{
    EndAction, LIVE_OPEN_TIMEOUT, LIVE_STALL_TIMEOUT, SAVE_EVERY, STABLE_AFTER_S, Session,
    end_action,
};
use crate::model::MediaKind;
use crate::player::Notice;
use crate::worker::Command;
use std::time::Instant;

const GAVE_UP: &str = "The stream stopped and could not be reopened";

/// What mpv reported since the last step.
pub struct TickInput<'a> {
    pub notices: &'a [Notice],
    pub time_pos: Option<f64>,
    pub duration: Option<f64>,
    pub paused: bool,
    pub now: Instant,
}

#[derive(Debug)]
pub enum TickAction {
    /// A live stream gave up: store the failure as a quality hint (`quality::on_give_up`).
    RecordFailure,
    /// `quality::on_tick`.
    Quality,
    /// The retry timer fired: reopen the stream; a failed post goes to `reopen_failed`.
    Reopen,
    /// mpv loaded the stream a source switch asked for: toast the text.
    Announce(String),
    Send(Box<Command>),
    /// The file finished: `scrobble::stop(.., true)`.
    ScrobbleStop,
    /// `Session::keep_awake` with the player's paused state.
    KeepAwake,
    /// `scrobble::tick`.
    Scrobble,
    /// `track_memory::tick`.
    TrackMemory,
    /// Last action: the stream gave up, try the same channel from another source.
    SwitchAlternate(i64),
    /// Last action: the session is over (finished with nothing queued next).
    StopEmbedded,
}

/// Spends one retry (or gives up) for a live stream that failed; the stream to switch away from on give-up.
fn fail(
    s: &mut Session,
    action: EndAction,
    now: Instant,
    out: &mut Vec<TickAction>,
) -> Option<i64> {
    match action {
        EndAction::Retry(d) => {
            s.attempt += 1;
            s.retry_at = Some(now + d);
            None
        }
        EndAction::GiveUp => {
            s.error = Some(GAVE_UP.into());
            s.retry_at = None;
            if s.is_live() {
                out.push(TickAction::RecordFailure);
            }
            s.stream_id.filter(|_| s.is_live())
        }
        EndAction::Finish => None,
    }
}

/// The reopen could not even be posted to mpv: it is one more failure of the bounded retry flow.
pub fn reopen_failed(s: &mut Session, now: Instant) -> Vec<TickAction> {
    s.reopening = false;
    let mut out = Vec::new();
    let action = end_action(s.req.media, s.attempt, true);
    let alt = fail(s, action, now, &mut out);
    out.extend(alt.map(TickAction::SwitchAlternate));
    out
}

pub fn step(s: &mut Session, input: &TickInput) -> Vec<TickAction> {
    let mut out = Vec::new();
    let mut finished = false;
    let mut ended = false;
    let mut give_up = None;
    for notice in input.notices {
        match notice {
            Notice::Loaded => {
                s.reopening = false;
                s.last_pos = None;
                s.last_progress_at = input.now;
                out.extend(s.announce.take().map(TickAction::Announce));
            }
            Notice::Ended { failed } => {
                ended = true;
                s.reopening = false;
                match end_action(s.req.media, s.attempt, *failed) {
                    EndAction::Finish => finished = true,
                    action => give_up = fail(s, action, input.now, &mut out).or(give_up),
                }
            }
        }
    }
    out.push(TickAction::Quality);
    if input.paused {
        s.last_progress_at = input.now;
    } else if s.is_live() && !ended && s.retry_at.is_none() && s.error.is_none() {
        let stalled = match (s.reopening, input.time_pos) {
            (false, Some(pos)) => {
                if s.last_pos.is_none_or(|prev| (pos - prev).abs() > 1e-3) {
                    s.last_pos = Some(pos);
                    s.last_progress_at = input.now;
                    false
                } else {
                    input.now.saturating_duration_since(s.last_progress_at) >= LIVE_STALL_TIMEOUT
                }
            }
            _ => input.now.saturating_duration_since(s.last_progress_at) >= LIVE_OPEN_TIMEOUT,
        };
        if stalled {
            ended = true;
            s.reopening = false;
            s.last_pos = None;
            s.last_progress_at = input.now;
            let action = end_action(MediaKind::Live, s.attempt, true);
            give_up = fail(s, action, input.now, &mut out).or(give_up);
        }
    }
    if let Some(pos) = input.time_pos {
        // time-pos can still hold the old value when the end is reported; only a clean sample counts
        let clean = !ended && s.retry_at.is_none() && !s.reopening && s.error.is_none();
        if clean && pos > STABLE_AFTER_S {
            s.attempt = 0;
        }
        if let Some(dur) = input.duration {
            s.known = Some((pos, dur));
        }
    }
    if s.retry_at.is_some_and(|at| input.now >= at) {
        s.retry_at = None;
        s.reopening = true;
        s.last_pos = None;
        s.last_progress_at = input.now;
        out.push(TickAction::Reopen);
    }
    if finished {
        if let Some((track, (_, dur))) = s.track.clone().zip(s.known) {
            out.push(TickAction::Send(Box::new(Command::SavePosition {
                track,
                position_s: dur,
                duration_s: dur,
            })));
            s.known = Some((dur, dur));
        }
        out.push(TickAction::ScrobbleStop);
        s.autonext = find_next(s);
        if s.autonext.is_none() {
            out.push(TickAction::StopEmbedded);
        }
        return out;
    }
    out.extend([
        TickAction::KeepAwake,
        TickAction::Scrobble,
        TickAction::TrackMemory,
    ]);
    if !s.is_live() && s.last_save.elapsed() >= SAVE_EVERY {
        out.extend(s.save_position().map(|c| TickAction::Send(Box::new(c))));
    }
    out.extend(give_up.map(TickAction::SwitchAlternate));
    out
}

#[cfg(test)]
#[path = "tick_tests.rs"]
mod tests;

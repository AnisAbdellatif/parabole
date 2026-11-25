//! The 250 ms housekeeping step: mpv notices, live retry, resume saves, auto-next.
//! `step` changes the session and lists the side effects; the UI runs them in order.
use super::autonext::find_next;
use super::session::{EndAction, SAVE_EVERY, STABLE_AFTER_S, Session, end_action};
use crate::player::Notice;
use crate::worker::Command;
use std::time::Instant;

/// What mpv reported since the last step.
pub struct TickInput<'a> {
    pub notices: &'a [Notice],
    pub time_pos: Option<f64>,
    pub duration: Option<f64>,
    pub now: Instant,
}

#[derive(Debug)]
pub enum TickAction {
    /// A live stream gave up: store the failure as a quality hint (`quality::on_give_up`).
    RecordFailure,
    /// `quality::on_tick`.
    Quality,
    /// The retry timer fired: reopen the stream; a failure becomes `Session::error`.
    Reopen,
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

pub fn step(s: &mut Session, input: &TickInput) -> Vec<TickAction> {
    let mut out = Vec::new();
    let mut finished = false;
    let mut give_up = None;
    for notice in input.notices {
        let Notice::Ended { failed } = notice else {
            continue;
        };
        match end_action(s.req.media, s.attempt, *failed) {
            EndAction::Retry(d) => {
                s.attempt += 1;
                s.retry_at = Some(input.now + d);
            }
            EndAction::GiveUp => {
                s.error = Some("The stream stopped and could not be reopened".into());
                give_up = s.stream_id.filter(|_| s.is_live());
                if s.is_live() {
                    out.push(TickAction::RecordFailure);
                }
            }
            EndAction::Finish => finished = true,
        }
    }
    out.push(TickAction::Quality);
    if let Some(pos) = input.time_pos {
        if pos > STABLE_AFTER_S {
            s.attempt = 0;
            s.error = None;
        }
        if let Some(dur) = input.duration {
            s.known = Some((pos, dur));
        }
    }
    if s.retry_at.is_some_and(|at| input.now >= at) {
        s.retry_at = None;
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

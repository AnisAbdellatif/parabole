//! Session lifecycle and the housekeeping tick; mirrors `ui/player/mod.rs` (`embed_tick`).
use super::super::Core;
use super::super::state::{SlintApp, with_app};
use super::{carousel, sync};
use parabole_core::app::AppCore;
use parabole_core::playback::alternate::{Switch, pick_alternate, switched_text, trying_text};
use parabole_core::playback::lifecycle::{self, Opened};
use parabole_core::playback::session::{ALTERNATE_GRACE, NextChoice};
use parabole_core::playback::tick::{self, TickAction, TickInput};
use parabole_core::playback::{quality, scrobble, track_memory};
use parabole_core::player::embed;
use parabole_core::worker::{EmbedPlay, player_settings};
use slint::ComponentHandle;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(250);

pub fn on_embed_play(a: &mut SlintApp, play: EmbedPlay) {
    lifecycle::close_out(a.player.session.as_mut(), &a.core.worker);
    a.player.settings = player_settings::load(&a.core.db);
    let ar = &mut a.player;
    let result = match ar.core.as_mut().filter(|_| ar.video_ready) {
        Some(core) => core.play(&ar.settings, &play.req),
        None => Err(anyhow::anyhow!(
            ar.init_error
                .clone()
                .unwrap_or_else(|| "still starting".into())
        )),
    };
    match lifecycle::opened(ar.session.as_ref(), play, result) {
        Opened::Playing(p) => {
            if p.prev_stream.is_some() {
                a.player.prev_stream = p.prev_stream;
            }
            set_playing(a, &p.title, "the built-in player");
            let mut session = p.session;
            // an automatic switch announces itself once mpv has really loaded it
            if let Some((id, source)) = a.player.pending_switch.take()
                && p.stream_id == Some(id)
            {
                session.announce = Some(switched_text(&source));
            }
            // the guard only protects the stream the switch picked
            if a.player.switched_to != p.stream_id {
                a.player.switched_to = None;
            }
            a.player.recovery_probed = false;
            // zaps land here too, so the living row (equalizer) follows the channel
            a.core.play_req = p.stream_id;
            a.core.playing_id = p.stream_id;
            a.streams.set_playing(a.core.playing_id);
            crate::slint_ui::epg::push_player(a);
            a.player.session = Some(session);
            a.core.worker.set_embedded_playing(true);
            carousel::fill_pane(a);
            super::keys::push_help(a);
            a.player.timer.start(slint::TimerMode::Repeated, TICK, || {
                with_app(tick);
            });
            sync::push(a);
        }
        Opened::Fallback { toast, command } => {
            a.toast(toast);
            a.core.worker.send(*command);
        }
    }
}

pub fn stop_embedded(a: &mut SlintApp) {
    lifecycle::close_out(a.player.session.as_mut(), &a.core.worker);
    if let Some(core) = a.player.core.as_mut() {
        core.stop();
    }
    a.player.session = None;
    a.player.pending_switch = None;
    a.player.recovery_probed = false;
    a.core.worker.set_embedded_playing(false);
    carousel::fill_pane(a);
    a.player.timer.stop();
    a.player.zap.cancel();
    carousel::close(a);
    a.core.playing_id = None;
    a.streams.set_playing(None);
    super::controls::leave_special_modes(a);
    set_playing(a, "", "");
    sync::push(a);
}

fn set_playing(a: &SlintApp, title: &str, kind: &str) {
    if let Some(w) = a.win.upgrade() {
        let core = w.global::<Core>();
        core.set_playing_title(title.into());
        core.set_playing_kind(kind.into());
    }
}

/// What `tick::step` asked to happen after the borrowed player parts are released.
enum Tail {
    Stop,
    Switch(i64),
}

/// Fast mpv event drain on wakeup: avoids running full UI/probe housekeeping at 60 Hz on `time-pos` ticks.
/// Only escalates immediately when lifecycle notices or visible state (pause/buffering/tracks) changed.
pub fn on_mpv_wakeup(a: &mut SlintApp) {
    let Some(core) = a.player.core.as_mut() else {
        return;
    };
    let prev_paused = core.state().paused;
    let prev_buffering = core.state().buffering;
    let prev_tracks = core.state().tracks.len();
    let prev_height = core.state().height;
    let prev_channels = core.state().channels;
    let notices = core.poll();
    if a.player.session.is_none() {
        return;
    }
    let st = core.state();
    let urgent = !notices.is_empty()
        || st.paused != prev_paused
        || st.buffering != prev_buffering
        || st.tracks.len() != prev_tracks
        || st.height != prev_height
        || st.channels != prev_channels;
    if urgent {
        step_session(a, notices);
    }
}

/// Mpv events, live retry, periodic resume saves, auto-next and zap timers (250 ms timer).
pub fn tick(a: &mut SlintApp) {
    if let Some(n) = a.player.zap.take_if_idle(Instant::now()) {
        super::keys::zap_to_number(a, n);
    }
    if a.player
        .session
        .as_ref()
        .is_some_and(|s| s.autonext_due(Instant::now()))
    {
        autonext_choice(a, true);
    }
    let Some(core) = a.player.core.as_mut() else {
        return;
    };
    let notices = core.poll();
    if a.player.session.is_none() {
        return;
    }
    step_session(a, notices);
}

fn step_session(a: &mut SlintApp, notices: Vec<parabole_core::player::Notice>) {
    let SlintApp {
        player,
        core: AppCore {
            db, writer, worker, ..
        },
        ..
    } = a;
    let (Some(core), Some(s)) = (player.core.as_mut(), player.session.as_mut()) else {
        return;
    };
    let probe = embed::probe_with_metrics(core, !s.quality_saved);
    let input = TickInput {
        notices: &notices,
        time_pos: core.state().time_pos,
        duration: core.state().duration,
        paused: core.state().paused,
        now: Instant::now(),
    };
    let mut tail = None;
    let mut announce = None;
    let mut queue: VecDeque<TickAction> = tick::step(s, &input).into();
    while let Some(action) = queue.pop_front() {
        match action {
            TickAction::RecordFailure => quality::on_give_up(writer, s),
            TickAction::Quality => quality::on_tick(writer, &probe, s),
            TickAction::Reopen => {
                if core.play(&player.settings, &s.req).is_err() {
                    queue.extend(tick::reopen_failed(s, Instant::now()));
                }
            }
            TickAction::Announce(text) => announce = Some(text),
            TickAction::Send(cmd) => worker.send(*cmd),
            TickAction::ScrobbleStop => scrobble::stop(worker, s, true),
            TickAction::KeepAwake => s.keep_awake(core.state().paused),
            TickAction::Scrobble => scrobble::tick(worker, s, core.state().paused),
            TickAction::TrackMemory => {
                let (_, choice) = track_memory::tick(db, writer, &probe, s);
                if let Some(choice) = choice {
                    embed::apply_choice(core, &choice);
                }
            }
            TickAction::SwitchAlternate(id) => tail = Some(Tail::Switch(id)),
            TickAction::StopEmbedded => tail = Some(Tail::Stop),
        }
    }
    if let Some(text) = announce {
        a.toast(text);
    }
    match tail {
        Some(Tail::Stop) => return stop_embedded(a),
        Some(Tail::Switch(id)) => switch_to_alternate(a, id),
        None => {}
    }
    sync::push_with_probe(a, Some(&probe));
}

/// `play_now` false cancels (the player stops).
pub fn autonext_choice(a: &mut SlintApp, play_now: bool) {
    match a
        .player
        .session
        .as_mut()
        .and_then(|s| s.autonext_choice(play_now))
    {
        Some(NextChoice::Play(cmd)) => a.core.worker.send(*cmd),
        Some(NextChoice::Stop) => stop_embedded(a),
        None => {}
    }
}

/// When a live stream gives up for good, try the same channel from another source once
/// (see `ui/player/alternate.rs`).
pub(super) fn switch_to_alternate(a: &mut SlintApp, failed: i64) {
    let profile = a.profile();
    let smart = a
        .core
        .state
        .smart
        .then(|| a.smart_next_variant(failed))
        .flatten()
        .map(|r| (r.id, a.source_name(r.source_id).to_string()));
    let db = &a.core.db;
    let switch = pick_alternate(failed, profile, &mut a.player.switched_to, smart, || {
        db.alternates(profile, failed)
    });
    match switch {
        Some(Switch::Play {
            command,
            stream_id,
            source,
        }) => {
            a.toast(trying_text(&source));
            if let Some(s) = a.player.session.as_mut() {
                s.alt_until = Some(Instant::now() + ALTERNATE_GRACE);
            }
            a.player.pending_switch = Some((stream_id, source));
            a.core.worker.send(*command);
        }
        Some(Switch::Failed(msg)) => a.toast(msg),
        None => {}
    }
}

/// Go live: jump to the live edge (cache seek, or reload when little is buffered).
pub fn go_live(a: &mut SlintApp) {
    let ar = &mut a.player;
    if let (Some(core), Some(s)) = (ar.core.as_mut(), ar.session.as_mut())
        && s.is_live()
        && core.go_live(&ar.settings).is_ok()
    {
        s.attempt = 0;
        s.error = None;
    }
}

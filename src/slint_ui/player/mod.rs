//! Player area: embedded libmpv drawn into the Slint window. Spec: docs/slint-phase2.md.
mod carousel;
mod controls;
mod gl;
mod keys;
mod pip;
mod playback;
mod recovery;
mod sync;
mod video;

use super::state::{SlintApp, with_app};
use super::{AppWindow, StreamItem, TrackItem};
use parabole_core::playback::lifecycle::{Route, route};
use parabole_core::playback::session::Session;
use parabole_core::playback::zap::ZapBuffer;
use parabole_core::player::embed::MpvCore;
use parabole_core::player::{PlayerKind, PlayerSettings, TrackInfo};
use parabole_core::worker::{Command, Event, player_settings};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Per-area UI-thread state, stored in `SlintApp`.
#[derive(Default)]
pub struct PlayerArea {
    core: Option<MpvCore>,
    /// Why the embedded player can't be used (libmpv or GL failed); None while it works.
    init_error: Option<String>,
    /// The GL side is up: a frame can be rendered.
    video_ready: bool,
    settings: PlayerSettings,
    session: Option<Session>,
    zap: ZapBuffer,
    prev_stream: Option<i64>,
    /// Stream picked by the automatic source switch; it never switches again.
    switched_to: Option<i64>,
    /// (stream, source name) of an automatic switch waiting for mpv to load it.
    pending_switch: Option<(i64, String)>,
    /// External player offered once the stream gave up; probed on that transition only.
    recovery_ext: Option<PlayerKind>,
    recovery_probed: bool,
    fullscreen: bool,
    mini: bool,
    /// Window geometry to restore when leaving picture-in-picture.
    windowed: Option<pip::Geometry>,
    /// Polls the window until a fullscreen exit settles, then applies the PiP change.
    mini_timer: Option<Rc<slint::Timer>>,
    zap_items: Rc<slint::VecModel<StreamItem>>,
    zap_timer: slint::Timer,
    /// Stream ids behind `PlayerApi.pane-items`, same order.
    pane_ids: Vec<i64>,
    timer: slint::Timer,
    audio: Rc<slint::VecModel<TrackItem>>,
    subs: Rc<slint::VecModel<TrackItem>>,
    shown_tracks: Vec<TrackInfo>,
}

impl Drop for PlayerArea {
    fn drop(&mut self) {
        // Cmd+Q exits before GL teardown frees the render context; mpv_destroy would abort. The OS reclaims it.
        std::mem::forget(self.core.take());
    }
}

/// Registers this area's `PlayerApi` callbacks and the GL notifier. Called once from `run()`.
pub fn connect(win: &AppWindow) {
    controls::connect(win);
    keys::connect(win);
    pip::connect(win);
    recovery::connect(win);
    let pending = Arc::new(AtomicBool::new(false));
    let wake = Arc::clone(&pending);
    // Coalesces mpv wakeups: at most one poll is queued on the UI thread.
    let settings = with_app(|a| player_settings::load(&a.core.db)).unwrap_or_default();
    let core = MpvCore::new(&settings, move || {
        if !wake.swap(true, Ordering::AcqRel) {
            let pending = Arc::clone(&wake);
            let _ = slint::invoke_from_event_loop(move || {
                pending.store(false, Ordering::Release);
                with_app(playback::on_mpv_wakeup);
            });
        }
    });
    with_app(|a| sync::init_models(a, win));
    let core = match core {
        Ok(c) => c,
        Err(e) => return fail(format!("{e:#}")),
    };
    let mpv: *const libmpv2::Mpv = core.mpv();
    with_app(|a| a.player.core = Some(core));
    if let Err(e) = video::install(win, mpv, ready_later, fail_later) {
        // software renderer (no GL driver): mpv draws in its own window instead
        with_app(|a| {
            a.player
                .core
                .as_ref()
                .map(|c| c.mpv().set_property("vo", "gpu"))
        });
        fail(format!("{e}"));
    }
}

fn fail(reason: String) {
    with_app(|a| a.player.init_error = Some(reason));
}

fn ready_later() {
    let _ = slint::invoke_from_event_loop(|| {
        with_app(|a| a.player.video_ready = true);
    });
}

/// For use inside the rendering notifier: defers so it never runs inside a render pass.
fn fail_later(reason: String) {
    let _ = slint::invoke_from_event_loop(move || fail(reason));
}

/// Stops whatever is playing: the embedded session and any external player.
pub fn stop_all(a: &mut SlintApp) {
    if a.player.session.is_some() {
        playback::stop_embedded(a);
    }
    a.core.worker.send(Command::StopPlayer);
}

/// Sees every worker event first; return it to let the next area and core handle it too.
pub fn on_event(a: &mut SlintApp, ev: Event) -> Option<Event> {
    match route(ev, a.player.session.is_some()) {
        Route::Embed(play) => playback::on_embed_play(a, *play),
        Route::StopThenPass(ev) => {
            playback::stop_embedded(a);
            return Some(ev);
        }
        Route::Swallow => {}
        Route::Pass(ev) => return Some(ev),
    }
    None
}

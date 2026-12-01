//! Recovery buttons of a live stream that gave up: Retry in the built-in player, or an external one.
use super::super::state::{SlintApp, with_app};
use super::super::{AppWindow, PlayerApi};
use parabole_core::app::events::kind_name;
use parabole_core::playback::recovery::external_choice;
use parabole_core::playback::tick;
use parabole_core::player::{PlayerKind, PlayerSettings, find_binary};
use parabole_core::worker::{Command, player_settings};
use slint::ComponentHandle;
use std::time::Instant;

pub fn connect(win: &AppWindow) {
    let api = win.global::<PlayerApi>();
    api.on_retry(|| {
        with_app(retry);
    });
    api.on_play_external(|| {
        with_app(external);
    });
}

/// The external player to offer: VLC, else mpv, whichever is installed.
pub fn probe(settings: &PlayerSettings) -> Option<PlayerKind> {
    external_choice(|k| find_binary(k, settings).is_some())
}

/// Terminal live sessions only; the same request goes back through the same bounded retry flow.
fn retry(a: &mut SlintApp) {
    a.player.switched_to = None;
    a.player.pending_switch = None;
    let ar = &mut a.player;
    let (Some(core), Some(s)) = (ar.core.as_mut(), ar.session.as_mut()) else {
        return;
    };
    if !s.is_live() || s.error.is_none() || s.recovering(Instant::now()) {
        return;
    }
    s.restart();
    if core.play(&ar.settings, &s.req).is_err() {
        // a fresh budget always has a retry left, so this only queues the next attempt
        tick::reopen_failed(s, Instant::now());
    }
    super::sync::push(a);
}

/// Hands the same request to the external player; the embedded view only closes once it started.
fn external(a: &mut SlintApp) {
    a.player.settings = player_settings::load(&a.core.db);
    let ar = &a.player;
    let Some(s) = ar
        .session
        .as_ref()
        .filter(|s| s.is_live() && s.error.is_some())
    else {
        return;
    };
    let Some(kind) = probe(&ar.settings) else {
        a.toast("No external player found");
        return;
    };
    let (stream_id, text) = (
        s.stream_id,
        format!("Opening in {}…", kind_name(kind.clone())),
    );
    let launch = Command::LaunchRequest {
        req: s.req.clone(),
        kind,
        track: s.track.clone(),
        stream_id,
    };
    // the Playing event copies this into the playing channel
    a.core.play_req = stream_id;
    a.toast(text);
    a.core.worker.send(launch);
}

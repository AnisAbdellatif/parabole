//! `PlayerApi.key`: parses Slint keys into core `PlayerKey`s and runs the `KeyAction`s.
use super::super::state::{SlintApp, with_app};
use super::super::{Core, KeyHint, PlayerApi};
use super::{carousel, controls, playback};
use parabole_core::model::StreamRow;
use parabole_core::playback::carousel::position_of;
use parabole_core::playback::keys::{
    self, KeyAction, KeyCtx, PlayerKey, map_key, seek_target, volume_target,
};
use parabole_core::player::PlayerKind;
use parabole_core::text::MOD_LABEL;
use parabole_core::worker::Command;
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::time::Instant;

/// The parts of a Slint `KeyEvent` this module reads.
struct Pressed {
    text: String,
    /// Control or Cmd.
    cmd: bool,
}

pub fn connect(win: &super::super::AppWindow) {
    win.global::<PlayerApi>().on_key(|e| {
        let e = Pressed {
            text: e.text.to_string(),
            cmd: e.modifiers.control || e.modifiers.meta,
        };
        with_app(|a| handle(a, &e)).unwrap_or(false)
    });
    win.global::<PlayerApi>().on_pane_play(|i| {
        with_app(|a| {
            let id = usize::try_from(i)
                .ok()
                .and_then(|i| a.player.pane_ids.get(i).copied());
            if let Some(id) = id {
                zap_to_id(a, id);
            }
        });
    });
}

pub fn push_help(a: &SlintApp) {
    let live = a.player.session.as_ref().is_some_and(|s| s.is_live());
    if let Some(w) = a.win.upgrade() {
        let rows: Vec<KeyHint> = keys::help(live, MOD_LABEL)
            .into_iter()
            .map(|r| KeyHint {
                keys: r.keys.into(),
                action: r.action.into(),
            })
            .collect();
        w.global::<PlayerApi>()
            .set_help_keys(ModelRc::new(VecModel::from(rows)));
    }
}

fn parse(text: &str) -> Option<PlayerKey> {
    let named = [
        (Key::UpArrow, PlayerKey::Up),
        (Key::DownArrow, PlayerKey::Down),
        (Key::LeftArrow, PlayerKey::Left),
        (Key::RightArrow, PlayerKey::Right),
        (Key::PageUp, PlayerKey::PageUp),
        (Key::PageDown, PlayerKey::PageDown),
        (Key::Escape, PlayerKey::Escape),
        (Key::Return, PlayerKey::Return),
        (Key::Backspace, PlayerKey::Backspace),
    ];
    if let Some((_, key)) = named
        .iter()
        .find(|(k, _)| text == char::from(*k).to_string())
    {
        return Some(*key);
    }
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(PlayerKey::Char(c)),
        _ => None,
    }
}

fn play_embedded(a: &mut SlintApp, stream_id: i64) {
    a.core.worker.send(Command::Play {
        profile: a.profile(),
        stream_id,
        kind: Some(PlayerKind::Embedded),
    });
}

/// Next row `step` away from the playing one in the current list (wraps, skips series rows).
fn neighbor_row(a: &SlintApp, step: isize) -> Option<(usize, StreamRow)> {
    let playing = a.player.session.as_ref()?.stream_id?;
    keys::neighbor_row(playing, step, a.streams.row_count(), |i| a.streams.row(i))
}

fn select_row(a: &SlintApp, i: usize) {
    if let Some(w) = a.win.upgrade() {
        w.global::<Core>().set_cursor(i as i32);
    }
}

/// Every channel change goes through here: select the row, open the carousel, play.
fn zap_to_row(a: &mut SlintApp, i: usize, stream_id: i64) {
    select_row(a, i);
    carousel::show(a, i);
    play_embedded(a, stream_id);
}

fn zap(a: &mut SlintApp, step: isize) {
    if let Some((i, row)) = neighbor_row(a, step) {
        zap_to_row(a, i, row.id);
    }
}

fn zap_to_id(a: &mut SlintApp, stream_id: i64) {
    let at = position_of(stream_id, a.streams.row_count(), |i| a.streams.row(i));
    match at {
        Some(i) => zap_to_row(a, i, stream_id),
        None => play_embedded(a, stream_id),
    }
}

pub fn zap_to_number(a: &mut SlintApp, n: i64) {
    match keys::row_for_number(n, a.streams.row_count(), |i| a.streams.row(i)) {
        Some((i, row)) => zap_to_row(a, i, row.id),
        None => a.toast(format!("No live channel {n}")),
    }
}

fn seek_by(a: &SlintApp, delta: f64) {
    if let Some(c) = a.player.core.as_ref()
        && let (Some(pos), Some(dur)) = (c.state().time_pos, c.state().duration)
    {
        c.seek_to(seek_target(pos, dur, delta));
    }
}

fn volume_by(a: &mut SlintApp, delta: f64) {
    if let Some(c) = a.player.core.as_mut() {
        let v = volume_target(c.state().volume, delta);
        c.set_volume(v);
    }
}

fn handle(a: &mut SlintApp, e: &Pressed) -> bool {
    let Some(w) = a.win.upgrade() else {
        return false;
    };
    if a.player.session.is_none() {
        return false;
    }
    let Some(key) = parse(&e.text) else {
        return false;
    };
    let ctx = KeyCtx {
        cmd: e.cmd,
        focused: a.player.fullscreen || a.player.mini || w.global::<PlayerApi>().get_hover(),
        fullscreen: a.player.fullscreen,
        mini: a.player.mini,
        typing_number: a.player.zap.text().is_some(),
        has_prev_channel: a.player.prev_stream.is_some(),
    };
    let Some(action) = map_key(&ctx, key) else {
        return false;
    };
    run(a, action);
    super::sync::push(a);
    true
}

fn run(a: &mut SlintApp, action: KeyAction) {
    match action {
        KeyAction::Zap(step) => zap(a, step),
        KeyAction::GoLive => playback::go_live(a),
        KeyAction::ZapDigit(c) => {
            a.player.zap.push(c, Instant::now());
            carousel::show_playing(a);
        }
        KeyAction::ZapCancel => a.player.zap.cancel(),
        KeyAction::ZapCommit => {
            if let Some(n) = a.player.zap.take() {
                zap_to_number(a, n);
            }
        }
        KeyAction::PrevChannel => {
            if let Some(prev) = a.player.prev_stream {
                carousel::show_id(a, prev);
                play_embedded(a, prev);
            }
        }
        KeyAction::LeaveFullscreen => controls::set_fullscreen(a, false),
        KeyAction::LeaveMini => controls::set_mini(a, false),
        KeyAction::TogglePause => {
            if let Some(c) = a.player.core.as_mut() {
                let paused = c.state().paused;
                c.set_paused(!paused);
            }
        }
        KeyAction::ToggleMute => controls::toggle_mute(a),
        KeyAction::ToggleMini => controls::toggle_mini(a),
        KeyAction::ToggleStats => controls::toggle_stats(a),
        KeyAction::ToggleFullscreen => controls::toggle_fullscreen(a),
        KeyAction::Seek(delta) => seek_by(a, delta),
        KeyAction::Volume(delta) => volume_by(a, delta),
    }
}

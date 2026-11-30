//! Worker events, drained on the UI thread (mirrors `ui/events.rs`).
use super::Core;
use super::state::{SlintApp, with_app};
use parabole_core::app::events::{UiEffect, reduce};
use slint::ComponentHandle;

pub fn drain() {
    with_app(|a| {
        while let Ok(ev) = a.core.worker.rx.try_recv() {
            let Some(ev) = super::dialogs::on_event(a, ev) else {
                continue;
            };
            let Some(ev) = super::palette::on_event(a, ev) else {
                continue;
            };
            let Some(ev) = super::player::on_event(a, ev) else {
                continue;
            };
            let Some(ev) = super::browse::on_event(a, ev) else {
                continue;
            };
            let Some(ev) = super::sports::on_event(a, ev) else {
                continue;
            };
            for effect in reduce(&mut a.core, ev) {
                apply(a, effect);
            }
        }
    });
}

fn apply(a: &mut SlintApp, effect: UiEffect) {
    match effect {
        UiEffect::ReloadSources => a.reload_sources(),
        UiEffect::PushStatus => a.push_status(),
        UiEffect::Toast(text) => a.toast(text),
        UiEffect::RefreshEpg => super::epg::refresh(a),
        UiEffect::NowPlaying { title, kind } => {
            a.streams.set_playing(a.core.playing_id);
            set_playing(a, &title, kind);
            super::epg::push_player(a);
        }
        UiEffect::ScanStatus(s) => super::browse::scan::on_status(a, s),
        UiEffect::Quit => {
            let _ = slint::quit_event_loop();
        }
    }
}

fn set_playing(a: &SlintApp, title: &str, kind: &str) {
    if let Some(w) = a.win.upgrade() {
        let core = w.global::<Core>();
        core.set_playing_title(title.into());
        core.set_playing_kind(kind.into());
    }
}

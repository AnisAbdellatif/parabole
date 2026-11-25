//! Sports tab: asks the worker for matches, shows them, refreshes while live.
mod push;
use parabole_core::epg::format;
use parabole_core::sports::view::state::{SportsState, Update};

use super::state::{SlintApp, with_app};
use super::{AppWindow, BrowseApi, Core, SportsApi};
use parabole_core::worker::Event;
use parabole_core::worker::sports_settings::SportsSettings;
use push::push;
use slint::{ComponentHandle, Model};
use std::time::Duration;

const TICK: Duration = Duration::from_secs(60);

pub struct SportsArea {
    pub open: bool,
    pub state: SportsState,
    timer: slint::Timer,
}

impl SportsArea {
    pub fn new(settings: SportsSettings) -> Self {
        Self {
            open: false,
            state: SportsState::new(settings),
            timer: Default::default(),
        }
    }
}

fn local_tz() -> chrono::Local {
    chrono::Local
}

fn now() -> i64 {
    format::now_secs()
}

fn clear_search(a: &SlintApp) {
    if let Some(w) = a.win.upgrade() {
        w.global::<SportsApi>().set_search("".into());
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<SportsApi>();
    api.on_row_selected(|i| {
        with_app(|a| {
            a.sports.state.select_row(i, now(), &local_tz());
            push(a);
        });
    });
    api.on_sport_picked(|i| {
        with_app(|a| {
            if a.sports.state.pick_sport(i) {
                clear_search(a);
                request(a);
            }
        });
    });
    api.on_search_edited(|text| {
        with_app(|a| {
            a.sports.state.set_search(&text);
            push(a);
        });
    });
    api.on_filter_picked(|i| {
        with_app(|a| {
            a.sports.state.set_filter(i);
            push(a);
        });
    });
    api.on_day_step(|d| {
        with_app(|a| {
            a.sports.state.step_day(d);
            push(a);
        });
    });
    api.on_channel_clicked(|i| {
        with_app(|a| {
            let Some(w) = a.win.upgrade() else { return };
            let ch = usize::try_from(i)
                .ok()
                .and_then(|i| w.global::<SportsApi>().get_channels().row_data(i));
            if let Some(ch) = ch.filter(|c| !c.header) {
                super::browse::copy_text(a, &ch.channel, "Channel name copied");
            }
        });
    });
    api.on_refresh(|| {
        with_app(request);
    });
}

pub fn open(a: &mut SlintApp) {
    if !a.sports.state.settings.enabled {
        return;
    }
    a.sports.open = true;
    if let Some(w) = a.win.upgrade() {
        w.global::<Core>().set_tab(3);
        w.global::<BrowseApi>().set_sidebar_focus(false);
    }
    push(a);
    request(a);
    a.sports.timer.start(slint::TimerMode::Repeated, TICK, || {
        with_app(|a| {
            if a.sports.open && a.sports.state.wants_tick(now()) {
                request(a);
            }
        });
    });
}

pub fn leave(a: &mut SlintApp) {
    a.sports.open = false;
    a.sports.timer.stop();
}

pub fn apply_settings(a: &mut SlintApp, s: SportsSettings) {
    let enabled = s.enabled;
    if a.sports.state.apply_settings(s) {
        clear_search(a);
    }
    if let Some(w) = a.win.upgrade() {
        w.global::<Core>().set_sports_enabled(enabled);
    }
    if !a.sports.open {
        return;
    }
    if enabled {
        request(a);
    } else {
        super::callbacks::switch_tab(a, a.state.tab as i32);
    }
}

pub fn on_event(a: &mut SlintApp, ev: Event) -> Option<Event> {
    let Event::Sports(u) = ev else {
        return Some(ev);
    };
    match a.sports.state.on_update(u, now()) {
        Update::Ignored { reload } => {
            if reload {
                request(a);
            }
        }
        Update::Applied => push(a),
    }
    None
}

fn request(a: &mut SlintApp) {
    let cmd = a.sports.state.request();
    a.worker.send(cmd);
    push(a);
}

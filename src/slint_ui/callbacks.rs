//! Core callbacks -> app logic. Every handler borrows the app through `with_app`.
use super::state::{SlintApp, with_app};
use super::{AppWindow, Core};
use parabole_core::app::nav::Tab;
use parabole_core::app::state::Sel;
use slint::ComponentHandle;
use std::time::Duration;

const SEARCH_DELAY: Duration = Duration::from_millis(150);

fn reset_cursor(a: &SlintApp) {
    if let Some(w) = a.win.upgrade() {
        w.global::<Core>().set_cursor(0);
    }
}

fn reset_search_ui(a: &mut SlintApp) {
    a.search_timer.stop();
    if let Some(w) = a.win.upgrade() {
        w.global::<Core>().set_search_text("".into());
    }
}

pub(crate) fn clear_search(a: &mut SlintApp) {
    a.core.clear_search();
    reset_search_ui(a);
}

pub(crate) fn select(a: &mut SlintApp, sel: Sel) {
    super::epg::grid::close(a);
    a.core.select(sel);
    reset_search_ui(a);
    reset_cursor(a);
    super::browse::close_series(a);
    a.push_sidebar();
    a.reload_streams();
}

pub(crate) fn switch_tab(a: &mut SlintApp, i: i32) {
    super::epg::grid::close(a);
    let tab = Tab::from_index(i);
    if tab == Tab::Sports {
        a.core.enter_sports();
        super::sports::open(a);
        return;
    }
    super::sports::leave(a);
    a.core.switch_tab(tab);
    reset_cursor(a);
    super::browse::close_series(a);
    if let Some(w) = a.win.upgrade() {
        w.global::<Core>().set_tab(tab.index());
        w.global::<super::BrowseApi>().set_sidebar_focus(false);
    }
    a.reload_categories();
}

pub fn connect(win: &AppWindow) {
    let core = win.global::<Core>();
    core.on_tab_selected(|i| {
        with_app(|a| switch_tab(a, i));
    });
    core.on_profile_selected(|i| {
        with_app(|a| {
            super::epg::grid::close(a);
            a.core.select_profile(i);
            reset_search_ui(a);
            super::browse::close_series(a);
            a.push_profiles();
            a.reload_sources();
        });
    });
    core.on_source_selected(|i| {
        with_app(|a| {
            super::epg::grid::close(a);
            a.core.select_source(i);
            reset_search_ui(a);
            reset_cursor(a);
            super::browse::close_series(a);
            a.reload_categories();
        });
    });
    core.on_search_edited(|s| {
        with_app(|a| {
            a.core.search_edited(&s);
            a.search_timer
                .start(slint::TimerMode::SingleShot, SEARCH_DELAY, || {
                    with_app(|a| {
                        a.core.apply_search();
                        super::browse::close_series(a);
                        reset_cursor(a);
                        a.reload_streams();
                    });
                });
        });
    });
    core.on_search_cleared(|| {
        with_app(|a| {
            clear_search(a);
            a.reload_streams();
        });
    });
    core.on_sidebar_selected(|id| {
        with_app(|a| {
            if super::browse::scan::action(a, &id) {
                return;
            }
            if let Some(sel) = Sel::from_id(&id) {
                select(a, sel);
            }
        });
    });
    core.on_stream_activated(|i| {
        with_app(|a| {
            super::browse::activate(a, i as usize);
        });
    });
    core.on_favorite_toggled(|i| {
        with_app(|a| {
            super::browse::row_action(a, i as usize, super::browse::RowAction::ToggleFavorite);
        });
    });
    core.on_toast_dismissed(|id| {
        with_app(|a| a.remove_toast(id));
    });
    core.on_stop_playback(|| {
        with_app(super::player::stop_all);
    });
}

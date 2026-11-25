//! Hero banner: tracks the focused row, looks up backdrop/colour/info and pushes `HeroExtra`.
//! What it says (meta line, Play/Resume label, backdrop choice) is core's: `browse::hero`.
use super::details;
use crate::slint_ui::images::Size;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, HeroExtra};
use parabole_core::browse::hero::{hero_view, shows_hero};
use parabole_core::model::StreamRow;
use slint::{ComponentHandle, Timer, TimerMode};
use std::time::Duration;

const SETTLE: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct HeroState {
    focus: Option<usize>,
    timer: Timer,
}

fn build(a: &SlintApp, idx: usize, row: &StreamRow) -> Option<HeroExtra> {
    let key = (row.source_id, row.media, row.key.clone());
    let v = hero_view(row, a.core.browse.info.cached(&key))?;
    let mut h = HeroExtra {
        index: idx as i32,
        ..Default::default()
    };
    if let Some(img) = v.backdrop_url.and_then(|u| a.images.get(u, Size::Backdrop)) {
        h.backdrop = img;
        h.has_backdrop = true;
    }
    h.meta = v.meta.into();
    h.plot = v.plot.into();
    h.action = v.action.into();
    Some(h)
}

/// Re-pushes the hero for the current focus (image or info arrived, list changed).
pub fn push(a: &SlintApp) {
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let hero = a
        .browse
        .hero
        .focus
        .and_then(|i| a.streams.row(i).map(|r| (i, r)))
        .and_then(|(i, r)| build(a, i, &r))
        .unwrap_or(HeroExtra {
            index: -1,
            ..Default::default()
        });
    win.global::<BrowseApi>().set_hero(hero);
}

/// Focus moved to `idx`; provider info is requested once it stays put for `SETTLE`.
pub fn focus(a: &mut SlintApp, idx: i32) {
    a.browse.hero.focus = usize::try_from(idx).ok();
    push(a);
    if a.browse.hero.focus.is_some() {
        a.browse
            .hero
            .timer
            .start(TimerMode::SingleShot, SETTLE, || {
                with_app(settle);
            });
    }
}

fn settle(a: &mut SlintApp) {
    let row = a.browse.hero.focus.and_then(|i| a.streams.row(i));
    if let Some(row) = row.filter(shows_hero) {
        details::request(a, &(row.source_id, row.media, row.key));
    }
}

/// The row model was replaced: rebuild for the same index.
pub fn rows_reset(a: &mut SlintApp) {
    if let Some(i) = a.browse.hero.focus {
        focus(a, i as i32);
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_hero_focused(|i| {
        Timer::single_shot(Duration::ZERO, move || {
            with_app(|a| focus(a, i));
        });
    });
    api.on_hero_details(|i| {
        with_app(|a| super::row_action(a, i as usize, super::RowAction::Info));
    });
}

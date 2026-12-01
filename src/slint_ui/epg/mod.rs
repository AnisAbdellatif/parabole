//! TV guide: now-line on live rows, per-channel guide panel, player now-line.
pub mod grid;
pub mod guide;
mod guide_pick;
use parabole_core::epg::{format, view};

use super::PlayerApi;
use super::state::{SlintApp, with_app};
use parabole_core::model::{NowNext, StreamRow};
use slint::ComponentHandle;
use std::collections::HashMap;
use std::time::Duration;

const TICK: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct EpgArea {
    timer: slint::Timer,
    grid: grid::GridState,
}

/// Now/next for the live rows; DB errors give an empty map (the line is a hint).
pub fn row_epg(a: &SlintApp, rows: &[StreamRow]) -> HashMap<i64, NowNext> {
    view::now_next_for(&a.core.db, rows, format::now_secs())
}

pub fn refresh(a: &mut SlintApp) {
    let rows: Vec<StreamRow> = (0..a.streams.len())
        .filter_map(|i| a.streams.row(i))
        .collect();
    let map = row_epg(a, &rows);
    a.streams.refresh_epg(map);
    push_player(a);
    guide::push(a);
    grid::push(a);
}

/// Sets the player's "title · N min left" line for the playing live stream.
pub fn push_player(a: &SlintApp) {
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let line = a
        .core
        .playing_id
        .map(|id| view::player_line(&a.core.db, id, format::now_secs()))
        .unwrap_or_default();
    win.global::<PlayerApi>().set_epg_now(line.into());
}

pub fn install(a: &mut SlintApp) {
    grid::connect(a);
    a.epg.timer.start(slint::TimerMode::Repeated, TICK, || {
        with_app(refresh);
    });
}

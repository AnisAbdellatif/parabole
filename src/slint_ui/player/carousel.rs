//! Zap carousel: the rows around a channel, open for 2 s after a zap.
use super::super::PlayerApi;
use super::super::StreamItem;
use super::super::state::{SlintApp, with_app};
use parabole_core::model::StreamRow;
use parabole_core::playback::carousel::{indices, pane_rows, position_of};
use parabole_core::text::initials;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::time::Duration;

const OPEN_FOR: Duration = Duration::from_secs(2);
fn item(a: &SlintApp, r: &StreamRow, current: bool) -> StreamItem {
    let logo = r
        .logo
        .as_deref()
        .and_then(|u| a.images.get(u, crate::slint_ui::images::Size::Logo));
    StreamItem {
        name: r.name.as_str().into(),
        meta: r.num.map(|n| n.to_string()).unwrap_or_default().into(),
        initials: initials(&r.name).into(),
        has_logo: logo.is_some(),
        logo: logo.unwrap_or_default(),
        playing: current,
        ..Default::default()
    }
}

/// Opens the carousel centred on list row `center`.
pub fn show(a: &mut SlintApp, center: usize) {
    let n = a.streams.row_count() as isize;
    if n == 0 {
        return;
    }
    let items: Vec<StreamItem> = indices(center, n as usize)
        .into_iter()
        .filter_map(|(i, current)| a.streams.row(i).map(|r| item(a, &r, current)))
        .collect();
    a.player.zap_items.set_vec(items);
    set_open(a, true);
    a.player
        .zap_timer
        .start(slint::TimerMode::SingleShot, OPEN_FOR, || {
            with_app(close);
        });
}

pub fn show_id(a: &mut SlintApp, stream_id: i64) {
    if let Some(i) = position_of(stream_id, a.streams.row_count(), |i| a.streams.row(i)) {
        show(a, i);
    }
}

/// Opens it around the channel that is playing (digit entry).
pub fn show_playing(a: &mut SlintApp) {
    if let Some(id) = a.player.session.as_ref().and_then(|s| s.stream_id) {
        show_id(a, id);
    }
}

pub fn close(a: &mut SlintApp) {
    a.player.zap_timer.stop();
    set_open(a, false);
}

fn set_open(a: &SlintApp, open: bool) {
    if let Some(w) = a.win.upgrade() {
        w.global::<PlayerApi>().set_zap_open(open);
    }
}

/// Rebuilds the docked pane's channel list around the playing row; empty unless live.
pub fn fill_pane(a: &mut SlintApp) {
    let playing = a
        .player
        .session
        .as_ref()
        .filter(|s| s.is_live())
        .and_then(|s| s.stream_id);
    let pane = pane_rows(playing, a.streams.row_count(), |i| a.streams.row(i));
    let rows = pane.rows;
    let items: Vec<StreamItem> = rows
        .iter()
        .map(|r| item(a, r, Some(r.id) == playing))
        .collect();
    a.player.pane_ids = rows.iter().map(|r| r.id).collect();
    if let Some(w) = a.win.upgrade() {
        let api = w.global::<PlayerApi>();
        // a fresh model each time, so the pane's `changed items` re-centres the list
        api.set_pane_items(ModelRc::new(VecModel::from(items)));
        api.set_pane_current(pane.current);
    }
}

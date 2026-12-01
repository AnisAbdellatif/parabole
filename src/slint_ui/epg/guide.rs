//! Guide panel for one channel.
use super::guide_pick;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, GuideItem};
use parabole_core::epg::format::now_secs;
use parabole_core::epg::view::{OpenGuide, guide_view};
use parabole_core::model::StreamRow;
use slint::{ComponentHandle, ModelRc, VecModel};

pub fn open(a: &mut SlintApp, row: &StreamRow) {
    a.core.guide = Some(OpenGuide::new(row));
    push(a);
}

pub fn close(a: &mut SlintApp) {
    a.core.guide = None;
    push(a);
}

/// Mirrors the open guide into `BrowseApi`; no-op while closed.
pub fn push(a: &SlintApp) {
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let api = win.global::<BrowseApi>();
    let Some(g) = &a.core.guide else {
        api.set_guide_open(false);
        return;
    };
    let v = guide_view(&a.core.db, g, now_secs());
    let first = v.scroll_to as i32;
    let items: Vec<GuideItem> = v
        .items
        .into_iter()
        .map(|e| GuideItem {
            time: e.time.into(),
            progress: e.progress,
            now: e.now,
            descr: e.descr.into(),
            title: e.title.into(),
        })
        .collect();
    api.set_guide_title(v.title.into());
    api.set_guide(ModelRc::new(VecModel::from(items)));
    api.set_guide_scroll_to(first);
    api.set_guide_picking(v.picking);
    api.set_guide_has_link(v.has_link);
    api.set_guide_notice(v.notice.into());
    api.set_guide_open(true);
}

pub fn connect(win: &AppWindow) {
    win.global::<BrowseApi>().on_guide_closed(|| {
        with_app(close);
    });
    guide_pick::connect(win);
}

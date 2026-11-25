//! Movie/series details window wiring (the info cache and its state machine are core's:
//! `browse::info_store`). Ports `ui/details_view.rs`.
use crate::slint_ui::images::Size;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, FieldItem, InfoView};
use parabole_core::browse::info_store::{InfoKey, InfoState, InfoViewData};
use parabole_core::model::{MediaInfo, MediaKind, Meta, SourceId, StreamRow};
use slint::{ComponentHandle, ModelRc, VecModel};

/// Sends `LoadInfo` once per key; only Xtream sources have details.
pub fn request(a: &mut SlintApp, key: &InfoKey) {
    if let Some(cmd) = a.core.browse.info.request(&a.core.sources, key) {
        a.core.worker.send(cmd);
    }
}

/// Sends `LoadMeta` once per movie/series key, for every source kind.
pub fn request_meta(a: &mut SlintApp, key: &InfoKey) {
    if let Some(cmd) = a.core.browse.info.request_meta(key) {
        a.core.worker.send(cmd);
    }
}

pub fn meta_loaded(
    a: &mut SlintApp,
    source: SourceId,
    media: MediaKind,
    key: String,
    meta: Option<Meta>,
) {
    a.core.browse.info.meta_loaded((source, media, key), meta);
    push(a);
    super::series::push(a);
}

pub fn open(a: &mut SlintApp, row: &StreamRow) {
    let key = a.core.browse.info.open_row(row);
    request(a, &key);
    request_meta(a, &key);
    push(a);
}

pub fn close(a: &mut SlintApp) -> bool {
    let was = a.core.browse.info.close();
    push(a);
    was
}

pub fn loaded(
    a: &mut SlintApp,
    source: SourceId,
    media: MediaKind,
    key: String,
    result: Result<MediaInfo, String>,
) {
    if let Some(text) = a.core.browse.info.loaded((source, media, key), result) {
        a.toast(text);
    }
    push(a);
    super::series::push(a);
    super::hero::push(a);
}

/// A poster finished loading: redraw whichever info views show it.
pub fn poster_ready(a: &mut SlintApp, url: &str) {
    if a.core.browse.info.poster_shown(url) {
        push(a);
        super::series::push(a);
    }
}

/// The core view as the Slint struct; `state` is passed so the series page can override it.
pub fn to_view(a: &SlintApp, d: InfoViewData, state: InfoState) -> InfoView {
    let fields: Vec<FieldItem> = d
        .fields
        .into_iter()
        .map(|(l, v)| FieldItem {
            label: l.into(),
            value: v.into(),
        })
        .collect();
    let poster = d.poster_url.and_then(|u| a.images.get(&u, Size::Poster));
    InfoView {
        state: match state {
            InfoState::Idle => 0,
            InfoState::Loading => 1,
            InfoState::Ready => 2,
            InfoState::Failed => 3,
        },
        has_poster: poster.is_some(),
        poster: poster.unwrap_or_default(),
        fields: ModelRc::new(VecModel::from(fields)),
    }
}

/// `fallback_poster` is used when neither the online details nor the provider have a cover.
fn view(a: &SlintApp, key: &InfoKey, fallback_poster: Option<&str>) -> InfoView {
    let d = a.core.browse.info.view(key, fallback_poster);
    let state = d.state;
    to_view(a, d, state)
}

pub fn push(a: &SlintApp) {
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let api = win.global::<BrowseApi>();
    match &a.core.browse.info.open {
        Some(o) => {
            api.set_details_title(o.title.as_str().into());
            api.set_details(view(a, &o.key, o.logo.as_deref()));
            api.set_details_open(true);
        }
        None => api.set_details_open(false),
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_details_closed(|| {
        with_app(close);
    });
    api.on_details_retry(|| {
        with_app(|a| {
            let Some(key) = a.core.browse.info.retry() else {
                return;
            };
            request(a, &key);
            push(a);
        });
    });
}

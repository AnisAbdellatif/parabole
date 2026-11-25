//! Browse area. Ownership and spec: docs/slint-phase2.md.
mod details;
mod edit;
mod effects;
mod empty;
mod filters;
mod grid;
mod groups;
mod hero;
mod menu;
pub mod scan;
mod series;
mod sidebar;
mod smart;

use super::state::{SlintApp, with_app};
use super::{AppWindow, BrowseApi, EditCat, EditGroup, EpisodeItem, MenuEntry, SideRow};
pub use effects::{RowAction, run as row_action};
pub use grid::GridModel;
use parabole_core::app::state::Sel;
use parabole_core::browse::row_menu::{MenuItem, MenuKind};
use parabole_core::browse::sidebar::SideRowView;
use parabole_core::worker::Event;
pub use series::open as open_series;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Per-area UI-thread state, stored in `SlintApp`.
#[derive(Default)]
pub struct BrowseArea {
    pub side_rows: Rc<VecModel<SideRow>>,
    pub side_view: RefCell<Vec<SideRowView>>,
    pub edit_cats: Rc<VecModel<EditCat>>,
    pub edit_groups: Rc<VecModel<EditGroup>>,
    pub menu_sel: Option<Sel>,
    pub menu_row: Option<usize>,
    pub series_timer: slint::Timer,
    pub episodes: Rc<VecModel<EpisodeItem>>,
    pub hero: hero::HeroState,
    pub grid: Rc<GridModel>,
    pub cta: Cell<Option<parabole_core::browse::empty::Cta>>,
    pub group_ctx: Option<groups::GroupCtx>,
    clipboard: Option<arboard::Clipboard>,
}

/// Registers this area's `BrowseApi` callbacks. Called once from `run()`.
pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    with_app(|a| {
        api.set_side_rows(ModelRc::from(a.browse.side_rows.clone()));
        api.set_edit_cats(ModelRc::from(a.browse.edit_cats.clone()));
        api.set_edit_groups(ModelRc::from(a.browse.edit_groups.clone()));
        api.set_episodes(ModelRc::from(a.browse.episodes.clone()));
        a.browse.grid.attach(a.streams.clone());
        a.streams.set_grid(&a.browse.grid);
        api.set_grid_rows(ModelRc::from(a.browse.grid.clone()));
        a.streams.set_image_hook(Rc::new(|url| {
            let url = url.to_owned();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                with_app(|a| {
                    details::poster_ready(a, &url);
                    hero::push(a);
                });
            });
        }));
        a.streams.set_reset_hook(Rc::new(|| {
            slint::Timer::single_shot(std::time::Duration::ZERO, || {
                with_app(hero::rows_reset);
            });
        }));
    });
    api.on_grid_cols_changed(|n| {
        with_app(|a| a.browse.grid.set_cols(n.max(1) as usize));
    });
    api.on_tile_hide_toggled(|i| {
        with_app(|a| effects::run(a, i as usize, RowAction::ToggleHidden));
    });
    details::connect(win);
    hero::connect(win);
    series::connect(win);
    empty::connect(win);
    edit::connect(win);
    sidebar::connect(win);
    filters::connect(win);
    menu::connect(win);
}

fn menu_model(items: Vec<MenuItem>) -> ModelRc<MenuEntry> {
    let v: Vec<MenuEntry> = items
        .into_iter()
        .map(|m| MenuEntry {
            id: m.id.into(),
            label: m.label.into(),
            kind: match m.kind {
                MenuKind::Item => 0,
                MenuKind::Header => 1,
                MenuKind::Separator => 2,
            },
        })
        .collect();
    ModelRc::new(VecModel::from(v))
}

pub fn close_series(a: &mut SlintApp) {
    series::close(a);
}

pub fn activate(a: &mut SlintApp, idx: usize) {
    effects::run(a, idx, RowAction::Activate);
}

/// Sees every worker event first; return it to let the next area and core handle it too.
pub fn on_event(a: &mut SlintApp, ev: Event) -> Option<Event> {
    match ev {
        Event::UrlReady(url) => {
            copy_url(a, &url);
            None
        }
        Event::InfoLoaded {
            source,
            media,
            key,
            result,
        } => {
            details::loaded(a, source, media, key, result);
            None
        }
        Event::MetaLoaded {
            source,
            media,
            key,
            meta,
        } => {
            details::meta_loaded(a, source, media, key, meta);
            None
        }
        Event::SeriesLoaded {
            source,
            key,
            result,
        } => {
            series::loaded(a, source, &key, result);
            None
        }
        ev => Some(ev),
    }
}

fn copy_url(a: &mut SlintApp, url: &str) {
    copy_text(a, url, "Stream URL copied");
}

pub(crate) fn copy_text(a: &mut SlintApp, text: &str, done: &str) {
    if a.browse.clipboard.is_none() {
        a.browse.clipboard = arboard::Clipboard::new().ok();
    }
    let ok = a
        .browse
        .clipboard
        .as_mut()
        .is_some_and(|c| c.set_text(text).is_ok());
    a.toast(if ok {
        done
    } else {
        "Could not copy to the clipboard"
    });
}

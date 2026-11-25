//! Sort selector and search-filter chips wiring (the rules are core's: `browse::header`).
use super::effects::write;
use super::menu_model;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, ChipItem};
use parabole_core::browse::header::{HeaderCtx, chip_click, header_view, sort_picked};
use slint::{ComponentHandle, ModelRc, VecModel};

fn header_ctx(a: &SlintApp) -> HeaderCtx<'_> {
    HeaderCtx {
        tab: a.core.state.tab,
        sel: a.core.state.sel.as_ref(),
        search: &a.core.search_applied,
        source: a.core.state.source,
        sources: &a.core.sources,
        sort: a.core.browse.sort,
        filter: &a.core.browse.filter,
    }
}

impl SlintApp {
    /// Pushes sort selector, chips and the grid/list switch.
    pub fn push_browse_header(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let v = header_view(&header_ctx(self));
        let api = win.global::<BrowseApi>();
        api.set_grid_view(v.grid_view);
        api.set_sort_visible(v.sort_visible);
        api.set_sort_label(v.sort_label.into());
        api.set_sort_items(menu_model(v.sort_items));
        let chips: Vec<ChipItem> = v
            .chips
            .into_iter()
            .map(|c| ChipItem {
                id: c.id.into(),
                label: c.label.into(),
                on: c.on,
            })
            .collect();
        api.set_chips(ModelRc::new(VecModel::from(chips)));
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_sort_picked(|id| {
        with_app(|a| {
            if let Some(job) = sort_picked(&header_ctx(a), a.profile(), &id) {
                write(a, job);
            }
        });
    });
    api.on_chip_clicked(|id| {
        with_app(|a| {
            if chip_click(&mut a.core.browse.filter, &id) {
                a.reload_streams();
            }
        });
    });
}

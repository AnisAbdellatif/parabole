//! Empty-state message wiring (the decision table is core's: `browse::empty`).
use super::groups::request_dialog;
use crate::slint_ui::callbacks::clear_search;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi};
use parabole_core::browse::empty::{Cta, EmptyCtx, empty_content, failed_sources};
use parabole_core::worker::Command;
use slint::ComponentHandle;

impl SlintApp {
    pub fn push_empty(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let c = &self.core;
        let v = empty_content(&EmptyCtx {
            tab: c.state.tab,
            sources: &c.sources,
            search: &c.search_applied,
            sel: c.state.sel.as_ref(),
            categories: &c.categories,
            refreshing: &c.refreshing,
        });
        let api = win.global::<BrowseApi>();
        api.set_empty_title(v.title.into());
        api.set_empty_body(v.body.into());
        api.set_empty_cta(v.cta.map_or("", |(l, _)| l).into());
        api.set_empty_busy(v.busy);
        self.browse.cta.set(v.cta.map(|(_, a)| a));
    }
}

pub fn connect(win: &AppWindow) {
    win.global::<BrowseApi>().on_empty_cta_clicked(|| {
        with_app(|a| match a.browse.cta.get() {
            Some(Cta::ClearSearch) => {
                clear_search(a);
                a.reload_streams();
            }
            Some(Cta::Retry) => {
                let failed = failed_sources(&a.core.sources, &a.core.refreshing);
                for id in failed.map(|s| s.id).collect::<Vec<_>>() {
                    a.core.worker.send(Command::Refresh(id));
                }
            }
            Some(Cta::ManageSources) => request_dialog(a, "sources"),
            None => {}
        });
    });
}

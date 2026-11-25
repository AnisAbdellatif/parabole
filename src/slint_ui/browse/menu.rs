//! Row context menu wiring (the entries and ids are core's: `browse::row_menu`).
use super::effects::run;
use super::menu_model;
use crate::slint_ui::state::with_app;
use crate::slint_ui::{AppWindow, BrowseApi};
use parabole_core::browse::row_menu::{RowMenuCtx, in_group, parse_action, row_menu};
use slint::ComponentHandle;

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_row_menu_requested(|i| {
        with_app(|a| {
            let Some(row) = a.streams.row(i as usize) else {
                return;
            };
            a.browse.menu_row = Some(i as usize);
            let ctx = RowMenuCtx {
                profile: a.profile(),
                tab: a.core.state.tab,
                groups: &a.core.groups,
                in_group: in_group(a.core.state.sel.as_ref(), &a.core.search_applied),
            };
            let (v, error) = row_menu(&a.core.db, &row, &ctx);
            if let Some(e) = error {
                a.toast(e);
            }
            if let Some(w) = a.win.upgrade() {
                w.global::<BrowseApi>().set_row_menu(menu_model(v));
            }
        });
    });
    api.on_row_menu_picked(|id| {
        with_app(|a| {
            let (Some(idx), Some(act)) = (a.browse.menu_row.take(), parse_action(&id)) else {
                return;
            };
            run(a, idx, act);
        });
    });
}

//! Sidebar wiring: pushes core's rows to the model, the category/group menu, keyboard focus
//! (ports `ui/sidebar_rows.rs`, `ui/sidebar_groups.rs`, the sidebar half of `ui/nav_keys.rs`).
use super::effects::{apply_all, write};
use super::{groups, menu_model};
use crate::slint_ui::callbacks::select;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, Core, SideRow};
use parabole_core::app::state::Sel;
use parabole_core::browse::category_menu::{MenuCtx, picked, side_menu, toggle_pin};
use parabole_core::browse::sidebar::{
    SideIcon, SideRowView, SidebarCtx, first_list_row, selected_index, sidebar_order, sidebar_rows,
    step_sel,
};
use slint::ComponentHandle;

fn side_row(r: &SideRowView) -> SideRow {
    let row = |kind, label: &str, count, icon, pinned| SideRow {
        id: r.id().into(),
        kind,
        label: label.into(),
        count,
        icon,
        pinned,
    };
    match r {
        SideRowView::Header(label) => row(0, label, -1, 0, false),
        SideRowView::GroupsHeader => row(4, "MY GROUPS", -1, 0, false),
        SideRowView::Item {
            label, count, icon, ..
        } => {
            let icon = match icon {
                None => 0,
                Some(SideIcon::Favorites) => 1,
                Some(SideIcon::Recent) => 2,
                Some(SideIcon::Continue) => 3,
            };
            row(1, label, count.map_or(-1, |n| n as i32), icon, false)
        }
        SideRowView::Group { label, count, .. } => row(2, label, *count as i32, 0, false),
        SideRowView::Category {
            label,
            count,
            pinned,
            ..
        } => row(3, label, *count as i32, 0, *pinned),
    }
}

impl SlintApp {
    pub fn push_sidebar(&self) {
        if self.core.state.smart {
            return self.push_smart_sidebar();
        }
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let filter = win.global::<BrowseApi>().get_side_filter();
        let c = &self.core;
        let rows = sidebar_rows(&SidebarCtx {
            tab: c.state.tab,
            source: c.state.source,
            sources: &c.sources,
            groups: &c.groups,
            categories: &c.categories,
            filter: &filter,
        });
        self.apply_sidebar(&win, rows);
    }

    /// Shows `rows`, marks the selection and refreshes edit mode.
    pub(super) fn apply_sidebar(&self, win: &AppWindow, rows: Vec<SideRowView>) {
        let sel = self.core.state.sel.as_ref();
        let at = selected_index(&rows, sel);
        let model: Vec<SideRow> = rows.iter().map(side_row).collect();
        *self.browse.side_view.borrow_mut() = rows;
        self.browse.side_rows.set_vec(model);
        let core = win.global::<Core>();
        core.set_selected_index(at.map_or(-1, |i| i as i32));
        core.set_selected_id(sel.map(Sel::to_id).unwrap_or_default().into());
        self.push_edit();
    }

    fn scroll_sidebar_to_selection(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let id = self
            .core
            .state
            .sel
            .as_ref()
            .map(Sel::to_id)
            .unwrap_or_default();
        let at = self
            .browse
            .side_view
            .borrow()
            .iter()
            .position(|r| r.id() == id);
        let api = win.global::<BrowseApi>();
        if let Some(at) = at {
            api.set_side_scroll_index(at as i32);
            api.set_side_scroll_tick(api.get_side_scroll_tick() + 1);
        }
    }
}

fn menu_ctx(a: &SlintApp) -> MenuCtx<'_> {
    MenuCtx {
        profile: a.profile(),
        tab: a.core.state.tab,
        categories: &a.core.categories,
        groups: &a.core.groups,
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_pin_toggled(|id| {
        with_app(|a| {
            if let Some(Sel::Category(s, k)) = Sel::from_id(&id) {
                let job = toggle_pin(&menu_ctx(a), s, &k);
                write(a, job);
            }
        });
    });
    api.on_group_new(|| {
        with_app(|a| groups::open_group_dialog(a, None, String::new(), None));
    });
    api.on_side_menu_requested(|id| {
        with_app(|a| {
            let sel = Sel::from_id(&id);
            let v = sel
                .as_ref()
                .map(|s| side_menu(&a.core.db, &menu_ctx(a), s))
                .unwrap_or_default();
            a.browse.menu_sel = sel;
            if let Some(w) = a.win.upgrade() {
                w.global::<BrowseApi>().set_side_menu(menu_model(v));
            }
        });
    });
    api.on_side_menu_picked(|id| {
        with_app(|a| {
            if let Some(sel) = a.browse.menu_sel.take() {
                let effects = picked(&sel, &id, &menu_ctx(a));
                apply_all(a, effects);
            }
        });
    });
    api.on_side_filter_edited(|_| {
        with_app(|a| a.push_sidebar());
    });
    api.on_side_filter_accepted(|| {
        with_app(|a| {
            let first = first_list_row(&a.browse.side_view.borrow());
            if let Some(sel) = first {
                select(a, sel);
                a.scroll_sidebar_to_selection();
            }
        });
    });
    api.on_sidebar_step(|step| {
        with_app(|a| {
            let order = sidebar_order(&a.browse.side_view.borrow());
            if let Some(next) = step_sel(&order, a.core.state.sel.as_ref(), step) {
                select(a, next);
                a.scroll_sidebar_to_selection();
            }
        });
    });
}

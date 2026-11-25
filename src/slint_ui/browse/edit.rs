//! Edit mode wiring: categories and groups (the rules are core's: `browse::edit`).
//! Drag reorder is shortcut to move-up/down buttons.
use super::effects::write;
use super::groups;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, EditCat, EditGroup};
use parabole_core::browse::edit::{
    DeleteStep, EditCtx, bulk, delete_click, edit_view, move_category, move_group, set_hide_new,
    single_source, toggle_hidden, toggle_pinned,
};
use slint::ComponentHandle;

fn ctx(a: &SlintApp) -> EditCtx<'_> {
    EditCtx {
        profile: a.profile(),
        tab: a.core.state.tab,
        source: a.core.state.source,
        sources: &a.core.sources,
        categories: &a.core.categories,
        groups: &a.core.groups,
        filter: &a.core.browse.edit_filter,
    }
}

impl SlintApp {
    pub fn push_edit(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let api = win.global::<BrowseApi>();
        api.set_edit_on(self.core.browse.edit);
        if !self.core.browse.edit {
            return;
        }
        let v = edit_view(&self.core.db, &ctx(self), self.core.browse.confirm_group);
        api.set_edit_hint(v.hint.into());
        api.set_edit_can_reorder(v.can_reorder);
        api.set_edit_has_filter(v.has_filter);
        let cats = v.cats.into_iter().map(|c| EditCat {
            label: c.label.into(),
            count: c.count as i32,
            hidden: c.hidden,
            pinned: c.pinned,
            matched: c.matched,
        });
        self.browse.edit_cats.set_vec(cats.collect::<Vec<_>>());
        let groups = v.groups.into_iter().map(|g| EditGroup {
            name: g.name.into(),
            confirm: g.confirm,
        });
        self.browse.edit_groups.set_vec(groups.collect::<Vec<_>>());
        api.set_hide_new_available(v.hide_new.is_some());
        api.set_hide_new(v.hide_new == Some(true));
    }

    fn single_source(&self) -> Option<parabole_core::model::SourceId> {
        single_source(self.core.state.source, &self.core.sources)
    }
}

fn set_edit(a: &mut SlintApp, on: bool) {
    a.core.browse.set_edit(on);
    a.reload_categories();
}

/// Enters edit mode with the name filter pre-filled (sidebar "Hide matching…").
pub fn start_with_filter(a: &mut SlintApp, filter: String) {
    a.core.browse.edit_filter = filter.clone();
    if let Some(w) = a.win.upgrade() {
        w.global::<BrowseApi>().set_edit_filter(filter.into());
    }
    set_edit(a, true);
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_edit_toggled(|| {
        with_app(|a| {
            let on = !a.core.browse.edit;
            set_edit(a, on);
        });
    });
    api.on_edit_hide(|i| {
        with_app(|a| {
            if let Some(job) = toggle_hidden(&ctx(a), i as usize) {
                write(a, job);
            }
        });
    });
    api.on_edit_pin(|i| {
        with_app(|a| {
            if let Some(job) = toggle_pinned(&ctx(a), i as usize) {
                write(a, job);
            }
        });
    });
    api.on_edit_move(|i, d| {
        with_app(|a| {
            let (single, profile, tab) = (a.single_source(), a.profile(), a.core.state.tab);
            let job = move_category(&mut a.core.categories, single, profile, tab, i as usize, d);
            if let Some(job) = job {
                write(a, job);
            }
        });
    });
    api.on_edit_bulk(|what| {
        with_app(|a| {
            if let Some(job) = bulk(&what, &ctx(a)) {
                write(a, job);
            }
        });
    });
    api.on_edit_filter_edited(|s| {
        with_app(|a| {
            a.core.browse.edit_filter = s.to_string();
            a.push_edit();
        });
    });
    api.on_hide_new_toggled(|on| {
        with_app(|a| {
            if let Some(job) = set_hide_new(a.profile(), a.single_source(), on) {
                write(a, job);
            }
        });
    });
    api.on_edit_group_move(|i, d| {
        with_app(|a| {
            if let Some(job) = move_group(&mut a.core.groups, i as usize, d) {
                write(a, job);
            }
        });
    });
    api.on_edit_group_rename(|i| {
        with_app(|a| {
            if let Some(g) = a.core.groups.get(i as usize) {
                let (id, name) = (g.id, g.name.clone());
                groups::open_group_dialog(a, Some(id), name, None);
            }
        });
    });
    api.on_edit_group_delete(|i| {
        with_app(|a| {
            let step = delete_click(&mut a.core.browse.confirm_group, &a.core.groups, i as usize);
            match step {
                DeleteStep::Ignore => {}
                DeleteStep::Confirm => a.push_edit(),
                DeleteStep::Delete(id) => write(a, parabole_core::browse::groups::delete_group(id)),
            }
        });
    });
}

//! Copies app state into the `Core` global's properties.
use super::Core;
use super::state::SlintApp;
use parabole_core::app::profiles::{profile_view, source_filter};
use parabole_core::app::text;
use parabole_core::model::StreamRow;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

fn shared(names: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        names
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ))
}

impl SlintApp {
    pub fn push_profiles(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let core = win.global::<Core>();
        let v = profile_view(&self.core.profiles, self.core.state.profile);
        core.set_profile_initials(v.initials.into());
        core.set_profile_name(v.name.into());
        core.set_profile_index(v.index);
        core.set_profiles(shared(v.names));
    }

    pub fn push_source_filter(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let f = source_filter(&self.core.sources, self.core.state.source);
        let core = win.global::<Core>();
        core.set_source_names(shared(f.names));
        core.set_source_index(f.index);
    }

    pub fn push_streams(&mut self, rows: Vec<StreamRow>) {
        let n = rows.len();
        let prefix = self.core.state.source.is_none() && self.core.sources.len() > 1;
        let names = self
            .core
            .sources
            .iter()
            .map(|s| (s.id, s.name.clone()))
            .collect();
        self.streams.set_badges(self.row_badges(&rows));
        self.streams.set_epg(super::epg::row_epg(self, &rows));
        self.streams.set_rows(rows, prefix, names);
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let core = win.global::<Core>();
        let c = &self.core;
        let title = text::list_title(
            &c.search_applied,
            c.state.sel.as_ref(),
            &c.groups,
            &c.categories,
        );
        core.set_list_title(title.into());
        core.set_list_subtitle(text::list_subtitle(n).into());
        let empty = text::empty_text(c.sources.is_empty(), !c.search_applied.is_empty());
        core.set_empty_text(empty.into());
        core.set_cursor(core.get_cursor().min(n.saturating_sub(1) as i32));
        self.push_browse_header();
        self.push_empty();
        super::epg::grid::push(self);
    }

    pub fn push_status(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let core = win.global::<Core>();
        let c = &self.core;
        let n = c.sources.len();
        core.set_has_sources(n > 0);
        core.set_syncing(!c.refreshing.is_empty());
        core.set_status_sources(text::sources_status(n, !c.refreshing.is_empty()).into());
        core.set_status_items(text::items_status(&c.categories).into());
        self.push_empty();
    }
}

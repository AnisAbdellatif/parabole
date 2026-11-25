//! Reloads the lists from the DB. Each step returns the error texts for the UI to show;
//! the UI pushes the new state to its widgets between steps.
use super::AppCore;
use super::browse_state::{StreamsQuery, valid_selection};
use crate::model::StreamRow;
use crate::smart::{self, Variant};

impl AppCore {
    pub fn reload_profiles(&mut self) -> Vec<String> {
        let mut errs = Vec::new();
        match self.db.profiles() {
            Ok(p) => self.profiles = p,
            Err(e) => errs.push(format!("{e:#}")),
        }
        if !self
            .profiles
            .iter()
            .any(|p| Some(p.id) == self.state.profile)
        {
            self.state.profile = self.profiles.first().map(|p| p.id);
        }
        errs
    }

    pub fn reload_sources(&mut self) -> Vec<String> {
        let mut errs = Vec::new();
        // Every profile switch and startup lands here.
        *self
            .worker
            .scan
            .profile
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(self.profile());
        match self.db.profile_sources(self.profile()) {
            Ok(s) => self.sources = s,
            Err(e) => errs.push(format!("{e:#}")),
        }
        if !self.sources.iter().any(|s| Some(s.id) == self.state.source) {
            self.state.source = None;
        }
        errs
    }

    /// Categories, groups and Smart channels, then repairs the selection.
    pub fn reload_categories(&mut self) -> Vec<String> {
        let mut errs = Vec::new();
        let (profile, tab) = (self.profile(), self.state.tab);
        match self
            .browse
            .categories(&self.db, profile, self.state.source, tab)
        {
            Ok(c) => self.categories = c,
            Err(e) => errs.push(format!("{e:#}")),
        }
        errs.extend(self.reload_groups());
        errs.extend(self.reload_smart());
        self.state.sel = valid_selection(
            self.state.sel.take(),
            self.state.smart,
            tab,
            &self.groups,
            &self.categories,
        );
        errs
    }

    /// The profile's groups of the current tab; the error text when the query failed.
    pub fn reload_groups(&mut self) -> Option<String> {
        match self.db.groups(self.profile(), self.state.tab) {
            Ok(g) => {
                self.groups = g;
                None
            }
            Err(e) => Some(format!("{e:#}")),
        }
    }

    fn reload_smart(&mut self) -> Option<String> {
        if !self.state.smart {
            self.smart.clear();
            return None;
        }
        match self.db.live_variants(self.profile(), self.state.source) {
            Ok(v) => {
                let v = v.into_iter().map(|(row, quality)| Variant { row, quality });
                self.smart = smart::group(v.collect());
                None
            }
            Err(e) => {
                self.smart.clear();
                Some(format!("{e:#}"))
            }
        }
    }

    /// The rows for the selection or search, and the error text when the query failed.
    pub fn reload_streams(&mut self) -> (Vec<StreamRow>, Option<String>) {
        let q = StreamsQuery {
            profile: self.profile(),
            tab: self.state.tab,
            source: self.state.source,
            sel: self.state.sel.as_ref(),
            search: &self.search_applied,
            smart: &self.smart,
        };
        self.browse.streams(&self.db, &q)
    }
}

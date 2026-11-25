//! Tab, profile, source and search changes: the state side. The UI owns the timer and the widgets.
use super::AppCore;
use super::profiles::source_at;
use super::state::Sel;
use crate::model::MediaKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Live,
    Movies,
    Series,
    Sports,
    Smart,
}

impl Tab {
    /// The tab bar's index; anything unknown is Live.
    pub fn from_index(i: i32) -> Tab {
        match i {
            1 => Tab::Movies,
            2 => Tab::Series,
            3 => Tab::Sports,
            4 => Tab::Smart,
            _ => Tab::Live,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            Tab::Live => 0,
            Tab::Movies => 1,
            Tab::Series => 2,
            Tab::Sports => 3,
            Tab::Smart => 4,
        }
    }

    /// The tab showing for the saved media kind; Smart is a Live view.
    pub fn of(media: MediaKind, smart: bool) -> Tab {
        match (smart, media) {
            (true, _) => Tab::Smart,
            (false, MediaKind::Live) => Tab::Live,
            (false, MediaKind::Movie) => Tab::Movies,
            (false, MediaKind::Series) => Tab::Series,
        }
    }

    /// The media kind browsed under this tab; Sports and Smart browse Live.
    pub fn media(self) -> MediaKind {
        match self {
            Tab::Movies => MediaKind::Movie,
            Tab::Series => MediaKind::Series,
            Tab::Live | Tab::Sports | Tab::Smart => MediaKind::Live,
        }
    }
}

impl AppCore {
    /// The Sports tab was picked. Smart is left unless Sports is disabled; the UI opens Sports after.
    pub fn enter_sports(&mut self) {
        if self.sports.settings.enabled {
            self.state.smart = false;
        }
    }

    /// A browse tab (not Sports) was picked: forget the selection.
    pub fn switch_tab(&mut self, tab: Tab) {
        self.state.smart = tab == Tab::Smart;
        self.state.tab = tab.media();
        self.state.sel = None;
    }

    pub fn select(&mut self, sel: Sel) {
        self.state.sel = Some(sel);
        self.clear_search();
    }

    pub fn clear_search(&mut self) {
        self.search_text.clear();
        self.search_applied.clear();
        self.browse.filter = Default::default();
    }

    /// Index into the profile list; a bad index leaves no profile (the reload picks the first).
    pub fn select_profile(&mut self, i: i32) {
        self.state.profile = self.profiles.get(i as usize).map(|p| p.id);
        self.state.source = None;
        self.state.sel = None;
        self.clear_search();
    }

    /// Index into the source filter, 0 = all sources.
    pub fn select_source(&mut self, i: i32) {
        self.state.source = source_at(&self.sources, i);
        self.clear_search();
    }

    pub fn search_edited(&mut self, text: &str) {
        self.search_text = text.to_owned();
    }

    /// The typing pause is over: the edited text becomes the search.
    pub fn apply_search(&mut self) {
        self.search_applied = self.search_text.trim().to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_indexes_round_trip() {
        for t in [Tab::Live, Tab::Movies, Tab::Series, Tab::Sports, Tab::Smart] {
            assert_eq!(Tab::from_index(t.index()), t);
        }
        assert_eq!(Tab::from_index(-1), Tab::Live);
        assert_eq!(Tab::from_index(9), Tab::Live);
    }

    #[test]
    fn smart_and_sports_browse_live() {
        assert_eq!(Tab::Smart.media(), MediaKind::Live);
        assert_eq!(Tab::Sports.media(), MediaKind::Live);
        assert_eq!(Tab::Series.media(), MediaKind::Series);
        assert_eq!(Tab::of(MediaKind::Movie, false), Tab::Movies);
        assert_eq!(Tab::of(MediaKind::Live, true), Tab::Smart);
    }
}

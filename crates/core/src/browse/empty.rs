//! What a list with nothing to show says, and the button it offers.
use crate::app::state::Sel;
use crate::model::{CategoryRow, MediaKind, Source, SourceId};
use crate::text::MOD_LABEL;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cta {
    ClearSearch,
    Retry,
    ManageSources,
}

#[derive(Debug, PartialEq)]
pub struct EmptyView {
    pub title: String,
    pub body: String,
    pub cta: Option<(&'static str, Cta)>,
    pub busy: bool,
}

impl EmptyView {
    fn new(title: &str, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            cta: None,
            busy: false,
        }
    }

    fn with(mut self, label: &'static str, cta: Cta) -> Self {
        self.cta = Some((label, cta));
        self
    }
}

pub struct EmptyCtx<'a> {
    pub tab: MediaKind,
    pub sources: &'a [Source],
    /// Applied search text.
    pub search: &'a str,
    pub sel: Option<&'a Sel>,
    pub categories: &'a [CategoryRow],
    pub refreshing: &'a HashSet<SourceId>,
}

pub fn tab_name(tab: MediaKind) -> &'static str {
    match tab {
        MediaKind::Live => "Live",
        MediaKind::Movie => "Movies",
        MediaKind::Series => "Series",
    }
}

/// Sources whose last refresh failed and that are not refreshing right now.
pub fn failed_sources<'a>(
    sources: &'a [Source],
    refreshing: &'a HashSet<SourceId>,
) -> impl Iterator<Item = &'a Source> {
    sources
        .iter()
        .filter(|s| s.last_error.is_some() && !refreshing.contains(&s.id))
}

pub fn empty_content(c: &EmptyCtx) -> EmptyView {
    let tab = tab_name(c.tab);
    if c.sources.is_empty() {
        let body = "Paste an M3U link, an Xtream login or pick a playlist file.";
        return EmptyView::new("Add a source", body).with("Add a source", Cta::ManageSources);
    }
    if !c.search.is_empty() {
        let body = format!("Nothing in {tab} matches “{}”.", c.search);
        return EmptyView::new("No results", body).with("Clear search", Cta::ClearSearch);
    }
    match c.sel {
        Some(Sel::Favorites) => {
            let body = format!("Star an item, or press {MOD_LABEL}D on the selected row.");
            return EmptyView::new("No favorites yet", body);
        }
        Some(Sel::Recent) => {
            return EmptyView::new("Nothing watched yet", "What you play shows up here.");
        }
        Some(Sel::Continue) => {
            return EmptyView::new(
                "Nothing in progress",
                "Started movies and episodes show up here.",
            );
        }
        Some(Sel::Group(_)) => {
            return EmptyView::new("Empty group", "Right-click an item and pick Add to group.");
        }
        Some(Sel::Quality(_)) if !c.categories.is_empty() => {
            return EmptyView::new("No channels here", "Pick another quality in the sidebar.");
        }
        _ => {}
    }
    if c.categories.is_empty() {
        return no_categories(c, tab);
    }
    match c.sel {
        None => EmptyView::new("Select a category", "Pick one from the sidebar."),
        Some(_) => EmptyView::new("This category is empty", ""),
    }
}

fn no_categories(c: &EmptyCtx, tab: &str) -> EmptyView {
    if !c.refreshing.is_empty() {
        let mut v = EmptyView::new("Loading your sources…", "");
        v.busy = true;
        return v;
    }
    if let Some(err) = failed_sources(c.sources, c.refreshing).find_map(|s| s.last_error.as_deref())
    {
        return EmptyView::new("Refresh failed", err).with("Retry", Cta::Retry);
    }
    EmptyView::new(
        &format!("No {tab} found"),
        "Your sources have nothing of this kind. Refresh them or add another.",
    )
    .with("Manage sources", Cta::ManageSources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SourceKind;

    fn src(id: SourceId, error: Option<&str>) -> Source {
        Source {
            id,
            name: "S".into(),
            kind: SourceKind::M3uUrl,
            url: String::new(),
            mirrors: Vec::new(),
            username: None,
            password: None,
            user_agent: None,
            output_format: None,
            last_refresh: None,
            last_error: error.map(Into::into),
        }
    }

    fn cat() -> CategoryRow {
        CategoryRow {
            source_id: 1,
            media: MediaKind::Live,
            key: "a".into(),
            name: "A".into(),
            count: 0,
            hidden: false,
            pinned: false,
        }
    }

    fn view(
        sources: &[Source],
        search: &str,
        sel: Option<&Sel>,
        categories: &[CategoryRow],
        refreshing: &[SourceId],
    ) -> EmptyView {
        let refreshing: HashSet<_> = refreshing.iter().copied().collect();
        empty_content(&EmptyCtx {
            tab: MediaKind::Movie,
            sources,
            search,
            sel,
            categories,
            refreshing: &refreshing,
        })
    }

    #[test]
    fn no_sources_beats_everything() {
        let v = view(&[], "x", Some(&Sel::Favorites), &[], &[]);
        assert_eq!(v.title, "Add a source");
        assert_eq!(v.cta, Some(("Add a source", Cta::ManageSources)));
    }

    #[test]
    fn search_beats_selection() {
        let v = view(&[src(1, None)], "bob", Some(&Sel::Favorites), &[cat()], &[]);
        assert_eq!(v.title, "No results");
        assert_eq!(v.body, "Nothing in Movies matches “bob”.");
        assert_eq!(v.cta, Some(("Clear search", Cta::ClearSearch)));
    }

    #[test]
    fn shortcut_selections_have_their_own_text() {
        let s = [src(1, None)];
        let title = |sel: Sel, cats: &[CategoryRow]| view(&s, "", Some(&sel), cats, &[]).title;
        assert_eq!(title(Sel::Favorites, &[]), "No favorites yet");
        assert_eq!(title(Sel::Recent, &[]), "Nothing watched yet");
        assert_eq!(title(Sel::Continue, &[]), "Nothing in progress");
        assert_eq!(title(Sel::Group(1), &[]), "Empty group");
        assert_eq!(title(Sel::Quality(0), &[cat()]), "No channels here");
        // a quality bucket with no categories falls through to the no-categories text
        assert_eq!(title(Sel::Quality(0), &[]), "No Movies found");
    }

    #[test]
    fn no_categories_loading_failed_or_nothing() {
        let ok = [src(1, None)];
        let bad = [src(1, Some("HTTP 403"))];
        let busy = view(&ok, "", None, &[], &[1]);
        assert!(busy.busy && busy.cta.is_none());
        assert_eq!(busy.title, "Loading your sources…");
        let failed = view(&bad, "", None, &[], &[]);
        assert_eq!(
            (failed.title.as_str(), failed.body.as_str()),
            ("Refresh failed", "HTTP 403")
        );
        assert_eq!(failed.cta, Some(("Retry", Cta::Retry)));
        let nothing = view(&ok, "", None, &[], &[]);
        assert_eq!(nothing.cta, Some(("Manage sources", Cta::ManageSources)));
        // a failed source that is refreshing again counts as loading, not failed
        assert!(view(&bad, "", None, &[], &[1]).busy);
    }

    #[test]
    fn with_categories_no_selection_or_empty_category() {
        let s = [src(1, None)];
        assert_eq!(view(&s, "", None, &[cat()], &[]).title, "Select a category");
        let sel = Sel::Category(1, "a".into());
        assert_eq!(
            view(&s, "", Some(&sel), &[cat()], &[]).title,
            "This category is empty"
        );
    }

    #[test]
    fn failed_sources_skip_refreshing_ones() {
        let s = [src(1, Some("x")), src(2, Some("y")), src(3, None)];
        let refreshing: HashSet<_> = [2].into();
        let ids: Vec<_> = failed_sources(&s, &refreshing).map(|s| s.id).collect();
        assert_eq!(ids, [1]);
    }
}

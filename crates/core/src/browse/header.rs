//! The list header: grid/list switch, sort selector, and the search-result chips.
use super::effect::{Then, WriteJob};
use super::row_menu::MenuItem;
use super::search_filter::{MEDIA_CHIPS, SearchFilter};
use super::sort::SortMode;
use crate::app::browse_state::sort_key;
use crate::app::state::Sel;
use crate::model::{MediaKind, ProfileId, Source, SourceId};

pub struct Chip {
    pub id: String,
    pub label: String,
    pub on: bool,
}

pub struct HeaderView {
    pub grid_view: bool,
    pub sort_visible: bool,
    pub sort_label: &'static str,
    /// Entry ids are `sort:<mode>`.
    pub sort_items: Vec<MenuItem>,
    pub chips: Vec<Chip>,
}

pub struct HeaderCtx<'a> {
    pub tab: MediaKind,
    pub sel: Option<&'a Sel>,
    pub search: &'a str,
    pub source: Option<SourceId>,
    pub sources: &'a [Source],
    pub sort: SortMode,
    pub filter: &'a SearchFilter,
}

/// Search results are grid cards only when every result is a movie/series.
pub fn grid_view(tab: MediaKind, search: &str, filter: &SearchFilter) -> bool {
    if search.is_empty() {
        return tab != MediaKind::Live;
    }
    matches!(filter.media(tab), Some(m) if m != MediaKind::Live)
}

fn media_id(m: Option<MediaKind>) -> String {
    format!("m:{}", m.map_or("all", |m| m.as_str()))
}

fn media_from(s: &str) -> Option<Option<MediaKind>> {
    match s {
        "all" => Some(None),
        "live" => Some(Some(MediaKind::Live)),
        "movie" => Some(Some(MediaKind::Movie)),
        "series" => Some(Some(MediaKind::Series)),
        _ => None,
    }
}

fn chip(id: String, label: &str, on: bool) -> Chip {
    Chip {
        id,
        label: label.into(),
        on,
    }
}

fn chips(c: &HeaderCtx) -> Vec<Chip> {
    if c.search.is_empty() {
        return Vec::new();
    }
    let media = c.filter.media(c.tab);
    let source = c.filter.source(c.source);
    let mut v: Vec<Chip> = MEDIA_CHIPS
        .iter()
        .map(|(label, m)| chip(media_id(*m), label, media == *m))
        .collect();
    if c.sources.len() > 1 {
        v.push(chip("s:all".into(), "All sources", source.is_none()));
        for s in c.sources {
            v.push(chip(format!("s:{}", s.id), &s.name, source == Some(s.id)));
        }
    }
    v
}

pub fn header_view(c: &HeaderCtx) -> HeaderView {
    HeaderView {
        grid_view: grid_view(c.tab, c.search, c.filter),
        sort_visible: sort_key(c.sel, c.search, c.tab).is_some(),
        sort_label: c.sort.label(),
        sort_items: SortMode::ALL
            .iter()
            .map(|m| MenuItem::item(format!("sort:{}", m.as_str()), m.label()))
            .collect(),
        chips: chips(c),
    }
}

/// Saves the picked sort when the list has one and it differs from the current.
pub fn sort_picked(c: &HeaderCtx, profile: ProfileId, id: &str) -> Option<WriteJob> {
    let key = sort_key(c.sel, c.search, c.tab)?;
    let mode = SortMode::parse(id.strip_prefix("sort:").unwrap_or_default());
    if mode == c.sort {
        return None;
    }
    Some(WriteJob::new(Then::ReloadStreams, move |db| {
        db.set_setting(Some(profile), &key, mode.as_str())
    }))
}

/// Applies a clicked chip to the filter; false for an unknown id (nothing to reload).
pub fn chip_click(filter: &mut SearchFilter, id: &str) -> bool {
    if let Some(m) = id.strip_prefix("m:").and_then(media_from) {
        filter.media = Some(m);
    } else if let Some(s) = id.strip_prefix("s:") {
        filter.source = Some(s.parse().ok());
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(id: SourceId) -> Source {
        Source {
            id,
            name: format!("S{id}"),
            kind: crate::model::SourceKind::M3uUrl,
            url: String::new(),
            mirrors: Vec::new(),
            username: None,
            password: None,
            user_agent: None,
            output_format: None,
            last_refresh: None,
            last_error: None,
        }
    }

    #[test]
    fn grid_view_follows_tab_or_search_media_chip() {
        let f = SearchFilter::default();
        assert!(!grid_view(MediaKind::Live, "", &f));
        assert!(grid_view(MediaKind::Movie, "", &f));
        assert!(!grid_view(MediaKind::Live, "x", &f));
        assert!(grid_view(MediaKind::Series, "x", &f));
        let all = SearchFilter {
            media: Some(None),
            source: None,
        };
        assert!(!grid_view(MediaKind::Movie, "x", &all));
        let live = SearchFilter {
            media: Some(Some(MediaKind::Live)),
            source: None,
        };
        assert!(!grid_view(MediaKind::Movie, "x", &live));
    }

    #[test]
    fn chips_only_while_searching_and_sources_only_when_several() {
        let f = SearchFilter::default();
        let sources = [src(1), src(2)];
        let ctx = |search, sources| HeaderCtx {
            tab: MediaKind::Movie,
            sel: None,
            search,
            source: None,
            sources,
            sort: SortMode::Provider,
            filter: &f,
        };
        assert!(chips(&ctx("", &sources)).is_empty());
        let v = chips(&ctx("x", &sources));
        let ids: Vec<_> = v.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "m:all", "m:live", "m:movie", "m:series", "s:all", "s:1", "s:2"
            ]
        );
        assert!(v.iter().find(|c| c.id == "m:movie").unwrap().on);
        assert!(v.iter().find(|c| c.id == "s:all").unwrap().on);
        assert_eq!(chips(&ctx("x", &sources[..1])).len(), 4);
    }

    #[test]
    fn chip_click_sets_media_or_source_and_ignores_junk() {
        let mut f = SearchFilter::default();
        assert!(chip_click(&mut f, "m:series"));
        assert_eq!(f.media, Some(Some(MediaKind::Series)));
        assert!(chip_click(&mut f, "m:all"));
        assert_eq!(f.media, Some(None));
        assert!(chip_click(&mut f, "s:7"));
        assert_eq!(f.source, Some(Some(7)));
        assert!(chip_click(&mut f, "s:all"));
        assert_eq!(f.source, Some(None));
        assert!(!chip_click(&mut f, "m:bogus"));
        assert!(!chip_click(&mut f, "x:1"));
    }

    #[test]
    fn sort_pick_needs_a_sortable_list_and_a_change() {
        let f = SearchFilter::default();
        let sel = Sel::Category(1, "a".into());
        let ctx = |sel, search, sort| HeaderCtx {
            tab: MediaKind::Live,
            sel,
            search,
            source: None,
            sources: &[],
            sort,
            filter: &f,
        };
        let c = ctx(Some(&sel), "", SortMode::Provider);
        assert!(sort_picked(&c, 1, "sort:name").is_some());
        assert!(sort_picked(&c, 1, "sort:provider").is_none());
        assert!(sort_picked(&ctx(Some(&sel), "x", SortMode::Provider), 1, "sort:name").is_none());
        assert!(
            sort_picked(
                &ctx(Some(&Sel::Recent), "", SortMode::Provider),
                1,
                "sort:name"
            )
            .is_none()
        );
        let v = header_view(&c);
        assert!(v.sort_visible && v.sort_items.len() == 3 && v.sort_label == "Provider order");
    }
}

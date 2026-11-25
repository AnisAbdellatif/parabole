//! Browse list state, and how the selection and search turn into rows.
use super::state::Sel;
use crate::browse::info_store::InfoStore;
use crate::browse::search_filter::SearchFilter;
use crate::browse::series::SeriesState;
use crate::browse::sort::SortMode;
use crate::db::Db;
use crate::model::{CategoryRow, MediaKind, ProfileId, SourceId, StreamGroup, StreamRow};
use crate::smart::{Bucket, Channel};

pub const RECENT_LIMIT: usize = 200;
pub const SEARCH_LIMIT: usize = 500;

#[derive(Default)]
pub struct BrowseState {
    pub sort: SortMode,
    pub filter: SearchFilter,
    /// Edit mode shows hidden categories.
    pub edit: bool,
    /// Edit mode: name filter for "hide/show matching".
    pub edit_filter: String,
    /// Edit mode: the group whose delete was clicked once.
    pub confirm_group: Option<i64>,
    /// The series page, when open.
    pub series: Option<SeriesState>,
    pub info: InfoStore,
}

/// What the list is about to show.
pub struct StreamsQuery<'a> {
    pub profile: ProfileId,
    pub tab: MediaKind,
    pub source: Option<SourceId>,
    pub sel: Option<&'a Sel>,
    /// Applied search text; non-empty wins over the selection.
    pub search: &'a str,
    pub smart: &'a [Channel],
}

/// Settings key of the saved sort; only a plain category list has one.
pub fn sort_key(sel: Option<&Sel>, search: &str, tab: MediaKind) -> Option<String> {
    match sel {
        Some(Sel::Category(s, k)) if search.is_empty() => {
            Some(format!("sort:{s}:{}:{k}", tab.as_str()))
        }
        _ => None,
    }
}

/// One row per channel in the bucket: its best variant, under the channel's name.
pub fn smart_rows(channels: &[Channel], b: u8) -> Vec<StreamRow> {
    let Some(b) = Bucket::from_index(b) else {
        return Vec::new();
    };
    channels
        .iter()
        .filter(|c| b.contains(c))
        .map(|c| StreamRow {
            name: c.name.clone(),
            ..c.variants[0].row.clone()
        })
        .collect()
}

/// Whether `sel` still exists in the current tab (Smart tab: only quality buckets).
pub fn selection_valid(
    sel: Option<&Sel>,
    smart: bool,
    tab: MediaKind,
    groups: &[StreamGroup],
    categories: &[CategoryRow],
) -> bool {
    match sel {
        Some(Sel::Quality(b)) => smart && Bucket::from_index(*b).is_some(),
        Some(_) if smart => false,
        Some(Sel::Group(id)) => groups.iter().any(|g| g.id == *id),
        Some(Sel::Category(s, k)) => categories.iter().any(|c| c.source_id == *s && c.key == *k),
        Some(Sel::Continue) => tab != MediaKind::Live,
        Some(_) => true,
        None => false,
    }
}

/// The selection to use: `sel` when valid, else All channels (Smart) or the first visible category.
pub fn valid_selection(
    sel: Option<Sel>,
    smart: bool,
    tab: MediaKind,
    groups: &[StreamGroup],
    categories: &[CategoryRow],
) -> Option<Sel> {
    if selection_valid(sel.as_ref(), smart, tab, groups, categories) {
        return sel;
    }
    if smart {
        return Some(Sel::Quality(Bucket::All.index()));
    }
    categories
        .iter()
        .find(|c| !c.hidden)
        .map(|c| Sel::Category(c.source_id, c.key.clone()))
}

impl BrowseState {
    pub fn categories(
        &self,
        db: &Db,
        profile: ProfileId,
        source: Option<SourceId>,
        tab: MediaKind,
    ) -> anyhow::Result<Vec<CategoryRow>> {
        db.categories(profile, source, tab, self.edit)
    }

    /// Reloads the saved sort, then the rows for `q`; a DB failure gives no rows and its text.
    pub fn streams(&mut self, db: &Db, q: &StreamsQuery) -> (Vec<StreamRow>, Option<String>) {
        let saved = sort_key(q.sel, q.search, q.tab)
            .and_then(|k| db.get_setting(Some(q.profile), &k).ok().flatten());
        let sort = saved.map_or(SortMode::Provider, |v| SortMode::parse(&v));
        self.sort = sort;
        let (profile, tab) = (q.profile, q.tab);
        let res = if !q.search.is_empty() {
            db.search(
                profile,
                self.filter.source(q.source),
                self.filter.media(tab),
                q.search,
                SEARCH_LIMIT,
            )
        } else {
            match q.sel {
                Some(Sel::Favorites) => db.favorites(profile, tab),
                Some(Sel::Recent) => db.recent(profile, tab, RECENT_LIMIT),
                Some(Sel::Continue) => db.continue_watching(profile, tab, RECENT_LIMIT),
                Some(Sel::Group(id)) => db.group_streams(profile, *id, tab),
                Some(Sel::Quality(b)) => Ok(smart_rows(q.smart, *b)),
                Some(Sel::Category(s, k)) => db
                    .streams_in_category(profile, *s, tab, k, self.edit)
                    .map(|mut rows| {
                        sort.apply(&mut rows);
                        rows
                    }),
                None => Ok(Vec::new()),
            }
        };
        match res {
            Ok(rows) => (rows, None),
            Err(e) => (Vec::new(), Some(format!("{e:#}"))),
        }
    }
}

#[cfg(test)]
#[path = "browse_state_tests.rs"]
mod tests;

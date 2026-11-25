//! Edit mode: hiding, pinning and ordering categories and groups, bulk hide by name.
use super::category_menu::{MenuCtx, set_hidden, set_pinned};
use super::effect::{Then, WriteJob};
use super::sidebar::{cat_label, source_name};
use crate::app::browse_state::BrowseState;
use crate::db::Db;
use crate::model::{CategoryRow, MediaKind, ProfileId, Source, SourceId, StreamGroup};

impl BrowseState {
    pub fn set_edit(&mut self, on: bool) {
        self.edit = on;
        self.confirm_group = None;
    }

    /// Enters edit mode with the name filter pre-filled (sidebar "Hide matching…").
    pub fn start_edit_with_filter(&mut self, filter: String) {
        self.edit_filter = filter;
        self.set_edit(true);
    }
}

pub struct EditCtx<'a> {
    pub profile: ProfileId,
    pub tab: MediaKind,
    pub source: Option<SourceId>,
    pub sources: &'a [Source],
    pub categories: &'a [CategoryRow],
    pub groups: &'a [StreamGroup],
    pub filter: &'a str,
}

pub struct EditCatView {
    pub label: String,
    pub count: i64,
    pub hidden: bool,
    pub pinned: bool,
    /// The name filter hits this category.
    pub matched: bool,
}

pub struct EditGroupView {
    pub name: String,
    /// Delete was clicked once; the next click deletes.
    pub confirm: bool,
}

pub struct EditView {
    pub hint: String,
    pub can_reorder: bool,
    pub has_filter: bool,
    pub cats: Vec<EditCatView>,
    pub groups: Vec<EditGroupView>,
    /// Whether new categories start hidden; None when no single source is shown.
    pub hide_new: Option<bool>,
}

/// Source whose category order can be edited: the filtered one, or the only one.
pub fn single_source(source: Option<SourceId>, sources: &[Source]) -> Option<SourceId> {
    source.or(match sources {
        [only] => Some(only.id),
        _ => None,
    })
}

pub fn edit_view(db: &Db, c: &EditCtx, confirm_group: Option<i64>) -> EditView {
    let single = single_source(c.source, c.sources);
    let hint = match single {
        Some(s) => format!(
            "Use ▲▼ to reorder rows. Order is saved for {}.",
            source_name(c.sources, s)
        ),
        None => "Select one source to reorder categories.".to_string(),
    };
    let needle = c.filter.to_lowercase();
    EditView {
        hint,
        can_reorder: single.is_some(),
        has_filter: !needle.is_empty(),
        cats: c
            .categories
            .iter()
            .map(|cat| EditCatView {
                label: cat_label(cat, c.source, c.sources),
                count: cat.count,
                hidden: cat.hidden,
                pinned: cat.pinned,
                matched: !needle.is_empty() && cat.name.to_lowercase().contains(&needle),
            })
            .collect(),
        groups: c
            .groups
            .iter()
            .map(|g| EditGroupView {
                name: g.name.clone(),
                confirm: confirm_group == Some(g.id),
            })
            .collect(),
        hide_new: single.and_then(|s| db.hide_new_categories(c.profile, s).ok()),
    }
}

fn menu_ctx<'a>(c: &EditCtx<'a>) -> MenuCtx<'a> {
    MenuCtx {
        profile: c.profile,
        tab: c.tab,
        categories: c.categories,
        groups: c.groups,
    }
}

fn bulk_hidden(c: &EditCtx, hide: impl Fn(&str) -> bool) -> WriteJob {
    let changes: Vec<_> = c
        .categories
        .iter()
        .filter_map(|cat| {
            let want = hide(&cat.name);
            (want != cat.hidden).then(|| (cat.source_id, cat.key.clone(), want))
        })
        .collect();
    let (profile, tab) = (c.profile, c.tab);
    WriteJob::new(Then::ReloadCategories, move |db| {
        db.set_categories_hidden(profile, tab, &changes)
    })
}

fn save_order(c: &EditCtx, source: SourceId, keys: Vec<String>) -> WriteJob {
    let (profile, tab) = (c.profile, c.tab);
    WriteJob::new(Then::ReloadCategories, move |db| {
        db.reorder_categories(profile, source, tab, &keys)
    })
}

/// A toolbar action by id; `None` for an unknown id or one that does not apply right now.
pub fn bulk(what: &str, c: &EditCtx) -> Option<WriteJob> {
    let needle = c.filter.to_lowercase();
    let single = single_source(c.source, c.sources);
    match (what, single) {
        ("show-all", _) => Some(bulk_hidden(c, |_| false)),
        ("hide-all", _) => Some(bulk_hidden(c, |_| true)),
        ("hide-match", _) if !needle.is_empty() => {
            Some(bulk_hidden(c, |n| n.to_lowercase().contains(&needle)))
        }
        ("show-match", _) if !needle.is_empty() => {
            Some(bulk_hidden(c, |n| !n.to_lowercase().contains(&needle)))
        }
        ("reset", Some(s)) => {
            let (profile, tab) = (c.profile, c.tab);
            Some(WriteJob::new(Then::ReloadCategories, move |db| {
                db.reset_category_order(profile, s, tab)
            }))
        }
        ("sort-az", Some(s)) => {
            let mut sorted: Vec<_> = c.categories.iter().collect();
            sorted.sort_by_cached_key(|cat| cat.name.to_lowercase());
            let keys = sorted.iter().map(|cat| cat.key.clone()).collect();
            Some(save_order(c, s, keys))
        }
        _ => None,
    }
}

/// Hides or shows the category at row `i`.
pub fn toggle_hidden(c: &EditCtx, i: usize) -> Option<WriteJob> {
    let cat = c.categories.get(i)?;
    Some(set_hidden(
        &menu_ctx(c),
        cat.source_id,
        &cat.key,
        !cat.hidden,
    ))
}

pub fn toggle_pinned(c: &EditCtx, i: usize) -> Option<WriteJob> {
    let cat = c.categories.get(i)?;
    Some(set_pinned(
        &menu_ctx(c),
        cat.source_id,
        &cat.key,
        !cat.pinned,
    ))
}

/// Swaps `v[i]` with its neighbour `delta` away; false when that falls outside.
pub fn move_item<T>(v: &mut [T], i: usize, delta: i32) -> bool {
    let j = i as i64 + delta as i64;
    if j < 0 || j as usize >= v.len() {
        return false;
    }
    v.swap(i, j as usize);
    true
}

/// Moves category `i` (in place, so the list repaints at once) and saves the new order.
pub fn move_category(
    categories: &mut [CategoryRow],
    single: Option<SourceId>,
    profile: ProfileId,
    tab: MediaKind,
    i: usize,
    delta: i32,
) -> Option<WriteJob> {
    let source = single?;
    if !move_item(categories, i, delta) {
        return None;
    }
    let keys: Vec<String> = categories.iter().map(|c| c.key.clone()).collect();
    Some(WriteJob::new(Then::ReloadCategories, move |db| {
        db.reorder_categories(profile, source, tab, &keys)
    }))
}

pub fn move_group(groups: &mut [StreamGroup], i: usize, delta: i32) -> Option<WriteJob> {
    if !move_item(groups, i, delta) {
        return None;
    }
    let ids: Vec<i64> = groups.iter().map(|g| g.id).collect();
    Some(WriteJob::new(Then::PushSidebar, move |db| {
        db.reorder_groups(&ids)
    }))
}

pub fn set_hide_new(profile: ProfileId, single: Option<SourceId>, on: bool) -> Option<WriteJob> {
    let s = single?;
    Some(WriteJob::new(Then::PushEdit, move |db| {
        db.set_hide_new_categories(profile, s, on)
    }))
}

pub enum DeleteStep {
    Ignore,
    /// First click: ask again (repaint the row as "sure?").
    Confirm,
    Delete(i64),
}

/// Group delete needs two clicks on the same group.
pub fn delete_click(confirm: &mut Option<i64>, groups: &[StreamGroup], i: usize) -> DeleteStep {
    let Some(id) = groups.get(i).map(|g| g.id) else {
        return DeleteStep::Ignore;
    };
    if *confirm == Some(id) {
        *confirm = None;
        DeleteStep::Delete(id)
    } else {
        *confirm = Some(id);
        DeleteStep::Confirm
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;

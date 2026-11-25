//! Words the browse view shows: list title, empty-state line and status bar.
use super::state::Sel;
use crate::model::{CategoryRow, StreamGroup};
use crate::smart::Bucket;
use crate::text::count;

pub fn list_title(
    search: &str,
    sel: Option<&Sel>,
    groups: &[StreamGroup],
    categories: &[CategoryRow],
) -> String {
    if !search.is_empty() {
        return format!("Search: {search}");
    }
    match sel {
        Some(Sel::Favorites) => "Favorites".into(),
        Some(Sel::Recent) => "Recent".into(),
        Some(Sel::Continue) => "Continue watching".into(),
        Some(Sel::Group(id)) => groups
            .iter()
            .find(|g| g.id == *id)
            .map(|g| g.name.clone())
            .unwrap_or_default(),
        Some(Sel::Category(s, k)) => categories
            .iter()
            .find(|c| c.source_id == *s && c.key == *k)
            .map(|c| c.name.clone())
            .unwrap_or_default(),
        Some(Sel::Quality(b)) => Bucket::from_index(*b).map_or("", |b| b.label()).into(),
        None => String::new(),
    }
}

pub fn list_subtitle(rows: usize) -> String {
    count(rows, "item", "items")
}

pub fn empty_text(no_sources: bool, searching: bool) -> &'static str {
    if no_sources {
        "Add a source to get started"
    } else if searching {
        "No matches"
    } else {
        "Nothing here yet"
    }
}

/// "3 sources synced", or "Syncing…" while any source refreshes.
pub fn sources_status(sources: usize, syncing: bool) -> String {
    if syncing {
        "Syncing…".into()
    } else {
        format!("{} synced", count(sources, "source", "sources"))
    }
}

/// "120 items in 4 categories".
pub fn items_status(categories: &[CategoryRow]) -> String {
    let items: i64 = categories.iter().map(|c| c.count).sum();
    format!(
        "{} in {}",
        count(items, "item", "items"),
        count(categories.len(), "category", "categories")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MediaKind;

    fn cat(source_id: i64, key: &str, name: &str, count: i64) -> CategoryRow {
        CategoryRow {
            source_id,
            key: key.into(),
            name: name.into(),
            media: MediaKind::Live,
            count,
            hidden: false,
            pinned: false,
        }
    }

    #[test]
    fn title_prefers_search_then_selection() {
        let cats = [cat(1, "k", "News", 3)];
        let sel = Sel::Category(1, "k".into());
        assert_eq!(list_title("bbc", Some(&sel), &[], &cats), "Search: bbc");
        assert_eq!(list_title("", Some(&sel), &[], &cats), "News");
        assert_eq!(
            list_title("", Some(&Sel::Category(2, "k".into())), &[], &cats),
            ""
        );
        assert_eq!(
            list_title("", Some(&Sel::Continue), &[], &cats),
            "Continue watching"
        );
        assert_eq!(
            list_title("", Some(&Sel::Quality(0)), &[], &cats),
            Bucket::All.label()
        );
        assert_eq!(list_title("", None, &[], &cats), "");
    }

    #[test]
    fn empty_text_checks_sources_before_search() {
        assert_eq!(empty_text(true, true), "Add a source to get started");
        assert_eq!(empty_text(false, true), "No matches");
        assert_eq!(empty_text(false, false), "Nothing here yet");
    }

    #[test]
    fn status_lines_pluralise() {
        assert_eq!(sources_status(1, false), "1 source synced");
        assert_eq!(sources_status(3, true), "Syncing…");
        let cats = [cat(1, "a", "A", 1), cat(1, "b", "B", 2)];
        assert_eq!(items_status(&cats), "3 items in 2 categories");
        assert_eq!(items_status(&[]), "0 items in 0 categories");
    }
}

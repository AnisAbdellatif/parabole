//! Sidebar context menu of a category or group, what its entries do, and the category write jobs.
use super::effect::{BrowseEffect, Then, WriteJob};
use super::row_menu::MenuItem;
use super::sort::SortMode;
use crate::app::browse_state::sort_key;
use crate::app::state::Sel;
use crate::db::Db;
use crate::model::{CategoryRow, MediaKind, ProfileId, SourceId, StreamGroup};

pub struct MenuCtx<'a> {
    pub profile: ProfileId,
    pub tab: MediaKind,
    pub categories: &'a [CategoryRow],
    pub groups: &'a [StreamGroup],
}

fn is_pinned(categories: &[CategoryRow], s: SourceId, k: &str) -> bool {
    categories
        .iter()
        .any(|c| c.source_id == s && c.key == k && c.pinned)
}

fn item(id: impl Into<String>, label: impl Into<String>) -> MenuItem {
    MenuItem::item(id, label)
}

/// Entries for the right-clicked sidebar row; none for rows without a menu.
pub fn side_menu(db: &Db, ctx: &MenuCtx, sel: &Sel) -> Vec<MenuItem> {
    match sel {
        Sel::Category(s, k) => {
            let pinned = is_pinned(ctx.categories, *s, k);
            let cur = sort_key(Some(sel), "", ctx.tab)
                .and_then(|key| db.get_setting(Some(ctx.profile), &key).ok().flatten())
                .map_or(SortMode::Provider, |v| SortMode::parse(&v));
            let mut v = vec![
                item("hide", "Hide category"),
                item("pin", if pinned { "Unpin" } else { "Pin to top" }),
                MenuItem::separator(),
                MenuItem::header("SORT"),
            ];
            for m in SortMode::ALL {
                let mark = if m == cur { "✓ " } else { "    " };
                v.push(item(
                    format!("sort:{}", m.as_str()),
                    format!("{mark}{}", m.label()),
                ));
            }
            v.push(MenuItem::separator());
            v.push(item("hidematch", "Hide matching…"));
            v
        }
        Sel::Group(_) => vec![
            item("rename", "Rename…"),
            item("editgroups", "Edit groups…"),
        ],
        _ => Vec::new(),
    }
}

/// "FR | Cinema" -> "FR |": the prefix providers use to namespace categories.
pub fn prefix_of(name: &str) -> String {
    match name.find(['|', ':', '-']) {
        Some(i) => name[..=i].trim().to_owned(),
        None => name.split_whitespace().next().unwrap_or("").to_owned(),
    }
}

pub fn set_hidden(ctx: &MenuCtx, s: SourceId, k: &str, hidden: bool) -> WriteJob {
    let (profile, tab, k) = (ctx.profile, ctx.tab, k.to_owned());
    WriteJob::new(Then::ReloadCategories, move |db| {
        db.set_category_hidden(profile, s, tab, &k, hidden)
    })
}

pub fn set_pinned(ctx: &MenuCtx, s: SourceId, k: &str, pinned: bool) -> WriteJob {
    let (profile, tab, k) = (ctx.profile, ctx.tab, k.to_owned());
    WriteJob::new(Then::ReloadCategories, move |db| {
        db.set_category_pinned(profile, s, tab, &k, pinned)
    })
}

/// Flips the pin of a category as it is now.
pub fn toggle_pin(ctx: &MenuCtx, s: SourceId, k: &str) -> WriteJob {
    set_pinned(ctx, s, k, !is_pinned(ctx.categories, s, k))
}

/// What picking menu entry `id` does for the row `sel` that opened the menu.
pub fn picked(sel: &Sel, id: &str, ctx: &MenuCtx) -> Vec<BrowseEffect> {
    let fx = match (sel, id) {
        (Sel::Category(s, k), "hide") => BrowseEffect::Write(set_hidden(ctx, *s, k, true)),
        (Sel::Category(s, k), "pin") => BrowseEffect::Write(toggle_pin(ctx, *s, k)),
        (Sel::Category(s, k), "hidematch") => {
            let name = ctx
                .categories
                .iter()
                .find(|c| c.source_id == *s && c.key == *k)
                .map(|c| prefix_of(&c.name))
                .unwrap_or_default();
            BrowseEffect::StartEdit(name)
        }
        (Sel::Category(..), _) if id.starts_with("sort:") => {
            let mode = SortMode::parse(&id["sort:".len()..]);
            let Some(key) = sort_key(Some(sel), "", ctx.tab) else {
                return Vec::new();
            };
            let profile = ctx.profile;
            BrowseEffect::Write(WriteJob::new(Then::ReloadStreams, move |db| {
                db.set_setting(Some(profile), &key, mode.as_str())
            }))
        }
        (Sel::Group(g), "rename") => {
            let name = ctx
                .groups
                .iter()
                .find(|x| x.id == *g)
                .map(|x| x.name.clone())
                .unwrap_or_default();
            BrowseEffect::OpenGroupDialog {
                id: Some(*g),
                name,
                add: None,
            }
        }
        (Sel::Group(_), "editgroups") => BrowseEffect::StartEdit(String::new()),
        _ => return Vec::new(),
    };
    vec![fx]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(key: &str, name: &str, pinned: bool) -> CategoryRow {
        CategoryRow {
            source_id: 1,
            media: MediaKind::Live,
            key: key.into(),
            name: name.into(),
            count: 1,
            hidden: false,
            pinned,
        }
    }

    fn ctx<'a>(cats: &'a [CategoryRow], groups: &'a [StreamGroup]) -> MenuCtx<'a> {
        MenuCtx {
            profile: 1,
            tab: MediaKind::Live,
            categories: cats,
            groups,
        }
    }

    #[test]
    fn prefix_splits_at_provider_separators() {
        assert_eq!(prefix_of("FR | Cinema"), "FR |");
        assert_eq!(prefix_of("UK: News"), "UK:");
        assert_eq!(prefix_of("Sports Live"), "Sports");
        assert_eq!(prefix_of(""), "");
    }

    #[test]
    fn category_menu_marks_pin_and_current_sort() {
        let db = Db::open_in_memory().unwrap();
        let p = db.create_profile("P").unwrap();
        db.set_setting(Some(p), "sort:1:live:a", "name").unwrap();
        let cats = [cat("a", "News", true)];
        let mut c = ctx(&cats, &[]);
        c.profile = p;
        let v = side_menu(&db, &c, &Sel::Category(1, "a".into()));
        assert_eq!(v[1].label, "Unpin");
        let name = v.iter().find(|m| m.id == "sort:name").unwrap();
        assert_eq!(name.label, "✓ A–Z");
        let provider = v.iter().find(|m| m.id == "sort:provider").unwrap();
        assert!(provider.label.starts_with("    "));
        assert!(side_menu(&db, &c, &Sel::Favorites).is_empty());
    }

    #[test]
    fn picked_maps_entries_to_effects() {
        let cats = [cat("a", "FR | Cinema", false)];
        let groups = [StreamGroup {
            id: 4,
            name: "Kids".into(),
            count: 0,
        }];
        let c = ctx(&cats, &groups);
        let sel = Sel::Category(1, "a".into());
        let fx = picked(&sel, "hidematch", &c);
        assert!(matches!(&fx[..], [BrowseEffect::StartEdit(f)] if f == "FR |"));
        let fx = picked(&sel, "sort:name", &c);
        let [BrowseEffect::Write(w)] = &fx[..] else {
            panic!("expected a write");
        };
        assert!(matches!(w.then, Then::ReloadStreams));
        let fx = picked(&sel, "pin", &c);
        assert!(
            matches!(&fx[..], [BrowseEffect::Write(w)] if matches!(w.then, Then::ReloadCategories))
        );
        assert!(picked(&sel, "nope", &c).is_empty());
        let g = Sel::Group(4);
        let fx = picked(&g, "rename", &c);
        assert!(matches!(
            &fx[..],
            [BrowseEffect::OpenGroupDialog { id: Some(4), name, add: None }] if name == "Kids"
        ));
        assert!(
            matches!(&picked(&g, "editgroups", &c)[..], [BrowseEffect::StartEdit(f)] if f.is_empty())
        );
        assert!(picked(&Sel::Recent, "hide", &c).is_empty());
    }
}

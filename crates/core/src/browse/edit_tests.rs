use super::*;
use crate::model::SourceKind;

fn src(id: SourceId, name: &str) -> Source {
    Source {
        id,
        name: name.into(),
        kind: SourceKind::M3uUrl,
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

fn cat(key: &str, name: &str, hidden: bool) -> CategoryRow {
    CategoryRow {
        source_id: 1,
        media: MediaKind::Live,
        key: key.into(),
        name: name.into(),
        count: 2,
        hidden,
        pinned: false,
    }
}

fn group(id: i64) -> StreamGroup {
    StreamGroup {
        id,
        name: format!("g{id}"),
        count: 0,
    }
}

fn ctx<'a>(sources: &'a [Source], cats: &'a [CategoryRow], filter: &'a str) -> EditCtx<'a> {
    EditCtx {
        profile: 1,
        tab: MediaKind::Live,
        source: None,
        sources,
        categories: cats,
        groups: &[],
        filter,
    }
}

#[test]
fn single_source_is_the_filtered_or_the_only_one() {
    let two = [src(1, "A"), src(2, "B")];
    assert_eq!(single_source(Some(2), &two), Some(2));
    assert_eq!(single_source(None, &two), None);
    assert_eq!(single_source(None, &two[..1]), Some(1));
    assert_eq!(single_source(None, &[]), None);
}

#[test]
fn view_has_hint_match_marks_and_confirm_state() {
    let db = Db::open_in_memory().unwrap();
    let sources = [src(1, "Prov")];
    let cats = [cat("a", "FR | News", false), cat("b", "UK | News", true)];
    let groups = [group(1), group(2)];
    let mut c = ctx(&sources, &cats, "fr");
    c.groups = &groups;
    let v = edit_view(&db, &c, Some(2));
    assert_eq!(v.hint, "Use ▲▼ to reorder rows. Order is saved for Prov.");
    assert!(v.can_reorder && v.has_filter);
    assert_eq!(
        v.cats.iter().map(|c| c.matched).collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(
        v.groups.iter().map(|g| g.confirm).collect::<Vec<_>>(),
        [false, true]
    );
    let two = [src(1, "A"), src(2, "B")];
    let none = edit_view(&db, &ctx(&two, &cats, ""), None);
    assert_eq!(none.hint, "Select one source to reorder categories.");
    assert!(!none.can_reorder && !none.has_filter && none.hide_new.is_none());
}

#[test]
fn bulk_hides_only_what_changes_and_needs_a_filter_for_match_ops() {
    let sources = [src(1, "S")];
    let cats = [cat("a", "FR | News", false), cat("b", "UK | News", true)];
    assert!(bulk("hide-match", &ctx(&sources, &cats, "")).is_none());
    assert!(bulk("show-match", &ctx(&sources, &cats, "")).is_none());
    assert!(bulk("bogus", &ctx(&sources, &cats, "x")).is_none());
    for what in ["show-all", "hide-all", "reset", "sort-az"] {
        let job = bulk(what, &ctx(&sources, &cats, "")).unwrap();
        assert!(matches!(job.then, Then::ReloadCategories), "{what}");
    }
    let two = [src(1, "A"), src(2, "B")];
    assert!(bulk("reset", &ctx(&two, &cats, "")).is_none());
    assert!(bulk("sort-az", &ctx(&two, &cats, "")).is_none());
    assert!(bulk("hide-all", &ctx(&two, &cats, "")).is_some());
}

#[test]
fn bulk_hide_match_writes_through_to_the_db() {
    use crate::model::{ParsedCategory, ParsedPlaylist};
    let mut db = Db::open_in_memory().unwrap();
    let p = db.ensure_default_profile().unwrap();
    let mut source = src(0, "S");
    source.url = "http://example.test/list.m3u".into();
    let s = db.add_source(p, &source).unwrap();
    let cat = |n: &str| ParsedCategory {
        media: MediaKind::Live,
        ext_key: n.into(),
        name: n.into(),
    };
    let data = ParsedPlaylist {
        categories: vec![cat("FR | News"), cat("UK | News")],
        ..Default::default()
    };
    db.replace_source_data(s, &data).unwrap();
    let cats = db.categories(p, Some(s), MediaKind::Live, true).unwrap();
    let sources = [src(s, "S")];
    let mut c = ctx(&sources, &cats, "fr");
    c.profile = p;
    (bulk("hide-match", &c).unwrap().run)(&db).unwrap();
    let after = db.categories(p, Some(s), MediaKind::Live, true).unwrap();
    let hidden: Vec<_> = after.iter().map(|c| (c.name.as_str(), c.hidden)).collect();
    assert!(hidden.contains(&("FR | News", true)) && hidden.contains(&("UK | News", false)));
}

#[test]
fn move_item_swaps_within_bounds_only() {
    let mut v = [1, 2, 3];
    assert!(move_item(&mut v, 0, 1));
    assert_eq!(v, [2, 1, 3]);
    assert!(!move_item(&mut v, 0, -1));
    assert!(!move_item(&mut v, 2, 1));
    assert!(move_item(&mut v, 2, -1));
    assert_eq!(v, [2, 3, 1]);
}

#[test]
fn moving_a_category_needs_a_single_source_and_reorders_in_place() {
    let mut cats = [cat("a", "A", false), cat("b", "B", false)];
    assert!(move_category(&mut cats, None, 1, MediaKind::Live, 0, 1).is_none());
    assert_eq!(cats[0].key, "a");
    assert!(move_category(&mut cats, Some(1), 1, MediaKind::Live, 0, -1).is_none());
    assert!(move_category(&mut cats, Some(1), 1, MediaKind::Live, 0, 1).is_some());
    assert_eq!(cats[0].key, "b");
    let mut groups = [group(1), group(2)];
    let job = move_group(&mut groups, 1, -1).unwrap();
    assert!(matches!(job.then, Then::PushSidebar));
    assert_eq!(groups[0].id, 2);
}

#[test]
fn group_delete_needs_two_clicks_on_the_same_group() {
    let groups = [group(1), group(2)];
    let mut confirm = None;
    assert!(matches!(
        delete_click(&mut confirm, &groups, 5),
        DeleteStep::Ignore
    ));
    assert!(matches!(
        delete_click(&mut confirm, &groups, 0),
        DeleteStep::Confirm
    ));
    assert_eq!(confirm, Some(1));
    assert!(matches!(
        delete_click(&mut confirm, &groups, 1),
        DeleteStep::Confirm
    ));
    assert_eq!(confirm, Some(2));
    assert!(matches!(
        delete_click(&mut confirm, &groups, 1),
        DeleteStep::Delete(2)
    ));
    assert_eq!(confirm, None);
}

#[test]
fn hide_new_needs_a_single_source() {
    assert!(set_hide_new(1, None, true).is_none());
    assert!(matches!(
        set_hide_new(1, Some(1), true).unwrap().then,
        Then::PushEdit
    ));
}

#[test]
fn toggles_flip_the_current_state() {
    let sources = [src(1, "S")];
    let cats = [cat("a", "A", true)];
    let c = ctx(&sources, &cats, "");
    assert!(toggle_hidden(&c, 0).is_some() && toggle_pinned(&c, 0).is_some());
    assert!(toggle_hidden(&c, 1).is_none() && toggle_pinned(&c, 1).is_none());
}

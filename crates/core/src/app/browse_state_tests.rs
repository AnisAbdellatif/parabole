use super::*;
use crate::model::{ParsedCategory, ParsedPlaylist, ParsedStream, Source, SourceKind, StreamGroup};
use crate::smart::{Variant, group};

fn cat(source_id: i64, key: &str, hidden: bool) -> CategoryRow {
    CategoryRow {
        source_id,
        media: MediaKind::Live,
        key: key.into(),
        name: key.into(),
        count: 1,
        hidden,
        pinned: false,
    }
}

fn grp(id: i64) -> StreamGroup {
    StreamGroup {
        id,
        name: format!("g{id}"),
        count: 0,
    }
}

#[test]
fn selection_valid_per_variant() {
    let (g, c) = ([grp(1)], [cat(7, "a", false)]);
    let live = MediaKind::Live;
    let ok = |sel: Sel, smart, tab| selection_valid(Some(&sel), smart, tab, &g, &c);
    assert!(ok(Sel::Group(1), false, live));
    assert!(!ok(Sel::Group(2), false, live));
    assert!(ok(Sel::Category(7, "a".into()), false, live));
    assert!(!ok(Sel::Category(7, "b".into()), false, live));
    assert!(ok(Sel::Favorites, false, live));
    assert!(ok(Sel::Continue, false, MediaKind::Movie));
    assert!(!ok(Sel::Continue, false, live));
    assert!(ok(Sel::Quality(0), true, live));
    assert!(!ok(Sel::Quality(0), false, live));
    assert!(!ok(Sel::Quality(200), true, live));
    assert!(!ok(Sel::Favorites, true, live));
    assert!(!selection_valid(None, false, live, &g, &c));
}

#[test]
fn invalid_selection_falls_back() {
    let c = [cat(7, "hid", true), cat(7, "a", false)];
    let live = MediaKind::Live;
    let first = Some(Sel::Category(7, "a".into()));
    assert_eq!(valid_selection(None, false, live, &[], &c), first);
    assert_eq!(
        valid_selection(Some(Sel::Group(9)), false, live, &[], &c),
        first
    );
    assert_eq!(
        valid_selection(Some(Sel::Recent), false, live, &[], &c),
        Some(Sel::Recent)
    );
    assert_eq!(
        valid_selection(None, true, live, &[], &c),
        Some(Sel::Quality(Bucket::All.index()))
    );
    assert_eq!(valid_selection(None, false, live, &[], &[]), None);
}

fn seeded() -> (Db, ProfileId, SourceId) {
    let mut db = Db::open_in_memory().unwrap();
    let p = db.ensure_default_profile().unwrap();
    let source = Source {
        id: 0,
        name: "A".into(),
        kind: SourceKind::M3uUrl,
        url: "http://example.test/list.m3u".into(),
        mirrors: vec![],
        username: None,
        password: None,
        user_agent: None,
        output_format: None,
        last_refresh: None,
        last_error: None,
    };
    let s = db.add_source(p, &source).unwrap();
    let stream = |key: &str, name: &str| ParsedStream {
        media: MediaKind::Live,
        ext_key: key.into(),
        category_key: Some("a".into()),
        name: name.into(),
        ..Default::default()
    };
    let data = ParsedPlaylist {
        categories: vec![ParsedCategory {
            media: MediaKind::Live,
            ext_key: "a".into(),
            name: "Cat a".into(),
        }],
        streams: vec![stream("1", "Canal One"), stream("2", "Other")],
        ..Default::default()
    };
    db.replace_source_data(s, &data).unwrap();
    db.set_favorite(p, s, MediaKind::Live, "2", true).unwrap();
    (db, p, s)
}

fn names(rows: &[StreamRow]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

#[test]
fn streams_dispatch_follows_search_then_selection() {
    let (db, profile, s) = seeded();
    let mut st = BrowseState::default();
    let mut run = |sel_: Option<Sel>, search: &str| {
        let q = StreamsQuery {
            profile,
            tab: MediaKind::Live,
            source: None,
            sel: sel_.as_ref(),
            search,
            smart: &[],
        };
        st.streams(&db, &q)
    };
    let cat_a = Some(Sel::Category(s, "a".into()));
    assert_eq!(names(&run(cat_a.clone(), "").0), ["Canal One", "Other"]);
    assert_eq!(names(&run(cat_a, "canal").0), ["Canal One"]);
    assert_eq!(names(&run(Some(Sel::Favorites), "").0), ["Other"]);
    assert!(run(Some(Sel::Recent), "").0.is_empty());
    assert!(run(None, "").0.is_empty());
    assert!(run(Some(Sel::Quality(0)), "").0.is_empty());
}

#[test]
fn quality_selection_lists_smart_channels() {
    let (db, profile, s) = seeded();
    let rows = db
        .streams_in_category(profile, s, MediaKind::Live, "a", false)
        .unwrap();
    let smart = group(
        rows.into_iter()
            .map(|row| Variant { row, quality: None })
            .collect(),
    );
    let q = StreamsQuery {
        profile,
        tab: MediaKind::Live,
        source: None,
        sel: Some(&Sel::Quality(Bucket::All.index())),
        search: "",
        smart: &smart,
    };
    let (rows, err) = BrowseState::default().streams(&db, &q);
    assert_eq!((names(&rows), err), (vec!["Canal One", "Other"], None));
}

#[test]
fn sort_key_only_for_plain_category_lists() {
    let sel = Sel::Category(3, "k".into());
    assert_eq!(
        sort_key(Some(&sel), "", MediaKind::Movie).as_deref(),
        Some("sort:3:movie:k")
    );
    assert_eq!(sort_key(Some(&sel), "x", MediaKind::Movie), None);
    assert_eq!(sort_key(Some(&Sel::Favorites), "", MediaKind::Movie), None);
}

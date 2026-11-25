use super::*;

fn src(id: SourceId, name: &str) -> Source {
    Source {
        id,
        name: name.into(),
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

fn cat(source: SourceId, key: &str, name: &str, pinned: bool, hidden: bool) -> CategoryRow {
    CategoryRow {
        source_id: source,
        media: MediaKind::Live,
        key: key.into(),
        name: name.into(),
        count: 3,
        hidden,
        pinned,
    }
}

fn rows(
    tab: MediaKind,
    sources: &[Source],
    groups: &[StreamGroup],
    cats: &[CategoryRow],
    filter: &str,
) -> Vec<SideRowView> {
    sidebar_rows(&SidebarCtx {
        tab,
        source: None,
        sources,
        groups,
        categories: cats,
        filter,
    })
}

fn labels(v: &[SideRowView]) -> Vec<String> {
    v.iter()
        .map(|r| match r {
            SideRowView::Header(t) => format!("# {t}"),
            SideRowView::GroupsHeader => "# MY GROUPS".into(),
            SideRowView::Item { label, .. }
            | SideRowView::Group { label, .. }
            | SideRowView::Category { label, .. } => label.clone(),
        })
        .collect()
}

#[test]
fn filter_matches_case_insensitive_substring() {
    assert!(contains_ci("AR| BEIN SPORTS ⁸ᴷ", ""));
    assert!(contains_ci("AR| BEIN SPORTS ⁸ᴷ", "bein"));
    assert!(contains_ci("FR | Cinéma", "CINÉ"));
    assert!(!contains_ci("FR | Cinema", "sport"));
}

#[test]
fn unpinned_only_is_plain_categories_and_live_has_no_continue() {
    let cats = [
        cat(1, "a", "News", false, false),
        cat(1, "h", "Hidden", false, true),
    ];
    let v = rows(MediaKind::Live, &[src(1, "S")], &[], &cats, "");
    assert_eq!(
        labels(&v),
        ["Favorites", "Recent", "# MY GROUPS", "# CATEGORIES", "News"]
    );
    let movies = rows(MediaKind::Movie, &[src(1, "S")], &[], &cats, "");
    assert_eq!(labels(&movies)[2], "Continue watching");
}

#[test]
fn pinned_rows_split_the_list() {
    let cats = [
        cat(1, "a", "News", false, false),
        cat(1, "b", "Sport", true, false),
    ];
    let v = rows(MediaKind::Live, &[src(1, "S")], &[], &cats, "");
    assert_eq!(
        labels(&v)[3..],
        ["# PINNED", "Sport", "# ALL CATEGORIES", "News"]
    );
}

#[test]
fn several_sources_prefix_the_label() {
    let cats = [cat(2, "a", "News", false, false)];
    let sources = [src(1, "A"), src(2, "B")];
    let v = rows(MediaKind::Live, &sources, &[], &cats, "");
    assert_eq!(labels(&v).last().unwrap(), "B · News");
    assert!(show_source_prefix(None, &sources));
    assert!(!show_source_prefix(Some(2), &sources));
    assert!(!show_source_prefix(None, &sources[..1]));
}

#[test]
fn filter_drops_non_matching_and_reports_no_match() {
    let groups = [StreamGroup {
        id: 1,
        name: "Kids".into(),
        count: 2,
    }];
    let cats = [cat(1, "a", "News", false, false)];
    let sources = [src(1, "S")];
    let v = rows(MediaKind::Live, &sources, &groups, &cats, "ne");
    assert_eq!(
        labels(&v)[2..],
        ["# CATEGORIES", "News"],
        "no groups match, so no MY GROUPS header"
    );
    let none = rows(MediaKind::Live, &sources, &groups, &cats, "zzz");
    assert_eq!(labels(&none).last().unwrap(), "# No categories match");
    let only_group = rows(MediaKind::Live, &sources, &groups, &cats, "kid");
    assert_eq!(labels(&only_group)[2..], ["# MY GROUPS", "Kids"]);
}

#[test]
fn order_selection_and_first_list_row() {
    let cats = [cat(1, "a", "News", false, false)];
    let v = rows(MediaKind::Live, &[src(1, "S")], &[], &cats, "");
    let order = sidebar_order(&v);
    assert_eq!(
        order,
        [Sel::Favorites, Sel::Recent, Sel::Category(1, "a".into())]
    );
    assert_eq!(first_list_row(&v), Some(Sel::Category(1, "a".into())));
    assert_eq!(selected_index(&v, Some(&Sel::Recent)), Some(1));
    assert_eq!(selected_index(&v, Some(&Sel::Group(9))), None);
    assert_eq!(selected_index(&v, None), None);
}

#[test]
fn step_clamps_and_starts_from_the_top() {
    let order = [Sel::Favorites, Sel::Recent, Sel::Continue];
    assert_eq!(
        step_sel(&order, Some(&Sel::Favorites), 1),
        Some(Sel::Recent)
    );
    assert_eq!(step_sel(&order, Some(&Sel::Recent), 5), Some(Sel::Continue));
    assert_eq!(step_sel(&order, Some(&Sel::Continue), 1), None);
    assert_eq!(step_sel(&order, Some(&Sel::Favorites), -1), None);
    assert_eq!(step_sel(&order, None, 1), Some(Sel::Favorites));
    assert_eq!(
        step_sel(&order, Some(&Sel::Group(3)), -1),
        Some(Sel::Favorites)
    );
    assert_eq!(step_sel(&order, Some(&Sel::Recent), 0), None);
    assert_eq!(step_sel(&[], None, 1), None);
}

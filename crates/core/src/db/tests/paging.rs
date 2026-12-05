use super::*;

fn keys(rows: &[StreamRow]) -> Vec<String> {
    rows.iter().map(|r| r.key.clone()).collect()
}

fn seed_category(db: &mut Db, source: SourceId, cat_key: &str, count: usize) {
    let streams: Vec<(String, String)> = (0..count)
        .map(|i| (format!("k{i:04}"), format!("Stream {i:04}")))
        .collect();
    let refs: Vec<(&str, &str, &str)> = streams
        .iter()
        .map(|(k, n)| (k.as_str(), cat_key, n.as_str()))
        .collect();
    db.replace_source_data(source, &playlist(&[cat_key], &refs))
        .unwrap();
}

#[test]
fn streams_in_category_page_slices_in_provider_order() {
    let (mut db, p, s) = setup();
    let m = MediaKind::Live;
    seed_category(&mut db, s, "cat", 25);

    let (p0, t0) = db
        .streams_in_category_page(p, s, m, "cat", false, 0, 10)
        .unwrap();
    assert_eq!(t0, 25);
    assert_eq!(p0.len(), 10);

    let (p1, t1) = db
        .streams_in_category_page(p, s, m, "cat", false, 10, 10)
        .unwrap();
    assert_eq!(t1, 25);
    assert_eq!(p1.len(), 10);
    assert_eq!(
        keys(&p1),
        (10..20).map(|i| format!("k{i:04}")).collect::<Vec<_>>()
    );

    let (p2, t2) = db
        .streams_in_category_page(p, s, m, "cat", false, 20, 10)
        .unwrap();
    assert_eq!(t2, 25);
    assert_eq!(p2.len(), 5);

    let (p3, t3) = db
        .streams_in_category_page(p, s, m, "cat", false, 30, 10)
        .unwrap();
    assert_eq!(t3, 25);
    assert!(p3.is_empty());

    let combined: Vec<StreamRow> = [p0, p1, p2, p3].into_iter().flatten().collect();
    let all = db.streams_in_category(p, s, m, "cat", false).unwrap();
    assert_eq!(combined, all);
}

#[test]
fn streams_in_category_page_respects_include_hidden() {
    let (mut db, p, s) = setup();
    let m = MediaKind::Live;
    seed_category(&mut db, s, "cat", 5);
    db.set_stream_hidden(p, s, m, "k0002", true).unwrap();

    let (visible, total_visible) = db
        .streams_in_category_page(p, s, m, "cat", false, 0, 10)
        .unwrap();
    assert_eq!(total_visible, 4);
    assert_eq!(keys(&visible), ["k0000", "k0001", "k0003", "k0004"]);

    let (all, total_all) = db
        .streams_in_category_page(p, s, m, "cat", true, 0, 10)
        .unwrap();
    assert_eq!(total_all, 5);
    assert_eq!(keys(&all), ["k0000", "k0001", "k0002", "k0003", "k0004"]);
}

#[test]
fn streams_in_category_page_clamps_limit_to_1000() {
    let (mut db, p, s) = setup();
    let m = MediaKind::Live;
    seed_category(&mut db, s, "cat", 1050);

    let (rows, total) = db
        .streams_in_category_page(p, s, m, "cat", false, 0, 5000)
        .unwrap();
    assert_eq!(total, 1050);
    assert_eq!(rows.len(), 1000);
}

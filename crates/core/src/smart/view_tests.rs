use super::*;
use crate::model::Quality;
use crate::smart::{Variant, group};

fn row(id: i64, name: &str, media: MediaKind) -> StreamRow {
    StreamRow {
        id,
        source_id: 1,
        media,
        key: id.to_string(),
        name: name.into(),
        num: None,
        logo: None,
        favorite: false,
        hidden: false,
        missing: false,
        progress: None,
        resume_episode: None,
    }
}

fn v(id: i64, name: &str, height: Option<i64>) -> Variant {
    Variant {
        row: row(id, name, MediaKind::Live),
        quality: height.map(|h| Quality {
            height: Some(h),
            ..Default::default()
        }),
    }
}

fn channels() -> Vec<Channel> {
    group(vec![
        v(1, "TF1 HD", Some(720)),
        v(2, "TF1 FHD", Some(1080)),
        v(3, "Arte", None),
    ])
}

#[test]
fn sidebar_lists_non_empty_buckets_then_the_scanner() {
    let rows = smart_sidebar(&channels(), None, false);
    let labels: Vec<_> = rows
        .iter()
        .map(|r| match r {
            SideRowView::Header(l) => format!("# {l}"),
            SideRowView::Item { label, count, .. } => format!("{label}:{count:?}"),
            _ => "?".into(),
        })
        .collect();
    assert_eq!(
        labels,
        [
            "# QUALITY",
            "All channels:Some(2)",
            "Full HD:Some(1)",
            "Quality unknown:Some(1)",
            "# QUALITY SCAN",
            "Choose categories…:None",
            "Pause scan:None",
            "Rescan all:None",
        ]
    );
    let empty = smart_sidebar(&[], None, true);
    assert!(
        matches!(&empty[1], SideRowView::Item { label, count: Some(0), .. } if label == "All channels")
    );
    assert!(matches!(&empty[2], SideRowView::Header(h) if h == "QUALITY SCAN · paused"));
}

#[test]
fn smart_list_needs_the_tab_a_bucket_and_no_search() {
    let q = Sel::Quality(0);
    assert!(is_smart_list(true, "", Some(&q)));
    assert!(!is_smart_list(false, "", Some(&q)));
    assert!(!is_smart_list(true, "x", Some(&q)));
    assert!(!is_smart_list(true, "", Some(&Sel::Favorites)));
    assert!(!is_smart_list(true, "", None));
}

#[test]
fn badges_for_channels_or_measured_live_rows() {
    let db = Db::open_in_memory().unwrap();
    let ch = channels();
    let b = row_badges(&db, &[], Some(&ch));
    assert_eq!(b.len(), 2);
    assert_eq!(b[&2], "1080p · 2 versions");
    // non-smart: movies are skipped, and no live rows means no lookup at all
    let movie = row(5, "Film", MediaKind::Movie);
    assert!(row_badges(&db, &[movie], None).is_empty());
    // unmeasured live rows get no badge
    let live = row(6, "Live", MediaKind::Live);
    assert!(row_badges(&db, &[live], None).is_empty());
}

#[test]
fn next_variant_follows_rank_order() {
    let ch = channels();
    assert_eq!(next_variant(&ch, 2).map(|r| r.id), Some(1));
    assert_eq!(next_variant(&ch, 1).map(|r| r.id), None);
    assert_eq!(next_variant(&ch, 3).map(|r| r.id), None);
    assert_eq!(next_variant(&ch, 99).map(|r| r.id), None);
}

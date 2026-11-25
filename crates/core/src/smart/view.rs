//! Smart tab views: quality-bucket sidebar, row quality badges, the next variant to try.
use super::scan_view::scan_rows;
use super::{Bucket, Channel, badge, quality_label};
use crate::app::state::Sel;
use crate::browse::sidebar::SideRowView;
use crate::db::Db;
use crate::model::{MediaKind, StreamRow};
use crate::worker::ScanStatus;
use std::collections::HashMap;

/// QUALITY header, a row per non-empty bucket (All always), then the scanner section.
pub fn smart_sidebar(
    channels: &[Channel],
    status: Option<&ScanStatus>,
    paused: bool,
) -> Vec<SideRowView> {
    let mut v = vec![SideRowView::Header("QUALITY".into())];
    for b in Bucket::ALL {
        let n = channels.iter().filter(|c| b.contains(c)).count();
        if n > 0 || b == Bucket::All {
            v.push(SideRowView::Item {
                id: Sel::Quality(b.index()).to_id(),
                label: b.label().into(),
                count: Some(n as i64),
                icon: None,
            });
        }
    }
    v.extend(scan_rows(status, paused));
    v
}

/// The list shows Smart channels (a quality bucket, no search) rather than plain stream rows.
pub fn is_smart_list(smart_tab: bool, search: &str, sel: Option<&Sel>) -> bool {
    smart_tab && search.is_empty() && matches!(sel, Some(Sel::Quality(_)))
}

/// Smart rows (`smart_list`: the channels) get their channel badge; other live rows their
/// measured quality.
pub fn row_badges(
    db: &Db,
    rows: &[StreamRow],
    smart_list: Option<&[Channel]>,
) -> HashMap<i64, String> {
    if let Some(channels) = smart_list {
        return channels
            .iter()
            .map(|c| (c.variants[0].row.id, badge(c)))
            .collect();
    }
    let ids: Vec<i64> = rows
        .iter()
        .filter(|r| r.media == MediaKind::Live)
        .map(|r| r.id)
        .collect();
    if ids.is_empty() {
        return HashMap::new();
    }
    // Badges are a hint; a failed lookup just shows none.
    let quality = db.quality_by_stream(&ids).unwrap_or_default();
    quality
        .iter()
        .filter_map(|(id, q)| Some((*id, quality_label(q)?)))
        .collect()
}

/// Next variant of the failed stream's Smart channel, if any.
pub fn next_variant(channels: &[Channel], failed: i64) -> Option<&StreamRow> {
    channels.iter().find_map(|c| {
        let at = c.variants.iter().position(|v| v.row.id == failed)?;
        c.variants.get(at + 1).map(|v| &v.row)
    })
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

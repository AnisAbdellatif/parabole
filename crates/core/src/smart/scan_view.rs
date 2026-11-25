//! The Smart tab's "QUALITY SCAN" sidebar section and what its entries do.
use crate::browse::effect::{Then, WriteJob};
use crate::browse::sidebar::SideRowView;
use crate::epg::format::now_secs;
use crate::model::ProfileId;
use crate::worker::{ScanControl, ScanStatus};
use std::sync::atomic::Ordering;

/// 8300 -> "8,300".
pub fn thousands(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn header(status: Option<&ScanStatus>, paused: bool) -> String {
    let tail = match status {
        Some(ScanStatus::Unavailable) => "ffprobe not found".to_string(),
        _ if paused => "paused".to_string(),
        Some(ScanStatus::Idle { .. }) => "done".to_string(),
        Some(ScanStatus::Running { done, total }) => {
            format!("{} / {}", thousands(*done), thousands(*total))
        }
        None => return "QUALITY SCAN".into(),
    };
    format!("QUALITY SCAN · {tail}")
}

fn action_row(id: &str, label: &str) -> SideRowView {
    SideRowView::Item {
        id: id.into(),
        label: label.into(),
        count: None,
        icon: None,
    }
}

pub fn scan_rows(status: Option<&ScanStatus>, paused: bool) -> Vec<SideRowView> {
    vec![
        SideRowView::Header(header(status, paused)),
        action_row("scan:choose", "Choose categories…"),
        action_row(
            "scan:pause",
            if paused { "Resume scan" } else { "Pause scan" },
        ),
        action_row("scan:rescan", "Rescan all"),
    ]
}

pub fn is_paused(ctl: &ScanControl) -> bool {
    ctl.paused.load(Ordering::Relaxed)
}

pub fn toggle_pause(ctl: &ScanControl) {
    ctl.paused.fetch_xor(true, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanAction {
    Choose,
    TogglePause,
    Rescan,
}

/// A `scan:*` sidebar id; None for any other id.
pub fn parse_action(id: &str) -> Option<ScanAction> {
    match id {
        "scan:choose" => Some(ScanAction::Choose),
        "scan:pause" => Some(ScanAction::TogglePause),
        "scan:rescan" => Some(ScanAction::Rescan),
        _ => None,
    }
}

/// Makes the scanner re-probe every channel; toasts once the mark is saved.
pub fn rescan_job(profile: ProfileId) -> WriteJob {
    let now = now_secs();
    WriteJob::new(Then::ToastOnOk("Rescanning…"), move |db| {
        db.set_scan_since(profile, now)
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum StatusReload {
    /// Not on the Smart tab: nothing to repaint.
    None,
    PushSidebar,
    /// A scan just finished: qualities changed, so Smart data is stale.
    ReloadCategories,
}

pub fn on_status(smart_tab: bool, prev: Option<&ScanStatus>, new: &ScanStatus) -> StatusReload {
    let finished =
        matches!(prev, Some(ScanStatus::Running { .. })) && matches!(new, ScanStatus::Idle { .. });
    match (smart_tab, finished) {
        (false, _) => StatusReload::None,
        (true, true) => StatusReload::ReloadCategories,
        (true, false) => StatusReload::PushSidebar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_text() {
        assert_eq!(thousands(8300), "8,300");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(12), "12");
        let run = ScanStatus::Running {
            done: 1240,
            total: 8300,
        };
        assert_eq!(header(Some(&run), false), "QUALITY SCAN · 1,240 / 8,300");
        assert_eq!(header(Some(&run), true), "QUALITY SCAN · paused");
        let idle = ScanStatus::Idle { done: 1, total: 1 };
        assert_eq!(header(Some(&idle), false), "QUALITY SCAN · done");
        let none = header(Some(&ScanStatus::Unavailable), true);
        assert_eq!(none, "QUALITY SCAN · ffprobe not found");
        assert_eq!(header(None, false), "QUALITY SCAN");
        // paused is checked before "no status yet"
        assert_eq!(header(None, true), "QUALITY SCAN · paused");
    }

    #[test]
    fn rows_toggle_the_pause_label() {
        let labels = |paused| {
            scan_rows(None, paused)
                .iter()
                .map(|r| match r {
                    SideRowView::Item { label, .. } | SideRowView::Header(label) => label.clone(),
                    _ => String::new(),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(false),
            [
                "QUALITY SCAN",
                "Choose categories…",
                "Pause scan",
                "Rescan all"
            ]
        );
        assert_eq!(labels(true)[2], "Resume scan");
    }

    #[test]
    fn actions_parse_and_other_ids_do_not() {
        assert_eq!(parse_action("scan:choose"), Some(ScanAction::Choose));
        assert_eq!(parse_action("scan:pause"), Some(ScanAction::TogglePause));
        assert_eq!(parse_action("scan:rescan"), Some(ScanAction::Rescan));
        assert_eq!(parse_action("scan:other"), None);
        assert_eq!(parse_action("q:1"), None);
    }

    #[test]
    fn pause_flag_toggles() {
        let ctl = ScanControl::default();
        assert!(!is_paused(&ctl));
        toggle_pause(&ctl);
        assert!(is_paused(&ctl));
        toggle_pause(&ctl);
        assert!(!is_paused(&ctl));
    }

    #[test]
    fn status_reloads_only_on_smart_and_only_when_a_scan_finished() {
        let run = ScanStatus::Running { done: 1, total: 2 };
        let idle = ScanStatus::Idle { done: 2, total: 2 };
        assert_eq!(
            on_status(true, Some(&run), &idle),
            StatusReload::ReloadCategories
        );
        assert_eq!(on_status(true, Some(&run), &run), StatusReload::PushSidebar);
        assert_eq!(on_status(true, None, &idle), StatusReload::PushSidebar);
        assert_eq!(
            on_status(true, Some(&idle), &idle),
            StatusReload::PushSidebar
        );
        assert_eq!(on_status(false, Some(&run), &idle), StatusReload::None);
        assert_eq!(on_status(false, None, &run), StatusReload::None);
    }
}

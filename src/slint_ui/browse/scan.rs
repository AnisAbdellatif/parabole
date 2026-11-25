//! Smart tab "QUALITY SCAN" sidebar actions (rows and rules are core's: `smart::scan_view`).
use super::effects::write;
use crate::slint_ui::state::SlintApp;
use parabole_core::smart::scan_view::{
    ScanAction, StatusReload, on_status as status_reload, parse_action, rescan_job, toggle_pause,
};
use parabole_core::worker::ScanStatus;

/// Handles a `scan:*` sidebar id; false for any other id.
pub fn action(a: &mut SlintApp, id: &str) -> bool {
    let Some(act) = parse_action(id) else {
        return false;
    };
    match act {
        ScanAction::Choose => a.open_scan_dialog(),
        ScanAction::TogglePause => {
            toggle_pause(&a.core.worker.scan);
            a.push_sidebar();
        }
        ScanAction::Rescan => write(a, rescan_job(a.profile())),
    }
    true
}

/// Stores the scanner status; reloads Smart data only when a scan just finished.
pub fn on_status(a: &mut SlintApp, s: ScanStatus) {
    let reload = status_reload(a.core.state.smart, a.core.scan_status.as_ref(), &s);
    a.core.scan_status = Some(s);
    match reload {
        StatusReload::None => {}
        StatusReload::PushSidebar => a.push_sidebar(),
        StatusReload::ReloadCategories => a.reload_categories(),
    }
}

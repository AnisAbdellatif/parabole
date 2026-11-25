//! Group dialog opening and the groups list refresh (the write jobs live in core).
use crate::slint_ui::BrowseApi;
use crate::slint_ui::state::SlintApp;
use parabole_core::model::SourceId;
use slint::ComponentHandle;
use std::time::Duration;

/// Row to add to the group the dialog creates; read by `slint_ui::wiring` when it opens the dialog.
pub struct GroupCtx {
    pub add: Option<(SourceId, String)>,
}

pub fn refresh_groups(a: &mut SlintApp) {
    if let Some(e) = a.core.reload_groups() {
        a.toast(e);
    }
    a.push_sidebar();
}

/// Stores the dialog context and asks the dialog layer (wired at merge) to open "group".
pub fn open_group_dialog(
    a: &mut SlintApp,
    id: Option<i64>,
    name: String,
    add: Option<(SourceId, String)>,
) {
    a.browse.group_ctx = Some(GroupCtx { add });
    if let Some(w) = a.win.upgrade() {
        let api = w.global::<BrowseApi>();
        api.set_group_ctx_id(id.map_or(-1, |i| i as i32));
        api.set_group_ctx_name(name.into());
    }
    request_dialog(a, "group");
}

/// Deferred: callbacks must not fire from inside `with_app`.
pub fn request_dialog(a: &SlintApp, which: &'static str) {
    let win = a.win.clone();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(w) = win.upgrade() {
            w.global::<BrowseApi>().invoke_request_dialog(which.into());
        }
    });
}

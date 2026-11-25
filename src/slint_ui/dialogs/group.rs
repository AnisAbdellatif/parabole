//! Group dialog (mirrors `ui/group_dialog.rs` and `save_group` in `ui/group_actions.rs`).
use super::{AppWindow, DialogApi};
use crate::slint_ui::state::{SlintApp, with_app};
use parabole_core::browse::groups;
use slint::ComponentHandle;

impl SlintApp {
    fn save_group_from_dialog(&mut self) {
        let Some(w) = self.win.upgrade() else { return };
        let api = w.global::<DialogApi>();
        let (id, source) = (api.get_group_id(), api.get_group_add_source());
        let add = (source >= 0).then(|| (i64::from(source), api.get_group_add_key().to_string()));
        let id = (id >= 0).then(|| i64::from(id));
        let Some(res) = groups::save(
            &self.core.db,
            self.profile(),
            self.core.state.tab,
            id,
            &api.get_group_name(),
            add,
        ) else {
            return;
        };
        self.report(res);
        self.close_dialog();
        self.reload_categories();
    }
}

pub fn connect(win: &AppWindow) {
    win.global::<DialogApi>().on_group_save(|| {
        with_app(|a| a.save_group_from_dialog());
    });
}

//! Smart tab wiring: quality-bucket sidebar, channel rows and quality badges (core: `smart::view`).
use crate::slint_ui::state::SlintApp;
use parabole_core::model::StreamRow;
use parabole_core::smart::scan_view::is_paused;
use parabole_core::smart::view::{is_smart_list, next_variant, row_badges, smart_sidebar};
use std::collections::HashMap;

impl SlintApp {
    pub fn push_smart_sidebar(&self) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        let paused = is_paused(&self.core.worker.scan);
        let rows = smart_sidebar(&self.core.smart, self.core.scan_status.as_ref(), paused);
        self.apply_sidebar(&win, rows);
    }

    /// Smart rows get their channel badge; other live rows their measured quality.
    pub fn row_badges(&self, rows: &[StreamRow]) -> HashMap<i64, String> {
        let c = &self.core;
        let list = is_smart_list(c.state.smart, &c.search_applied, c.state.sel.as_ref())
            .then_some(c.smart.as_slice());
        row_badges(&c.db, rows, list)
    }

    /// Next variant of the failed stream's Smart channel, if any.
    pub fn smart_next_variant(&self, failed: i64) -> Option<&StreamRow> {
        next_variant(&self.core.smart, failed)
    }
}

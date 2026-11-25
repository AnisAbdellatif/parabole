//! Settings → TV guides tab: list, enable, order, add, remove, refresh. Changes apply immediately.
use super::{AppWindow, DialogApi};
use crate::slint_ui::GuideRowItem;
use crate::slint_ui::state::{SlintApp, with_app};
use parabole_core::db::Db;
use parabole_core::epg::format::now_secs;
use parabole_core::epg::guides_dialog as guides;
use parabole_core::worker::Command;
use slint::{ComponentHandle, ModelRc, VecModel};

impl SlintApp {
    pub(super) fn push_guides(&self) {
        let Some(w) = self.win.upgrade() else { return };
        let rows: Vec<GuideRowItem> = guides::rows(&self.core.db, now_secs())
            .into_iter()
            .map(|g| GuideRowItem {
                id: g.id as i32,
                name: g.name.into(),
                detail: g.detail.into(),
                enabled: g.enabled,
                removable: g.removable,
                error: g.error,
            })
            .collect();
        let api = w.global::<DialogApi>();
        api.set_guides_have_added(rows.iter().any(|r| r.removable));
        api.set_guides(ModelRc::new(VecModel::from(rows)));
        let n = guides::suggested(&self.core.db).map_or(0, |s| s.len());
        api.set_guide_suggest_count(n as i32);
    }

    /// Runs a guide change, sends the commands it returns, reports an error, and refreshes the list.
    /// Returns whether the change succeeded.
    fn guide_action(&mut self, f: impl FnOnce(&Db) -> anyhow::Result<Vec<Command>>) -> bool {
        let ok = match f(&self.core.db) {
            Ok(cmds) => {
                cmds.into_iter().for_each(|c| self.core.worker.send(c));
                true
            }
            Err(e) => {
                self.toast(format!("{e:#}"));
                false
            }
        };
        self.push_guides();
        ok
    }

    fn add_suggested(&mut self) {
        match guides::add_suggested(&self.core.db) {
            Ok((cmds, text)) => {
                cmds.into_iter().for_each(|c| self.core.worker.send(c));
                self.toast(text);
            }
            Err(e) => self.toast(format!("{e:#}")),
        }
        self.push_guides();
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<DialogApi>();
    api.on_guide_added(|url| {
        with_app(|a| {
            if a.guide_action(|db| guides::add(db, &url))
                && let Some(w) = a.win.upgrade()
            {
                w.global::<DialogApi>().set_guide_url("".into());
            }
        });
    });
    api.on_guide_toggled(|id| {
        with_app(|a| a.guide_action(|db| guides::toggle(db, id.into())));
    });
    api.on_guide_moved(|id, d| {
        with_app(|a| a.guide_action(|db| guides::move_by(db, id.into(), d.into())));
    });
    api.on_guide_removed(|id| {
        with_app(|a| a.guide_action(|db| guides::remove(db, id.into())));
    });
    api.on_guides_add_suggested(|| {
        with_app(|a| a.add_suggested());
    });
    api.on_guides_remove_added(|| {
        with_app(|a| a.guide_action(guides::remove_added));
    });
    api.on_guides_refresh_all(|| {
        with_app(|a| a.guide_action(guides::refresh_all));
    });
}

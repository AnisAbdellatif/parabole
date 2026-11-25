//! Quality scan category picker: which live categories the background scanner probes.
use super::{AppWindow, DialogApi};
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{ScanApi, ScanCat};
use parabole_core::smart::scan_picker::Preset;
use slint::{ComponentHandle, ModelRc, VecModel};

impl SlintApp {
    pub(crate) fn open_scan_dialog(&mut self) {
        let profile = self.profile();
        if let Err(e) = self
            .core
            .dialogs
            .scan
            .load(&self.core.db, profile, &self.core.sources)
        {
            return self.toast(format!("{e:#}"));
        }
        if let Some(w) = self.win.upgrade() {
            w.global::<ScanApi>().set_filter("".into());
            w.global::<DialogApi>().set_open("scan".into());
        }
        self.push_scan_rows();
    }

    fn scan_filter(&self) -> String {
        let w = self.win.upgrade();
        w.map(|w| w.global::<ScanApi>().get_filter().to_string())
            .unwrap_or_default()
    }

    fn push_scan_rows(&self) {
        let Some(w) = self.win.upgrade() else { return };
        let rows: Vec<ScanCat> = (self.core.dialogs.scan.rows(&self.scan_filter()).into_iter())
            .map(|r| ScanCat {
                idx: r.idx as i32,
                label: r.label.into(),
                count: r.count.try_into().unwrap_or(i32::MAX),
                checked: r.checked,
            })
            .collect();
        let api = w.global::<ScanApi>();
        api.set_summary(self.core.dialogs.scan.summary().into());
        api.set_rows(ModelRc::new(VecModel::from(rows)));
    }

    fn scan_preset(&mut self, preset: i32) {
        let filter = self.scan_filter();
        self.core
            .dialogs
            .scan
            .preset(Preset::from_index(preset), &filter);
        self.push_scan_rows();
    }

    fn scan_toggled(&mut self, idx: i32) {
        if let Ok(i) = usize::try_from(idx) {
            self.core.dialogs.scan.toggle(i);
        }
        // Only the summary changes; re-pushing rows would reset the list scroll.
        if let Some(w) = self.win.upgrade() {
            w.global::<ScanApi>()
                .set_summary(self.core.dialogs.scan.summary().into());
        }
    }

    fn save_scan_dialog(&mut self) {
        let profile = self.profile();
        let res = self.core.dialogs.scan.save(&mut self.core.db, profile);
        self.report(res);
        self.close_dialog();
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<ScanApi>();
    api.on_filter_edited(|_| {
        with_app(|a| a.push_scan_rows());
    });
    api.on_toggled(|i| {
        with_app(|a| a.scan_toggled(i));
    });
    api.on_preset(|p| {
        with_app(|a| a.scan_preset(p));
    });
    api.on_save(|| {
        with_app(|a| a.save_scan_dialog());
    });
}

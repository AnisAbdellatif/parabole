//! Sources dialog (mirrors `ui/sources/{mod,list,account,ua_preset}.rs`).
use super::DialogApi;
use crate::slint_ui::SourceRow;
use crate::slint_ui::state::SlintApp;
use parabole_core::epg::format::now_secs;
use parabole_core::sources::dialog::{self, fields_of, preset_index};
use parabole_core::sources::form::Fields;
use parabole_core::worker::auto_refresh;
use slint::{ComponentHandle, ModelRc, VecModel};

pub(super) fn reset_form(api: &DialogApi) {
    api.set_form_open(false);
    api.set_form_editing(false);
    api.set_form_is_xtream(true);
    for set in [
        DialogApi::set_form_paste,
        DialogApi::set_form_detected,
        DialogApi::set_form_name,
        DialogApi::set_form_url,
        DialogApi::set_form_user,
        DialogApi::set_form_pass,
        DialogApi::set_form_mirrors,
        DialogApi::set_form_ua,
        DialogApi::set_test_text,
    ] {
        set(api, "".into());
    }
    api.set_ua_preset(0);
}

fn read_fields(a: &SlintApp) -> Option<Fields> {
    let w = a.win.upgrade()?;
    let api = w.global::<DialogApi>();
    Some(Fields {
        id: a.core.dialogs.editing,
        name: api.get_form_name().into(),
        url: api.get_form_url().into(),
        user: api.get_form_user().into(),
        pass: api.get_form_pass().into(),
        mirrors: api.get_form_mirrors().into(),
        ua: api.get_form_ua().into(),
    })
}

impl SlintApp {
    pub(super) fn load_sources_dialog(&mut self) {
        self.core.dialogs.editing = None;
        self.core.dialogs.confirm_source = None;
        let hours = auto_refresh::hours(&self.core.db);
        if let Some(w) = self.win.upgrade() {
            let api = w.global::<DialogApi>();
            reset_form(&api);
            api.set_auto_hours(hours.to_string().into());
        }
        self.push_sources();
    }

    pub(super) fn push_sources(&self) {
        let Some(w) = self.win.upgrade() else { return };
        let api = w.global::<DialogApi>();
        if api.get_open() != "sources" {
            return;
        }
        let rows: Vec<SourceRow> = dialog::source_rows(
            &self.core.db,
            &self.core.sources,
            &self.core.refreshing,
            &self.core.dialogs.checking,
            self.core.dialogs.confirm_source,
            now_secs(),
        )
        .into_iter()
        .map(|r| SourceRow {
            id: r.id as i32,
            name: r.name.into(),
            kind: r.kind.into(),
            refreshed: r.refreshed.into(),
            refreshing: r.refreshing,
            error: r.error.into(),
            account: r.account.into(),
            account_level: r.account_level,
            xtream: r.xtream,
            checking: r.checking,
            confirm: r.confirm,
        })
        .collect();
        api.set_sources(ModelRc::new(VecModel::from(rows)));
    }

    pub(super) fn set_test_result(&mut self, res: Result<String, String>) {
        let Some(w) = self.win.upgrade() else { return };
        let api = w.global::<DialogApi>();
        api.set_testing(false);
        api.set_test_ok(res.is_ok());
        api.set_test_text(res.unwrap_or_else(|e| e).into());
    }

    pub(super) fn load_source_into_form(&mut self, id: i64) {
        let Some(s) = self.core.sources.iter().find(|s| s.id == id) else {
            return;
        };
        let f = fields_of(s);
        let is_xtream = s.kind == parabole_core::model::SourceKind::Xtream;
        self.core.dialogs.editing = Some(id);
        let Some(w) = self.win.upgrade() else { return };
        let api = w.global::<DialogApi>();
        reset_form(&api);
        api.set_form_open(true);
        api.set_form_editing(true);
        api.set_form_is_xtream(is_xtream);
        api.set_form_name(f.name.into());
        api.set_form_url(f.url.into());
        api.set_form_user(f.user.into());
        api.set_form_pass(f.pass.into());
        api.set_form_mirrors(f.mirrors.into());
        api.set_ua_preset(preset_index(&f.ua));
        api.set_form_ua(f.ua.into());
    }

    pub(super) fn submit_source_form(&mut self) {
        let Some(fields) = read_fields(self) else {
            return;
        };
        match dialog::submit(fields, self.profile()) {
            Ok(cmds) => {
                self.core.dialogs.editing = None;
                for c in cmds {
                    self.core.worker.send(c);
                }
                if let Some(w) = self.win.upgrade() {
                    reset_form(&w.global::<DialogApi>());
                }
            }
            Err(e) => self.toast(e),
        }
    }

    pub(super) fn test_source_form(&mut self) {
        let Some(fields) = read_fields(self) else {
            return;
        };
        match dialog::test(fields) {
            Ok(cmd) => {
                if let Some(w) = self.win.upgrade() {
                    let api = w.global::<DialogApi>();
                    api.set_testing(true);
                    api.set_test_text("".into());
                }
                self.core.worker.send(cmd);
            }
            Err(e) => self.toast(e),
        }
    }
}

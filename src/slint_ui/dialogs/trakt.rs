//! Trakt row of the Services tab: sign-in by code, disconnect, "report what I watch".
use super::{AppWindow, DialogApi};
use crate::slint_ui::state::{SlintApp, with_app};
use parabole_core::trakt::dialog::{self, TraktUi};
use parabole_core::worker::{Command, TraktUpdate};
use slint::ComponentHandle;

const NOT_CONNECTED: i32 = 0;
const WAITING: i32 = 1;
const CONNECTED: i32 = 2;

pub fn connect(win: &AppWindow) {
    let api = win.global::<DialogApi>();
    api.on_trakt_connect(|| {
        with_app(|a| {
            let p = a.profile();
            a.core.worker.send(Command::TraktConnect(p));
        });
    });
    api.on_trakt_cancel(|| {
        with_app(|a| a.core.worker.send(Command::TraktCancel));
    });
    api.on_trakt_disconnect(|| {
        with_app(|a| {
            let p = a.profile();
            a.core.worker.send(Command::TraktDisconnect(p));
        });
    });
    api.on_trakt_open(|| {
        with_app(|a| {
            if let Some(w) = a.win.upgrade() {
                dialog::open_url_safe(&w.global::<DialogApi>().get_trakt_url());
            }
        });
    });
    api.on_trakt_copy(|| {
        with_app(|a| {
            let code = a
                .win
                .upgrade()
                .map(|w| w.global::<DialogApi>().get_trakt_code());
            if let Some(code) = code {
                crate::slint_ui::browse::copy_text(a, &code, "Code copied");
            }
        });
    });
}

fn show(api: &DialogApi, ui: &TraktUi) {
    match ui {
        TraktUi::NotConnected => api.set_trakt_state(NOT_CONNECTED),
        TraktUi::Waiting { code, url } => {
            api.set_trakt_code(code.as_str().into());
            api.set_trakt_url(url.as_str().into());
            api.set_trakt_state(WAITING);
        }
        TraktUi::Connected { user } => {
            api.set_trakt_user(user.as_str().into());
            api.set_trakt_state(CONNECTED);
        }
    }
}

/// Shows the stored sign-in of the current profile; keeps a code the user is still entering.
pub fn load(a: &mut SlintApp) {
    let ui = dialog::load(&a.core.db, a.profile(), &a.core.dialogs.trakt);
    if let Some(w) = a.win.upgrade() {
        show(&w.global::<DialogApi>(), &ui);
    }
    a.core.dialogs.trakt = ui;
}

pub fn on_event(a: &mut SlintApp, update: &TraktUpdate) {
    let Some(r) = dialog::reduce(a.profile(), update) else {
        return;
    };
    if let Some(w) = a.win.upgrade() {
        let api = w.global::<DialogApi>();
        api.set_trakt_error(r.error.as_str().into());
        show(&api, &r.ui);
    }
    a.core.dialogs.trakt = r.ui;
    if let Some(t) = r.toast {
        a.toast(t);
    }
}

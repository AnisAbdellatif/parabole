//! Sources dialog callbacks.
use super::{AppWindow, DialogApi};
use crate::slint_ui::state::with_app;
use parabole_core::sources::dialog::{hours_rewrite, parse_hours, ua_for_preset};
use parabole_core::sources::form::detect_paste;
use parabole_core::worker::{Command, auto_refresh};
use slint::ComponentHandle;

use super::sources::reset_form;

pub fn connect(win: &AppWindow) {
    let api = win.global::<DialogApi>();
    api.on_sources_refresh(|id| {
        with_app(|a| a.core.worker.send(Command::Refresh(id.into())));
    });
    api.on_sources_refresh_all(|| {
        with_app(|a| a.core.worker.send(Command::RefreshAll(a.profile())));
    });
    api.on_sources_check(|id| {
        with_app(|a| {
            a.core.dialogs.checking.insert(id.into());
            a.core.worker.send(Command::CheckAccount(id.into()));
            a.push_sources();
        });
    });
    api.on_sources_edit(|id| {
        with_app(|a| a.load_source_into_form(id.into()));
    });
    api.on_sources_delete(|id| {
        with_app(|a| {
            if a.core.dialogs.confirm_source == Some(id.into()) {
                a.core.dialogs.confirm_source = None;
                a.core.worker.send(Command::DeleteSource(id.into()));
            } else {
                a.core.dialogs.confirm_source = Some(id.into());
            }
            a.push_sources();
        });
    });
    api.on_sources_cancel_delete(|| {
        with_app(|a| {
            a.core.dialogs.confirm_source = None;
            a.push_sources();
        });
    });
    api.on_form_paste_edited(|paste| {
        with_app(|a| {
            let Some(w) = a.win.upgrade() else { return };
            let api = w.global::<DialogApi>();
            let (msg, xtream, fill) = detect_paste(&paste);
            api.set_form_detected(msg.into());
            api.set_form_is_xtream(xtream);
            if let Some((url, user, pass)) = fill {
                api.set_form_url(url.into());
                api.set_form_user(user.into());
                api.set_form_pass(pass.into());
            }
        });
    });
    let weak = win.as_weak();
    api.on_form_choose_file(move || {
        let picked = rfd::FileDialog::new()
            .add_filter("Playlist", &["m3u", "m3u8"])
            .pick_file();
        if let (Some(p), Some(w)) = (picked, weak.upgrade()) {
            w.global::<DialogApi>()
                .set_form_url(p.to_string_lossy().into_owned().into());
        }
    });
    let weak = win.as_weak();
    api.on_form_ua_selected(move |i| {
        let Some(w) = weak.upgrade() else { return };
        if let Some(ua) = ua_for_preset(i) {
            w.global::<DialogApi>().set_form_ua(ua.into());
        }
    });
    api.on_form_submit(|| {
        with_app(|a| a.submit_source_form());
    });
    api.on_form_cancel(|| {
        with_app(|a| {
            a.core.dialogs.editing = None;
            if let Some(w) = a.win.upgrade() {
                reset_form(&w.global::<DialogApi>());
            }
        });
    });
    api.on_form_test(|| {
        with_app(|a| a.test_source_form());
    });
    api.on_auto_hours_commit(|text| {
        with_app(|a| {
            let hours = parse_hours(&text);
            a.write(move |db| auto_refresh::set_hours(db, hours), |_| {});
            if let Some(w) = a.win.upgrade()
                && let Some(shown) = hours_rewrite(&text, hours)
            {
                w.global::<DialogApi>().set_auto_hours(shown.into());
            }
        });
    });
}

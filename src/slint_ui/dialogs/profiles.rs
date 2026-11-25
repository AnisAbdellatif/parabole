//! Profiles dialog (mirrors `ui/profiles_view.rs`).
use super::{AppWindow, DialogApi};
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{Core, ProfileRow};
use parabole_core::profiles::dialog as profiles;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::time::Duration;

impl SlintApp {
    pub(super) fn load_profiles_dialog(&mut self) {
        self.core.dialogs.profiles.reset();
        if let Some(w) = self.win.upgrade() {
            w.global::<DialogApi>().set_profile_new_name("".into());
        }
        self.push_profile_rows();
    }

    fn push_profile_rows(&self) {
        let Some(w) = self.win.upgrade() else { return };
        let rows: Vec<ProfileRow> = self
            .core
            .dialogs
            .profiles
            .rows(&self.core.profiles, self.core.state.profile)
            .into_iter()
            .map(|r| {
                let others: Vec<SharedString> =
                    r.others.iter().map(|o| o.as_str().into()).collect();
                ProfileRow {
                    id: r.id as i32,
                    name: r.name.into(),
                    active: r.active,
                    renaming: r.renaming,
                    confirm: r.confirm,
                    can_delete: r.can_delete,
                    others: ModelRc::new(VecModel::from(others)),
                }
            })
            .collect();
        w.global::<DialogApi>()
            .set_profile_rows(ModelRc::new(VecModel::from(rows)));
    }

    /// Reloads everything after a profile change, then refreshes the dialog rows.
    fn finish_profile_op(&mut self, res: anyhow::Result<()>) {
        self.report(res);
        self.reload_all();
        self.push_profile_rows();
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<DialogApi>();
    api.on_profile_create(|| {
        with_app(|a| {
            let Some(w) = a.win.upgrade() else { return };
            let name = w.global::<DialogApi>().get_profile_new_name();
            let Some(res) = profiles::create(&a.core.db, &name) else {
                return;
            };
            w.global::<DialogApi>().set_profile_new_name("".into());
            a.finish_profile_op(res);
        });
    });
    api.on_profile_switch(|id| {
        with_app(|a| {
            let Some(i) = a.core.profiles.iter().position(|p| p.id == i64::from(id)) else {
                return;
            };
            let weak = a.win.clone();
            // Slint callbacks invoked inside `with_app` are dropped, so switch on the next tick.
            slint::Timer::single_shot(Duration::ZERO, move || {
                if let Some(w) = weak.upgrade() {
                    w.global::<Core>().invoke_profile_selected(i as i32);
                }
                with_app(|a| a.push_profile_rows());
            });
        });
    });
    api.on_profile_rename_start(|id| {
        with_app(|a| {
            let Some(name) = a
                .core
                .dialogs
                .profiles
                .start_rename(&a.core.profiles, id.into())
            else {
                return;
            };
            if let Some(w) = a.win.upgrade() {
                w.global::<DialogApi>().set_profile_rename_text(name.into());
            }
            a.push_profile_rows();
        });
    });
    api.on_profile_rename_save(|id| {
        with_app(|a| {
            let Some(w) = a.win.upgrade() else { return };
            let name = w.global::<DialogApi>().get_profile_rename_text();
            let res = a
                .core
                .dialogs
                .profiles
                .save_rename(&a.core.db, id.into(), &name);
            a.finish_profile_op(res);
        });
    });
    api.on_profile_rename_cancel(|| {
        with_app(|a| {
            a.core.dialogs.profiles.renaming = None;
            a.push_profile_rows();
        });
    });
    api.on_profile_duplicate(|id| {
        with_app(|a| {
            if let Some(res) = profiles::duplicate(&a.core.db, &a.core.profiles, id.into()) {
                a.finish_profile_op(res);
            }
        });
    });
    api.on_profile_delete(|id| {
        with_app(|a| {
            match a
                .core
                .dialogs
                .profiles
                .delete(&a.core.db, id.into(), &mut a.core.state.profile)
            {
                Some(res) => a.finish_profile_op(res),
                None => a.push_profile_rows(),
            }
        });
    });
    api.on_profile_delete_cancel(|| {
        with_app(|a| {
            a.core.dialogs.profiles.confirm = None;
            a.push_profile_rows();
        });
    });
    api.on_profile_copy_favorites(|to, idx| {
        with_app(|a| {
            let Ok(idx) = usize::try_from(idx) else {
                return;
            };
            let Some(res) = profiles::copy_favorites(&a.core.db, &a.core.profiles, to.into(), idx)
            else {
                return;
            };
            let res = res.map(|text| a.toast(text));
            a.finish_profile_op(res);
        });
    });
}

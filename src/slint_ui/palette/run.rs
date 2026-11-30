//! Runs a chosen palette entry. Slint callbacks are invoked deferred: we are inside `with_app`.
use crate::slint_ui::VERSION;
use crate::slint_ui::dialogs::appearance::commit;
use crate::slint_ui::state::SlintApp;
use crate::slint_ui::{AppWindow, Core, DialogApi, PlayerApi};
use parabole_core::app::state::Sel;
use parabole_core::model::MediaKind;
use parabole_core::palette::entries::Entry;
use parabole_core::palette::run::{Effect, cycle3, run_entry};
use parabole_core::worker::Command;
use slint::ComponentHandle;
use std::time::Duration;

fn defer(a: &SlintApp, f: impl FnOnce(&AppWindow) + 'static) {
    let weak = a.win.clone();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(w) = weak.upgrade() {
            f(&w);
        }
    });
}

impl SlintApp {
    pub(super) fn run_entry(&mut self, entry: Entry) {
        let other_view = self.sports.open || self.core.state.smart;
        for fx in run_entry(entry, self.core.state.tab, other_view) {
            self.apply_effect(fx);
        }
    }

    fn apply_effect(&mut self, fx: Effect) {
        match fx {
            Effect::OpenSeries(row) => crate::slint_ui::browse::open_series(self, &row),
            Effect::Play(id) => {
                self.core.play_req = Some(id);
                self.core.worker.send(Command::Play {
                    profile: self.profile(),
                    stream_id: id,
                    kind: None,
                });
            }
            Effect::SwitchTab(media) => {
                crate::slint_ui::sports::leave(self);
                let tab = MediaKind::ALL.iter().position(|m| *m == media).unwrap_or(0) as i32;
                self.core.state.tab = media;
                self.core.state.smart = false;
                if let Some(w) = self.win.upgrade() {
                    w.global::<Core>().set_tab(tab);
                }
                self.reload_categories();
            }
            Effect::SelectCategory(source, key) => {
                crate::slint_ui::callbacks::select(self, Sel::Category(source, key))
            }
            Effect::CheckUpdates => self.core.worker.send(Command::CheckUpdate {
                current: VERSION.into(),
                manual: true,
            }),
            Effect::InstallUpdate => match self.core.update.clone() {
                Some(offer) => {
                    self.toast(format!("Installing Parabole {}...", offer.version));
                    self.core.worker.send(Command::InstallUpdate(offer));
                }
                None => self.toast("No update found yet. Run Check for updates first."),
            },
            Effect::ToggleUpdateChannel => self.core.worker.send(Command::ToggleUpdateChannel {
                current: VERSION.into(),
            }),
            Effect::RefreshAll => self.core.worker.send(Command::RefreshAll(self.profile())),
            Effect::CycleThemeMode => commit(self, |s| s.mode = cycle3(s.mode)),
            Effect::CycleDensity => commit(self, |s| s.density = cycle3(s.density)),
            Effect::ToggleReduceMotion => commit(self, |s| s.reduce_motion = !s.reduce_motion),
            Effect::ToggleDock => defer(self, |w| w.global::<PlayerApi>().invoke_toggle_dock()),
            Effect::OpenDialog(name) => defer(self, move |w| {
                w.global::<DialogApi>().invoke_open_dialog(name.into())
            }),
            Effect::SwitchProfile(i) => defer(self, move |w| {
                w.global::<Core>().invoke_profile_selected(i as i32)
            }),
        }
    }
}

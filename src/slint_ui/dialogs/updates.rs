//! Updates tab of the Settings dialog: version, channel, check, install.
use super::{AppWindow, DialogApi};
use crate::slint_ui::VERSION;
use crate::slint_ui::state::{SlintApp, with_app};
use parabole_core::update::Channel;
use parabole_core::worker::{Command, UpdateEvent, update_channel};
use slint::ComponentHandle;

fn channel_index(c: Channel) -> i32 {
    (c == Channel::Beta) as i32
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<DialogApi>();
    api.set_update_version(VERSION.into());
    api.on_update_check(|| {
        with_app(|a| {
            if let Some(w) = a.win.upgrade() {
                w.global::<DialogApi>().set_update_checking(true);
            }
            a.core.worker.send(Command::CheckUpdate {
                current: VERSION.into(),
                manual: true,
            });
        });
    });
    api.on_update_set_channel(|i| {
        with_app(|a| {
            if channel_index(update_channel(&a.core.db, VERSION)) != i {
                a.core.worker.send(Command::ToggleUpdateChannel {
                    current: VERSION.into(),
                });
            }
        });
    });
    api.on_update_install(|| {
        with_app(|a| {
            if let Some(offer) = a.core.update.clone() {
                a.toast(format!("Installing Parabole {}...", offer.version));
                a.core.worker.send(Command::InstallUpdate(offer));
            }
        });
    });
}

/// Shows the stored channel and any offer already found.
pub fn load(a: &mut SlintApp) {
    let channel = update_channel(&a.core.db, VERSION);
    let offer = a.core.update.as_ref().map(|o| o.version.clone());
    if let Some(w) = a.win.upgrade() {
        let api = w.global::<DialogApi>();
        api.set_update_channel(channel_index(channel));
        api.set_update_offer(offer.unwrap_or_default().into());
    }
}

/// Runs before core's reducer, so it reads the event, not `core.update`.
pub fn on_event(a: &mut SlintApp, ev: &UpdateEvent) {
    let Some(w) = a.win.upgrade() else { return };
    let api = w.global::<DialogApi>();
    match ev {
        UpdateEvent::Available(offer) => {
            api.set_update_offer(offer.version.as_str().into());
            api.set_update_checking(false);
        }
        UpdateEvent::UpToDate { .. } => {
            api.set_update_offer("".into());
            api.set_update_checking(false);
        }
        UpdateEvent::Failed { .. } => api.set_update_checking(false),
        // a check follows a channel switch
        UpdateEvent::Channel(c) => {
            api.set_update_channel(channel_index(*c));
            api.set_update_offer("".into());
            api.set_update_checking(true);
        }
        UpdateEvent::Installed(_) => {}
    }
}

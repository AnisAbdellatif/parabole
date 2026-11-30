//! Update checks and installs. Both run on their own thread and report through `Event::Update`.
use super::{Event, Worker};
use crate::db::Db;
use crate::update::{self, Channel, InstallOutcome, Offer};
use std::thread;

const KEY: &str = "update_channel";

#[derive(Debug)]
pub enum UpdateEvent {
    Available(Offer),
    UpToDate { manual: bool },
    Failed { manual: bool, message: String },
    Channel(Channel),
    Installed(InstallOutcome),
}

/// Stored choice, else the channel this build came from.
pub fn channel(db: &Db, current: &str) -> Channel {
    db.get_setting(None, KEY)
        .ok()
        .flatten()
        .and_then(|v| Channel::from_id(v.trim()))
        .unwrap_or_else(|| Channel::of_version(current))
}

impl Worker {
    /// `current` is the running app's version (the app crate's, not core's).
    pub(super) fn check_update(&mut self, current: String, manual: bool) {
        let channel = channel(&self.db, &current);
        let (tx, repaint) = (self.ev_tx.clone(), self.repaint.clone());
        thread::spawn(move || {
            let ev = match update::check(update::FEED_BASE, channel, &current) {
                Ok(Some(offer)) => UpdateEvent::Available(offer),
                Ok(None) => UpdateEvent::UpToDate { manual },
                Err(e) => UpdateEvent::Failed {
                    manual,
                    message: format!("{e:#}"),
                },
            };
            let _ = tx.send(Event::Update(ev));
            repaint();
        });
    }

    pub(super) fn toggle_update_channel(&mut self, current: String) -> anyhow::Result<()> {
        let next = match channel(&self.db, &current) {
            Channel::Stable => Channel::Beta,
            Channel::Beta => Channel::Stable,
        };
        self.db.set_setting(None, KEY, next.id())?;
        self.emit(Event::Update(UpdateEvent::Channel(next)));
        self.check_update(current, true);
        Ok(())
    }

    pub(super) fn install_update(&mut self, offer: Offer) {
        let (tx, repaint) = (self.ev_tx.clone(), self.repaint.clone());
        thread::spawn(move || {
            let ev = match update::install(&offer) {
                Ok(outcome) => UpdateEvent::Installed(outcome),
                Err(e) => UpdateEvent::Failed {
                    manual: true,
                    message: format!("{e:#}"),
                },
            };
            let _ = tx.send(Event::Update(ev));
            repaint();
        });
    }
}

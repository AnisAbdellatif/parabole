//! Channel zapping for a `PlaySession`: digit entry (`ZapBuffer` owns the idle timing) and neighbour lookup
//! in the current channel list. The shell plays the returned stream with `ParaboleCore::play`.
use crate::core::lock_recover;
use crate::session::PlaySession;
use crate::types::ZapView;
use parabole_core::app::AppCore;
use parabole_core::model::StreamRow;
use parabole_core::playback::keys::{neighbor_row, row_for_number};
use std::time::Instant;

/// The list the Slint app zaps in: the current selection or search. Before anything was selected the
/// default selection (first visible category) is used.
fn current_rows(core: &mut AppCore) -> Vec<StreamRow> {
    if core.state.sel.is_none() {
        let _ = core.reload_categories();
    }
    core.reload_streams().0
}

impl PlaySession {
    fn view(&self) -> ZapView {
        ZapView::from(&lock_recover(&self.state).zap)
    }

    fn channel_by_number(&self, n: i64) -> Option<i64> {
        self.with_core(|core| {
            let rows = current_rows(core);
            row_for_number(n, rows.len(), |i| rows.get(i).cloned()).map(|(_, r)| r.id)
        })
        .flatten()
    }
}

#[uniffi::export]
impl PlaySession {
    /// Adds a typed digit (0-9; anything else is ignored) and returns what to show.
    pub fn zap_digit(&self, d: u8) -> ZapView {
        if d <= 9 {
            lock_recover(&self.state)
                .zap
                .push(char::from(b'0' + d), Instant::now());
        }
        self.view()
    }

    /// The typed digits while a number is being entered.
    pub fn zap_pending(&self) -> Option<ZapView> {
        let view = self.view();
        (!view.digits.is_empty()).then_some(view)
    }

    /// For the shell's timer: the target stream once the digits sat idle long enough (core's timeout).
    pub fn zap_poll(&self) -> Option<i64> {
        let n = lock_recover(&self.state).zap.take_if_idle(Instant::now())?;
        self.channel_by_number(n)
    }

    /// Enter: the stream of the typed channel number, if the list has one; clears the digits.
    pub fn zap_commit(&self) -> Option<i64> {
        let n = lock_recover(&self.state).zap.take()?;
        self.channel_by_number(n)
    }

    pub fn zap_cancel(&self) {
        lock_recover(&self.state).zap.cancel();
    }

    /// The channel `delta` rows away from this one (wraps, skips series rows); None when this stream is not
    /// in the current list.
    pub fn channel_step(&self, delta: i32) -> Option<i64> {
        let playing = self.meta().2?;
        self.with_core(|core| {
            let rows = current_rows(core);
            neighbor_row(playing, delta as isize, rows.len(), |i| {
                rows.get(i).cloned()
            })
            .map(|(_, r)| r.id)
        })
        .flatten()
    }
}

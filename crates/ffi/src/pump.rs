//! The pump thread: drains worker events into `CoreEvent`s and delivers them to the foreign listener.
use crate::EventListener;
use crate::core::lock_recover;
use crate::error::scrub;
use crate::events::{self, CoreEvent};
use crate::playback::PlayHub;
use parabole_core::app::AppCore;
use parabole_core::app::events::{UiEffect, reduce};
use parabole_core::playback::lifecycle::{Route, route};
use parabole_core::worker::Event;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(crate) type Shared = Arc<Mutex<Option<AppCore>>>;

pub(crate) fn spawn(
    inner: Shared,
    wake_rx: Receiver<()>,
    stop: Arc<AtomicBool>,
    listener: Arc<dyn EventListener>,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("ffi-pump".into())
        .spawn(move || run(&inner, &wake_rx, &stop, listener.as_ref()))
}

fn run(inner: &Shared, wake_rx: &Receiver<()>, stop: &AtomicBool, listener: &dyn EventListener) {
    let hub = PlayHub::new(inner);
    loop {
        let woke = wake_rx.recv_timeout(Duration::from_secs(1));
        if stop.load(Ordering::Acquire) || matches!(woke, Err(RecvTimeoutError::Disconnected)) {
            break;
        }
        // a panic anywhere in one round must not end event delivery
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let mut out = Vec::new();
            drain(inner, &hub, &mut out);
            // the `inner` lock is released here: a foreign callback must never run under it
            for ev in out {
                let _ = catch_unwind(AssertUnwindSafe(|| listener.on_event(ev)));
            }
        }));
    }
}

fn drain(inner: &Shared, hub: &PlayHub, out: &mut Vec<CoreEvent>) {
    let mut guard = lock_recover(inner);
    let Some(core) = guard.as_mut() else {
        return;
    };
    while let Ok(ev) = core.worker.rx.try_recv() {
        // caught inside the lock so one bad event neither poisons it nor drops the rest
        let _ = catch_unwind(AssertUnwindSafe(|| handle(core, hub, ev, out)));
    }
}

fn handle(core: &mut AppCore, hub: &PlayHub, ev: Event, out: &mut Vec<CoreEvent>) {
    // no embedded session lives in `AppCore`, and external players are not used on mobile
    match route(ev, false) {
        Route::Embed(play) => out.push(hub.open(*play)),
        Route::StopThenPass(ev) | Route::Pass(ev) => {
            out.extend(events::map_data_event(&ev));
            let effects = reduce(core, ev);
            if effects.iter().any(|e| matches!(e, UiEffect::ReloadSources)) {
                out.extend(
                    core.reload_sources()
                        .into_iter()
                        .map(|e| CoreEvent::Error { detail: scrub(&e) }),
                );
            }
            out.extend(events::map_effects(effects));
        }
        Route::Swallow => {}
    }
}

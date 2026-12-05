//! `ParaboleCore`: owns the `AppCore`, the pump thread and the shutdown order.
use crate::EventListener;
use crate::config::CoreConfig;
use crate::error::{CoreError, scrub};
use crate::pump::{self, Shared};
use parabole_core::app::AppCore;
use parabole_core::app::bootstrap;
use parabole_core::worker::Repaint;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// The state is plain data; after a panic the pump keeps going on whatever the lock holds.
pub(crate) fn lock_recover<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reload errors from core, as the first one.
pub(crate) fn first_err(errs: Vec<String>) -> Result<(), CoreError> {
    match errs.first() {
        Some(e) => Err(CoreError::Storage { detail: scrub(e) }),
        None => Ok(()),
    }
}

#[derive(uniffi::Object)]
pub struct ParaboleCore {
    inner: Shared,
    pump: Mutex<Option<JoinHandle<()>>>,
    stop: Arc<AtomicBool>,
    wake_tx: SyncSender<()>,
}

#[uniffi::export]
impl ParaboleCore {
    /// Opens (creating if needed) `iptv.db` under `config.data_dir` and starts the event pump.
    #[uniffi::constructor]
    pub fn open(
        config: CoreConfig,
        listener: Arc<dyn EventListener>,
    ) -> Result<Arc<Self>, CoreError> {
        let dir = PathBuf::from(&config.data_dir);
        std::fs::create_dir_all(&dir).map_err(|_| CoreError::Storage {
            detail: "cannot create data directory".into(),
        })?;
        let (wake_tx, wake_rx) = sync_channel::<()>(1);
        let wake: Repaint = {
            let tx = wake_tx.clone();
            Arc::new(move || {
                let _ = tx.try_send(());
            })
        };
        let mut core = bootstrap::init(&dir.join("iptv.db"), "state.json", wake)?;
        let loaded = [core.reload_profiles(), core.reload_sources()].concat();
        if let Err(e) = first_err(loaded) {
            core.shutdown(None);
            return Err(e);
        }
        let inner: Shared = Arc::new(Mutex::new(Some(core)));
        let stop = Arc::new(AtomicBool::new(false));
        let pump = pump::spawn(inner.clone(), wake_rx, stop.clone(), listener).map_err(|_| {
            if let Some(mut core) = lock_recover(&inner).take() {
                core.shutdown(None);
            }
            CoreError::Invalid {
                detail: "cannot start event pump".into(),
            }
        })?;
        Ok(Arc::new(Self {
            inner,
            pump: Mutex::new(Some(pump)),
            stop,
            wake_tx,
        }))
    }

    /// Stops the pump, flushes the writer and stops the worker; later calls return `Closed`. Idempotent.
    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.wake_tx.try_send(());
        let pump = lock_recover(&self.pump).take();
        // closing from inside a listener callback runs on the pump thread: it cannot join itself
        if let Some(h) = pump.filter(|h| h.thread().id() != thread::current().id()) {
            let _ = h.join();
        }
        let core = lock_recover(&self.inner).take();
        if let Some(mut core) = core {
            core.writer.flush(Duration::from_secs(1));
            core.shutdown(None);
        }
    }

    /// The app is going to the background: make sure pending writes reach the database.
    pub fn on_background(&self) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.writer.flush(Duration::from_secs(1));
            Ok(())
        })
    }

    pub fn on_foreground(&self) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.start_auto_refresh(c.profile());
            Ok(())
        })
    }
}

impl ParaboleCore {
    pub(crate) fn with_core<T>(
        &self,
        f: impl FnOnce(&mut AppCore) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let mut guard = self.inner.lock().map_err(|_| CoreError::Invalid {
            detail: "core state unavailable".into(),
        })?;
        f(guard.as_mut().ok_or(CoreError::Closed)?)
    }
}

impl Drop for ParaboleCore {
    fn drop(&mut self) {
        self.shutdown();
    }
}

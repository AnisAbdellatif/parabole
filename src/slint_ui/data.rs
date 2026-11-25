//! Toasts, DB writes and the reloads: core does the loading, this pushes the result to the widgets.
use super::ToastItem;
use super::state::{SlintApp, with_app};
use parabole_core::db::Db;
use parabole_core::model::{ProfileId, SourceId};
use slint::Model;
use std::time::{Duration, Instant};

impl SlintApp {
    pub fn toast(&mut self, text: impl Into<String>) {
        let text = text.into();
        let id = self.core.toasts.push(&text, Instant::now());
        self.toasts.push(ToastItem {
            id,
            text: text.into(),
        });
        if !self.toast_timer.running() {
            self.toast_timer.start(
                slint::TimerMode::Repeated,
                Duration::from_millis(500),
                || {
                    with_app(|a| a.expire_toasts());
                },
            );
        }
    }

    pub fn remove_toast(&mut self, id: i32) {
        self.core.toasts.remove(id);
        if let Some(i) = self.toasts.iter().position(|t| t.id == id) {
            self.toasts.remove(i);
        }
        if self.core.toasts.is_empty() {
            self.toast_timer.stop();
        }
    }

    fn expire_toasts(&mut self) {
        for id in self.core.toasts.expire(Instant::now()) {
            self.remove_toast(id);
        }
        if self.core.toasts.is_empty() {
            self.toast_timer.stop();
        }
    }

    pub fn profile(&self) -> ProfileId {
        self.core.profile()
    }

    pub fn source_name(&self, id: SourceId) -> &str {
        self.core.source_name(id)
    }

    pub fn report(&mut self, res: anyhow::Result<()>) {
        if let Some(text) = parabole_core::app::toasts::report(res) {
            self.toast(text);
        }
    }

    /// Runs `job` on the writer thread; then reports its error and runs `then` on the UI thread.
    pub fn write(
        &self,
        job: impl FnOnce(&Db) -> anyhow::Result<()> + Send + 'static,
        then: impl FnOnce(&mut SlintApp) + Send + 'static,
    ) {
        self.write_with(job, move |a, _| then(a));
    }

    /// Like `write`, but `then` also learns whether the write succeeded.
    pub fn write_with(
        &self,
        job: impl FnOnce(&Db) -> anyhow::Result<()> + Send + 'static,
        then: impl FnOnce(&mut SlintApp, bool) + Send + 'static,
    ) {
        self.core.writer.run(move |db| {
            let res = job(db);
            let _ = slint::invoke_from_event_loop(move || {
                with_app(|a| {
                    let ok = res.is_ok();
                    a.report(res);
                    then(a, ok);
                });
            });
        });
    }

    fn toast_all(&mut self, errors: Vec<String>) {
        for e in errors {
            self.toast(e);
        }
    }

    pub fn reload_all(&mut self) {
        let errors = self.core.reload_profiles();
        self.toast_all(errors);
        self.push_profiles();
        self.reload_sources();
    }

    pub fn reload_sources(&mut self) {
        let errors = self.core.reload_sources();
        self.toast_all(errors);
        self.push_source_filter();
        self.reload_categories();
    }

    pub fn reload_categories(&mut self) {
        let errors = self.core.reload_categories();
        self.toast_all(errors);
        self.push_sidebar();
        self.reload_streams();
    }

    pub fn reload_streams(&mut self) {
        let (rows, error) = self.core.reload_streams();
        if let Some(e) = error {
            self.toast(e);
        }
        self.push_streams(rows);
        self.push_status();
    }
}

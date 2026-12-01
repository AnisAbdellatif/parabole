//! Cmd/Ctrl+K command palette: search results arrive from the worker, the rest is built locally.
mod run;

use super::state::{SlintApp, with_app};
use super::{AppWindow, Core, PaletteApi, PaletteItem};
use parabole_core::model::{MediaKind, ProfileId, SourceId};
use parabole_core::palette::build::{PaletteCtx, PaletteRow};
use parabole_core::palette::entries::Entry;
use parabole_core::worker::Event;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::time::Duration;

const DEBOUNCE: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct PaletteArea {
    timer: slint::Timer,
    resume: Option<Resume>,
}

/// Search to restore after trying a stream; lives for the app session only.
struct Resume {
    profile: ProfileId,
    query: String,
    source: SourceId,
    media: MediaKind,
    key: String,
    /// Restored search sent, results not yet accepted.
    pending: bool,
}

pub fn connect(win: &AppWindow) {
    win.global::<Core>().on_open_palette(|| {
        with_app(|a| a.open_palette());
    });
    let api = win.global::<PaletteApi>();
    api.on_edited(|q| {
        with_app(|a| a.palette_edited(q.as_str()));
    });
    api.on_activate(|i| {
        with_app(|a| a.palette_activate(i));
    });
}

/// Consumes `SearchResults`; everything else goes on.
pub fn on_event(a: &mut SlintApp, ev: Event) -> Option<Event> {
    match ev {
        Event::SearchResults { seq, rows } => {
            if a.palette
                .resume
                .as_ref()
                .is_some_and(|r| r.profile != a.profile())
            {
                a.palette.resume = None;
                a.core.palette.open();
                a.palette_rebuild(0);
            } else if a.core.palette.accept(seq, rows) {
                let cursor = a.palette_resume_cursor();
                a.palette_rebuild(cursor);
            }
            None
        }
        ev => Some(ev),
    }
}

impl SlintApp {
    fn open_palette(&mut self) {
        self.palette.timer.stop();
        let profile = self.profile();
        let query = match self.palette.resume.as_mut() {
            Some(r) if r.profile == profile => {
                r.pending = true;
                r.query.clone()
            }
            _ => {
                self.palette.resume = None;
                String::new()
            }
        };
        if query.is_empty() {
            self.core.palette.open();
        } else {
            self.core.palette.on_edit(&query);
            let cmd = self.core.palette.search_cmd(profile);
            self.core.worker.send(cmd);
        }
        self.palette_rebuild(0);
        if let Some(w) = self.win.upgrade() {
            let api = w.global::<PaletteApi>();
            api.set_query(query.into());
            api.set_open(true);
        }
    }

    /// Cursor for freshly accepted results; ends a pending resume.
    fn palette_resume_cursor(&mut self) -> usize {
        let Some(r) = self.palette.resume.as_mut().filter(|r| r.pending) else {
            return 0;
        };
        r.pending = false;
        self.core
            .palette
            .cursor_for_stream(r.source, r.media, &r.key)
            .unwrap_or(0)
    }

    fn palette_edited(&mut self, q: &str) {
        self.palette.resume = None;
        let search = self.core.palette.on_edit(q);
        self.palette_rebuild(0);
        if !search {
            self.palette.timer.stop();
            return;
        }
        self.palette
            .timer
            .start(slint::TimerMode::SingleShot, DEBOUNCE, || {
                with_app(|a| {
                    let cmd = a.core.palette.search_cmd(a.profile());
                    a.core.worker.send(cmd);
                });
            });
    }

    fn palette_rebuild(&mut self, cursor: usize) {
        if self.palette.resume.as_ref().is_some_and(|r| r.pending) {
            // no rows while awaiting the restored search, so Enter cannot run a fuzzy action
            self.core.palette.entries.clear();
            if let Some(w) = self.win.upgrade() {
                let api = w.global::<PaletteApi>();
                api.set_items(ModelRc::new(VecModel::from(Vec::<PaletteItem>::new())));
                api.set_cursor(0);
            }
            return;
        }
        let ids: Vec<i64> = self.core.palette.streams.iter().map(|r| r.id).collect();
        let names = self.core.db.category_names(&ids).unwrap_or_default();
        let categories: Vec<_> = if self.core.palette.query.is_empty() {
            Vec::new()
        } else {
            MediaKind::ALL
                .into_iter()
                .map(|m| {
                    let rows = self.core.db.categories(self.profile(), None, m, false);
                    (m, rows.unwrap_or_default())
                })
                .collect()
        };
        let ctx = PaletteCtx {
            tab: self.core.state.tab,
            profiles: &self.core.profiles,
            sources: &self.core.sources,
            categories: &categories,
            names: &names,
        };
        let items: Vec<PaletteItem> = self
            .core
            .palette
            .rebuild(&ctx)
            .into_iter()
            .map(item)
            .collect();
        if let Some(w) = self.win.upgrade() {
            let api = w.global::<PaletteApi>();
            api.set_items(ModelRc::new(VecModel::from(items)));
            api.set_cursor(cursor as i32);
        }
    }

    fn palette_activate(&mut self, i: i32) {
        let Some(entry) = usize::try_from(i)
            .ok()
            .and_then(|i| self.core.palette.entries.get(i))
        else {
            return;
        };
        let entry = entry.clone();
        self.palette.resume = match &entry {
            Entry::Stream(r)
                if r.media != MediaKind::Series && !self.core.palette.query.is_empty() =>
            {
                Some(Resume {
                    profile: self.profile(),
                    query: self.core.palette.query.clone(),
                    source: r.source_id,
                    media: r.media,
                    key: r.key.clone(),
                    pending: false,
                })
            }
            _ => None,
        };
        if let Some(w) = self.win.upgrade() {
            w.global::<PaletteApi>().set_open(false);
        }
        self.run_entry(entry);
    }
}

fn item(r: PaletteRow) -> PaletteItem {
    PaletteItem {
        kind: r.kind.index(),
        title: r.title.into(),
        subtitle: r.subtitle.into(),
    }
}

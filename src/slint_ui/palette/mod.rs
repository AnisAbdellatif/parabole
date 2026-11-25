//! Cmd/Ctrl+K command palette: search results arrive from the worker, the rest is built locally.
mod run;

use super::state::{SlintApp, with_app};
use super::{AppWindow, Core, PaletteApi, PaletteItem};
use parabole_core::model::MediaKind;
use parabole_core::palette::build::{PaletteCtx, PaletteRow};
use parabole_core::worker::Event;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::time::Duration;

const DEBOUNCE: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct PaletteArea {
    timer: slint::Timer,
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
            if a.core.palette.accept(seq, rows) {
                a.palette_rebuild();
            }
            None
        }
        ev => Some(ev),
    }
}

impl SlintApp {
    fn open_palette(&mut self) {
        self.core.palette.open();
        self.palette.timer.stop();
        self.palette_rebuild();
        if let Some(w) = self.win.upgrade() {
            let api = w.global::<PaletteApi>();
            api.set_query("".into());
            api.set_open(true);
        }
    }

    fn palette_edited(&mut self, q: &str) {
        let search = self.core.palette.on_edit(q);
        self.palette_rebuild();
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

    fn palette_rebuild(&mut self) {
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
            api.set_cursor(0);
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

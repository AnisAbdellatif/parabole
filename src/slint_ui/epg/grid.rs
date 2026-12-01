//! TV guide grid over the displayed Live lineup: one 40-row page, one 3 h window.
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{GridBlock, GridRowItem, GridTick, GuideGridApi, browse};
use parabole_core::app::nav::Tab;
use parabole_core::app::state::Sel;
use parabole_core::epg::format::now_secs;
use parabole_core::epg::grid::{self, GridRow};
use parabole_core::model::{MediaKind, ProfileId, SourceId, StreamRow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

const LOAD_ERROR: &str = "Couldn't load the TV guide";
const NO_CHANNELS: &str = "No channels in this list";

#[derive(Default)]
pub struct GridState {
    open: Option<Open>,
    rows: Rc<VecModel<GridRowItem>>,
}

/// Where the grid was opened; leaving it closes the grid.
#[derive(PartialEq)]
struct Lineup {
    profile: Option<ProfileId>,
    tab: MediaKind,
    smart: bool,
    source: Option<SourceId>,
    sel: Option<Sel>,
}

struct Open {
    lineup: Lineup,
    later: bool,
    page: usize,
    /// Row within the page.
    cursor: usize,
    selected: Option<i64>,
    /// Stream ids of the rows on screen, to revalidate a click against the current model.
    shown: Vec<i64>,
}

fn lineup(a: &SlintApp) -> Lineup {
    let s = &a.core.state;
    Lineup {
        profile: s.profile,
        tab: s.tab,
        smart: s.smart,
        source: s.source,
        sel: s.sel.clone(),
    }
}

pub fn open(a: &mut SlintApp) {
    let (tab, smart) = (a.core.state.tab, a.core.state.smart);
    if a.epg.grid.open.is_some() || Tab::of(tab, smart) != Tab::Live || a.streams.len() == 0 {
        return;
    }
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let at = win.global::<crate::slint_ui::Core>().get_cursor().max(0) as usize;
    a.epg.grid.open = Some(Open {
        lineup: lineup(a),
        later: false,
        page: at / grid::PAGE,
        cursor: at % grid::PAGE,
        selected: a.streams.row(at).map(|r| r.id),
        shown: Vec::new(),
    });
    push(a);
}

/// Drops the grid state (window, page, selection) and hides it.
pub fn close(a: &mut SlintApp) {
    if a.epg.grid.open.take().is_none() {
        return;
    }
    a.epg.grid.rows.set_vec(Vec::new());
    if let Some(win) = a.win.upgrade() {
        let api = win.global::<GuideGridApi>();
        api.set_open(false);
        api.set_notice("".into());
    }
}

fn item(r: GridRow) -> GridRowItem {
    let blocks: Vec<GridBlock> = r
        .blocks
        .into_iter()
        .map(|b| GridBlock {
            x: b.start,
            w: b.width,
            title: b.title.into(),
            time: b.time.into(),
            label: b.label.into(),
            now: b.now,
        })
        .collect();
    GridRowItem {
        name: r.name.into(),
        available: r.available,
        note: r.note.into(),
        blocks: ModelRc::new(VecModel::from(blocks)),
    }
}

/// Rebuilds the open grid from the current lineup and guide data; no-op while closed.
/// Reads only the current page of rows and runs one batched query.
pub fn push(a: &mut SlintApp) {
    let Some(mut g) = a.epg.grid.open.take() else {
        return;
    };
    if g.lineup != lineup(a) {
        a.epg.grid.open = Some(g);
        return close(a);
    }
    let total = a.streams.len();
    let span = grid::page_span(total, g.page);
    let rows: Vec<StreamRow> = (span.start..span.end)
        .filter_map(|i| a.streams.row(i))
        .collect();
    let on_page = g
        .selected
        .and_then(|id| rows.iter().position(|r| r.id == id));
    let cursor = on_page
        .unwrap_or(g.cursor)
        .min(rows.len().saturating_sub(1));
    g.page = span.page;
    g.cursor = cursor;
    g.selected = rows.get(cursor).map(|r| r.id);
    g.shown = rows.iter().map(|r| r.id).collect();

    let (now, later) = (now_secs(), g.later);
    let w = grid::window(now, later);
    let (items, notice) = match grid::load_page(&a.core.db, &rows, w, now) {
        _ if rows.is_empty() => (Vec::new(), NO_CHANNELS),
        Ok(r) => (r, ""),
        Err(_) => (Vec::new(), LOAD_ERROR),
    };
    a.epg
        .grid
        .rows
        .set_vec(items.into_iter().map(item).collect::<Vec<_>>());
    if let Some(win) = a.win.upgrade() {
        let api = win.global::<GuideGridApi>();
        let ticks: Vec<GridTick> = grid::ticks(w)
            .into_iter()
            .map(|t| GridTick {
                pos: t.pos,
                label: t.label.into(),
                major: t.major,
            })
            .collect();
        api.set_ticks(ModelRc::new(VecModel::from(ticks)));
        api.set_now_pos(grid::now_marker(w, now).unwrap_or(-1.0));
        api.set_window_label(grid::window_label(w).into());
        api.set_later(later);
        api.set_range(grid::range_caption(span, total).into());
        api.set_page(span.page as i32);
        api.set_has_prev(span.page > 0);
        api.set_has_next(span.page + 1 < span.pages);
        api.set_cursor(cursor as i32);
        api.set_notice(notice.into());
        api.set_open(true);
    }
    a.epg.grid.open = Some(g);
}

fn set_later(a: &mut SlintApp, later: bool) {
    if let Some(g) = a.epg.grid.open.as_mut() {
        g.later = later;
    }
    push(a);
}

/// +-1 moves a page and lands on its first row; 0 reloads.
fn step(a: &mut SlintApp, d: i32) {
    let total = a.streams.len();
    let Some(g) = a.epg.grid.open.as_mut() else {
        return;
    };
    let pages = grid::page_span(total, 0).pages as i64;
    let next = (g.page as i64 + i64::from(d)).clamp(0, pages - 1) as usize;
    if d != 0 && next != g.page {
        (g.page, g.cursor, g.selected) = (next, 0, None);
    }
    push(a);
}

fn move_cursor(a: &mut SlintApp, i: i32) {
    let Some(g) = a.epg.grid.open.as_mut() else {
        return;
    };
    let i = usize::try_from(i).unwrap_or(0);
    if let Some(&id) = g.shown.get(i) {
        (g.cursor, g.selected) = (i, Some(id));
    }
}

/// Tunes the channel live. The row is re-read from the model first: if the lineup moved
/// under the click, the grid redraws instead.
fn activate(a: &mut SlintApp, i: i32) {
    let Some(g) = a.epg.grid.open.as_ref() else {
        return;
    };
    let i = usize::try_from(i).unwrap_or(usize::MAX);
    let idx = grid::page_span(a.streams.len(), g.page).start + i;
    let fresh = a
        .streams
        .row(idx)
        .filter(|r| g.shown.get(i) == Some(&r.id) && !r.missing && r.media == MediaKind::Live);
    if fresh.is_none() {
        return push(a);
    }
    move_cursor(a, i as i32);
    if let Some(win) = a.win.upgrade() {
        win.global::<GuideGridApi>().set_cursor(i as i32);
    }
    browse::activate(a, idx);
}

pub fn connect(a: &SlintApp) {
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let api = win.global::<GuideGridApi>();
    api.set_rows(ModelRc::from(a.epg.grid.rows.clone()));
    api.on_open_requested(|| {
        with_app(open);
    });
    api.on_close_requested(|| {
        with_app(close);
    });
    api.on_window_picked(|later| {
        with_app(|a| set_later(a, later));
    });
    api.on_page_step(|d| {
        with_app(|a| step(a, d));
    });
    api.on_cursor_changed(|i| {
        with_app(|a| move_cursor(a, i));
    });
    api.on_row_activated(|i| {
        with_app(|a| activate(a, i));
    });
}

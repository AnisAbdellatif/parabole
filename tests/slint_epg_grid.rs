#![cfg(feature = "slint-ui")]
//! Headless TV guide grid test: the real window on the testing backend, no pixels, no OS input.
#[path = "common/slint_seed.rs"]
mod slint_seed;

use i_slint_backend_testing::ElementHandle;
use parabole::slint_ui::{AppWindow, Core, GuideGridApi, build, fonts};
use parabole_core::db::Db;
use parabole_core::epg::{format::now_secs, grid};
use parabole_core::model::{EpgLink, GuideChannel, MediaKind, Programme};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};
use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};
use std::time::{Duration, Instant};

async fn settle(ms: u64) {
    let done = Rc::new(Cell::new(false));
    let waker: Rc<RefCell<Option<Waker>>> = Rc::default();
    let (d, w) = (done.clone(), waker.clone());
    slint::Timer::single_shot(Duration::from_millis(ms), move || {
        d.set(true);
        if let Some(w) = w.borrow_mut().take() {
            w.wake();
        }
    });
    poll_fn(|cx| {
        if done.get() {
            return Poll::Ready(());
        }
        *waker.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
    })
    .await
}

async fn wait_until(what: &str, cond: impl Fn() -> bool) {
    let start = Instant::now();
    while !cond() {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "timed out: {what}"
        );
        settle(10).await;
    }
}

fn press(win: &AppWindow, text: impl Into<SharedString> + Clone) {
    win.window().dispatch_event(WindowEvent::KeyPressed {
        text: text.clone().into(),
    });
    win.window()
        .dispatch_event(WindowEvent::KeyReleased { text: text.into() });
}

fn chord(win: &AppWindow, modifier: Key, text: &str) {
    win.window().dispatch_event(WindowEvent::KeyPressed {
        text: modifier.into(),
    });
    press(win, text);
    win.window().dispatch_event(WindowEvent::KeyReleased {
        text: modifier.into(),
    });
}

/// Links every second stream of every Live category to one guide channel with programmes in both windows.
fn seed_guide(db_path: &std::path::Path) {
    let mut db = Db::open(db_path).expect("open db");
    let profile = db.ensure_default_profile().expect("profile");
    let source = db.profile_sources(profile).expect("sources")[0].id;
    let guide = db
        .provider_guide(source)
        .expect("guide")
        .expect("provider guide");
    let (now, w) = (now_secs(), grid::window(now_secs(), false));
    let p = |start, stop, title: &str| Programme {
        channel: "a".into(),
        start,
        stop,
        title: title.into(),
        descr: None,
    };
    let programmes = [
        p(w.from - 3600, w.from + 3600, "Alpha"),
        p(w.from + 3600, w.from + 7200, "Beta"),
        p(w.to + 600, w.to + 4200, "Delta"),
    ];
    let channels = [GuideChannel {
        id: "a".into(),
        names: vec!["A".into()],
    }];
    db.replace_guide(guide, &channels, &programmes, now)
        .expect("guide data");
    let mut links = Vec::new();
    for cat in db
        .categories(profile, None, MediaKind::Live, true)
        .expect("cats")
    {
        let rows = db
            .streams_in_category(profile, source, MediaKind::Live, &cat.key, true)
            .expect("rows");
        for r in rows.iter().step_by(2) {
            links.push(EpgLink {
                source_id: source,
                stream_key: r.key.clone(),
                guide_id: guide,
                channel: "a".into(),
            });
        }
    }
    db.replace_auto_links(&links).expect("links");
}

fn titles(api: &GuideGridApi<'_>, row: usize) -> Vec<String> {
    let r = api.get_rows().row_data(row).expect("row");
    r.blocks.iter().map(|b| b.title.to_string()).collect()
}

fn linked_row(api: &GuideGridApi<'_>) -> usize {
    api.get_rows()
        .iter()
        .position(|r| r.blocks.row_count() > 0)
        .expect("a row with programmes")
}

async fn grid(win: &AppWindow) {
    let (api, core) = (win.global::<GuideGridApi>(), win.global::<Core>());
    wait_until("startup: streams loaded", || {
        core.get_streams().row_count() > 0
    })
    .await;
    let n = core.get_streams().row_count();
    assert!(
        api.get_can_open() && !api.get_open(),
        "entry point offered on Live"
    );

    // the hidden list must not see activation or favorite keys while the grid is open
    let tuned = Rc::new(RefCell::new(Vec::new()));
    let leaked = Rc::new(Cell::new(0));
    let t = tuned.clone();
    api.on_row_activated(move |i| t.borrow_mut().push(i));
    let l = leaked.clone();
    core.on_stream_activated({
        let l = l.clone();
        move |_| l.set(l.get() + 1)
    });
    core.on_favorite_toggled(move |_| l.set(l.get() + 1));

    core.set_cursor(2);
    chord(win, Key::Control, "g");
    wait_until("grid opens on Ctrl+G", || api.get_open()).await;
    assert_eq!(api.get_rows().row_count(), n.min(grid::PAGE));
    assert_eq!(api.get_cursor(), 2, "opens on the list's cursor row");
    assert_eq!(api.get_notice(), "");
    assert_eq!(api.get_ticks().row_count(), 6);
    assert!(api.get_now_pos() >= 0.0 && !api.get_later());
    assert_eq!(
        api.get_range().to_string(),
        format!("1–{} of {n}", n.min(grid::PAGE))
    );
    assert!(!api.get_has_prev() && !api.get_has_next());
    let linked = linked_row(&api);
    assert_eq!(titles(&api, linked), ["Alpha", "Beta"]);
    let alpha = api
        .get_rows()
        .row_data(linked)
        .unwrap()
        .blocks
        .row_data(0)
        .unwrap();
    assert!(
        alpha.now && alpha.x == 0.0,
        "airing programme is clipped to the window start"
    );
    let bare = api
        .get_rows()
        .iter()
        .find(|r| r.blocks.row_count() == 0)
        .expect("uncovered row");
    assert_eq!(bare.note, "No guide data for this time");

    press(win, Key::DownArrow);
    assert_eq!(api.get_cursor(), 3);
    press(win, Key::UpArrow);
    assert_eq!(api.get_cursor(), 2);
    press(win, Key::End);
    assert_eq!(api.get_cursor() as usize, api.get_rows().row_count() - 1);
    press(win, Key::Home);
    assert_eq!(api.get_cursor(), 0);
    press(win, Key::Return);
    chord(win, Key::Control, "d");
    assert_eq!(*tuned.borrow(), [0], "Enter tunes the guide row");
    assert_eq!(
        leaked.get(),
        0,
        "no activation or favorite toggle reaches the hidden list"
    );
    assert_eq!(core.get_cursor(), 2, "the list keeps its cursor");

    press(win, Key::RightArrow);
    wait_until("Later window", || api.get_later()).await;
    assert!(api.get_now_pos() < 0.0, "no now line outside the window");
    assert_eq!(titles(&api, linked), ["Delta"]);
    press(win, Key::LeftArrow);
    wait_until("Now window", || !api.get_later()).await;
    assert_eq!(titles(&api, linked), ["Alpha", "Beta"]);

    press(win, Key::Escape);
    wait_until("Escape closes", || !api.get_open()).await;
    assert_eq!(api.get_rows().row_count(), 0, "state reset on close");
    press(win, Key::DownArrow);
    assert_eq!(core.get_cursor(), 3, "focus is back on the list");

    let label = format!("TV guide, {}G", core.get_mod_label());
    let button = ElementHandle::find_by_accessible_label(win, &label)
        .next()
        .expect("TV guide entry point on the list header");
    button.single_click(PointerEventButton::Left).await;
    wait_until("button opens the grid", || api.get_open()).await;
    assert!(!api.get_later(), "window resets after a full close");
    core.invoke_tab_selected(1);
    wait_until("tab change closes the grid", || !api.get_open()).await;
    core.invoke_tab_selected(0);
    wait_until("live tab", || api.get_can_open()).await;
}

#[test]
fn epg_grid() {
    let dir = slint_seed::scratch_dir("epg-grid");
    slint_seed::isolate_home(&dir);
    let db = slint_seed::seed(&dir);
    seed_guide(&db);
    i_slint_backend_testing::init_integration_test_with_system_time();
    fonts::install_fallback();
    let win = build(&db).expect("build window");
    win.show().expect("show window");
    win.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    let task = {
        let win = win.clone_strong();
        async move {
            grid(&win).await;
            slint::quit_event_loop().ok();
        }
    };
    slint::spawn_local(task).expect("spawn test task");
    slint::run_event_loop().expect("event loop");
    slint_seed::cleanup(&dir);
}

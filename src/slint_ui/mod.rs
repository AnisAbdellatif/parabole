//! Slint front end. The default binary: `cargo run`.
mod appearance;
mod browse;
mod callbacks;
mod data;
mod dialogs;
mod dock_icon;
mod epg;
mod events;
pub mod fonts;
mod images;
mod palette;
mod player;
mod push;
mod sports;
mod state;
mod stream_model;
mod wiring;

use anyhow::{Context, Result};
use images::Images;
use parabole_core::app::bootstrap::{WindowPrefs, init};
use parabole_core::app::nav::Tab;
use parabole_core::paths::db_path;
use parabole_core::text::MOD_LABEL;
use slint::{ComponentHandle, ModelRc};
use state::{APP, SlintApp, with_app};
use std::rc::Rc;
use std::sync::Arc;
use stream_model::StreamModel;

slint::include_modules!();

/// The saved UI state file, next to the database.
const STATE_FILE: &str = "slint-ui.json";

/// The app's own version (core has its own); the update check compares against it.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn run() -> Result<()> {
    parabole_core::update::cleanup();
    fonts::install_fallback();
    // winit finishes launching the app after this; set the icon once the loop runs so it sticks.
    slint::Timer::single_shot(std::time::Duration::ZERO, dock_icon::set);
    let win = build(&db_path()?)?;
    win.run().context("run event loop")?;
    with_app(|a| a.core.writer.flush(std::time::Duration::from_secs(5)));
    Ok(())
}

/// Builds the fully wired window on the current thread without showing it or starting the event loop.
pub fn build(path: &std::path::Path) -> Result<AppWindow> {
    let core = init(
        path,
        STATE_FILE,
        Arc::new(|| {
            let _ = slint::invoke_from_event_loop(events::drain);
        }),
    )?;
    let win = AppWindow::new().context("create window")?;
    if VERSION.contains('-') {
        win.set_window_title("Parabole (Beta)".into());
    }
    let images = Images::new(|url, size, dec| {
        let _ = slint::invoke_from_event_loop(move || {
            with_app(|a| {
                match dec {
                    Some(d) => a.images.insert(url.clone(), size, d),
                    None => a.images.fail(url.clone(), size),
                }
                a.streams.image_ready(&url);
                sports::logos_ready(a);
            });
        });
    });
    let state = &core.state;
    let streams = Rc::new(StreamModel::new(images.clone()));
    let toasts = Rc::new(slint::VecModel::default());
    let global = win.global::<Core>();
    global.set_streams(ModelRc::from(streams.clone()));
    global.set_toasts(ModelRc::from(toasts.clone()));
    global.set_tab(Tab::of(state.tab, state.smart).index());
    global.set_sports_enabled(core.sports.settings.enabled);
    global.set_mod_label(MOD_LABEL.into());
    appearance::apply(&state.appearance, &win);
    win.global::<BrowseApi>()
        .set_sidebar_w(state.sidebar_width.clamp(200.0, 460.0));
    let api = win.global::<PlayerApi>();
    api.set_dock_bottom(state.player_dock_bottom);
    api.set_pane_w(state.player_pane_w);
    api.set_pane_h(state.player_pane_h);
    let profile = state.profile.unwrap_or_default();
    APP.with(|a| {
        *a.borrow_mut() = Some(SlintApp {
            core,
            win: win.as_weak(),
            streams,
            search_timer: Default::default(),
            toasts,
            toast_timer: Default::default(),
            images,
            player: Default::default(),
            browse: Default::default(),
            palette: Default::default(),
            sports: Default::default(),
            epg: Default::default(),
        });
    });
    callbacks::connect(&win);
    dialogs::connect(&win);
    palette::connect(&win);
    player::connect(&win);
    browse::connect(&win);
    sports::connect(&win);
    epg::guide::connect(&win);
    wiring::connect(&win);
    with_app(|a| {
        a.reload_all();
        epg::install(a);
        a.core.start_auto_refresh(profile);
        a.core
            .worker
            .send(parabole_core::worker::Command::CheckUpdate {
                current: VERSION.into(),
                manual: false,
            });
    });
    win.window().on_close_requested(|| {
        with_app(|a| {
            let prefs = a.win.upgrade().map(|w| {
                let api = w.global::<PlayerApi>();
                WindowPrefs {
                    sidebar_width: w.global::<BrowseApi>().get_sidebar_w(),
                    player_dock_bottom: api.get_dock_bottom(),
                    player_pane_w: api.get_pane_w(),
                    player_pane_h: api.get_pane_h(),
                }
            });
            a.core.shutdown(prefs);
        });
        slint::CloseRequestResponse::HideWindow
    });
    Ok(win)
}

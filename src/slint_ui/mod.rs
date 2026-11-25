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
use parabole_core::db::Db;
use parabole_core::paths::{db_path, install_mpv_script};
use parabole_core::worker::{self, Command};
use slint::{ComponentHandle, ModelRc};
use state::{APP, Persisted, SlintApp, with_app};
use std::rc::Rc;
use std::sync::Arc;
use stream_model::StreamModel;

slint::include_modules!();

pub fn run() -> Result<()> {
    fonts::install_fallback();
    // winit finishes launching the app after this; set the icon once the loop runs so it sticks.
    slint::Timer::single_shot(std::time::Duration::ZERO, dock_icon::set);
    let win = build(&db_path()?)?;
    win.run().context("run event loop")?;
    with_app(|a| a.writer.flush(std::time::Duration::from_secs(5)));
    Ok(())
}

/// Builds the fully wired window on the current thread without showing it or starting the event loop.
pub fn build(path: &std::path::Path) -> Result<AppWindow> {
    let path = path.to_path_buf();
    install_mpv_script(&path);
    let db = Db::open(&path).context("open database")?;
    let writer = parabole_core::db::writer::Writer::spawn(&path)?;
    let default_profile = db.ensure_default_profile()?;
    let win = AppWindow::new().context("create window")?;
    let worker = worker::spawn(
        path.clone(),
        Arc::new(|| {
            let _ = slint::invoke_from_event_loop(events::drain);
        }),
    )?;
    let images = Images::new(|url, size, dec| {
        let _ = slint::invoke_from_event_loop(move || {
            with_app(|a| {
                match dec {
                    Some(d) => a.images.insert(url.clone(), size, d),
                    None => a.images.fail(url.clone(), size),
                }
                a.streams.image_ready(&url);
            });
        });
    });
    let state_path = path.with_file_name("slint-ui.json");
    let mut state = Persisted::load(&state_path);
    state.profile.get_or_insert(default_profile);
    let sports_settings_loaded = parabole_core::worker::sports_settings::load(&db);
    let streams = Rc::new(StreamModel::new(images.clone()));
    let toasts = Rc::new(slint::VecModel::default());
    let core = win.global::<Core>();
    core.set_streams(ModelRc::from(streams.clone()));
    core.set_toasts(ModelRc::from(toasts.clone()));
    core.set_tab(if state.smart { 4 } else { state.tab as i32 });
    core.set_sports_enabled(sports_settings_loaded.enabled);
    core.set_mod_label(push::MOD_LABEL.into());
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
            db,
            writer,
            worker,
            win: win.as_weak(),
            state,
            state_path,
            profiles: Vec::new(),
            sources: Vec::new(),
            categories: Vec::new(),
            groups: Vec::new(),
            smart: Vec::new(),
            scan_status: None,
            streams,
            play_req: None,
            playing_id: None,
            search_text: String::new(),
            search_applied: String::new(),
            search_timer: Default::default(),
            refreshing: Default::default(),
            toasts,
            toast_born: Vec::new(),
            toast_timer: Default::default(),
            next_toast: 0,
            images,
            player: Default::default(),
            browse: Default::default(),
            dialogs: Default::default(),
            palette: Default::default(),
            sports: sports::SportsArea::new(sports_settings_loaded),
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
        a.worker.send(Command::AutoRefresh(profile));
    });
    win.window().on_close_requested(|| {
        with_app(|a| {
            if let Some(w) = a.win.upgrade() {
                a.state.sidebar_width = w.global::<BrowseApi>().get_sidebar_w();
                let api = w.global::<PlayerApi>();
                a.state.player_dock_bottom = api.get_dock_bottom();
                a.state.player_pane_w = api.get_pane_w();
                a.state.player_pane_h = api.get_pane_h();
            }
            let _ = a.state.save(&a.state_path);
            a.worker.send(Command::Quit);
        });
        slint::CloseRequestResponse::HideWindow
    });
    Ok(win)
}

//! Series page wiring: timer, cursor, widgets (the state and rules are core's: `browse::series`).
use super::effects::write;
use super::{details, menu_model};
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi, EpisodeItem};
use parabole_core::browse::series::{Loaded, SeriesState};
use parabole_core::model::{Season, SourceId, StreamRow};
use slint::ComponentHandle;
use std::time::Duration;

const PROGRESS_EVERY: Duration = Duration::from_secs(3);

pub fn open(a: &mut SlintApp, row: &StreamRow) {
    match SeriesState::open(&a.core.sources, row) {
        Ok(s) => a.core.browse.series = Some(s),
        Err(msg) => {
            a.toast(msg);
            return;
        }
    }
    reset_cursor(a);
    if let Some(s) = &a.core.browse.series {
        let (cmd, key) = (s.load_command(), s.info_key());
        a.core.worker.send(cmd);
        details::request(a, &key);
        details::request_meta(a, &key);
    }
    a.browse
        .series_timer
        .start(slint::TimerMode::Repeated, PROGRESS_EVERY, || {
            with_app(refresh_progress);
        });
    refresh_progress(a);
}

fn reset_cursor(a: &SlintApp) {
    if let Some(win) = a.win.upgrade() {
        win.global::<BrowseApi>().set_episode_cursor(0);
    }
}

pub fn close(a: &mut SlintApp) {
    if a.core.browse.series.take().is_some() {
        a.browse.series_timer.stop();
        push(a);
    }
}

pub fn loaded(a: &mut SlintApp, source: SourceId, key: &str, result: Result<Vec<Season>, String>) {
    let Some(s) = a.core.browse.series.as_mut() else {
        return;
    };
    match s.loaded(source, key, result) {
        Loaded::Stale => {}
        Loaded::Ready { autoplay } => {
            if let Some(id) = autoplay {
                play_episode(a, &id);
            }
            push(a);
        }
        Loaded::Failed(msg) => {
            close(a);
            a.toast(msg);
        }
    }
}

fn play_episode(a: &mut SlintApp, episode_id: &str) {
    let cmd = a
        .core
        .browse
        .series
        .as_ref()
        .and_then(|s| s.play_command(a.core.profile(), episode_id));
    if let Some(cmd) = cmd {
        a.core.worker.send(cmd);
    }
}

fn toggle_watched(a: &mut SlintApp, episode_id: &str, watched: bool) {
    let Some(s) = a.core.browse.series.as_ref() else {
        return;
    };
    let job = s.watched_job(a.profile(), episode_id, watched);
    write(a, job);
}

pub fn refresh_progress(a: &mut SlintApp) {
    let profile = a.profile();
    let core = &mut a.core;
    let changed = core
        .browse
        .series
        .as_mut()
        .is_some_and(|s| s.refresh_progress(&core.db, profile));
    if changed {
        push(a);
    }
}

pub fn push(a: &SlintApp) {
    let Some(win) = a.win.upgrade() else {
        return;
    };
    let api = win.global::<BrowseApi>();
    let Some(s) = &a.core.browse.series else {
        api.set_series_open(false);
        a.browse.episodes.set_vec(Vec::new());
        return;
    };
    let v = s.view();
    api.set_series_open(true);
    api.set_series_title(v.title.as_str().into());
    api.set_series_loading(v.loading);
    api.set_series_empty(v.empty);
    let info = a.core.browse.info.view(&v.info_key, None);
    let state = info.state.ready_only();
    api.set_series_info(details::to_view(a, info, state));
    let Some(season) = v.season else {
        a.browse.episodes.set_vec(Vec::new());
        return;
    };
    api.set_season_label(season.label.into());
    api.set_season_items(menu_model(season.menu));
    let eps: Vec<EpisodeItem> = season
        .episodes
        .into_iter()
        .map(|ep| EpisodeItem {
            id: ep.id.into(),
            num: ep.num.into(),
            title: ep.title.into(),
            progress: ep.progress,
            watched: ep.watched,
        })
        .collect();
    let last = i32::try_from(eps.len())
        .unwrap_or(i32::MAX)
        .saturating_sub(1);
    if api.get_episode_cursor() > last {
        api.set_episode_cursor(last.max(0));
    }
    a.browse.episodes.set_vec(eps);
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_series_back(|| {
        with_app(close);
    });
    api.on_season_picked(|id| {
        with_app(|a| {
            if a.core
                .browse
                .series
                .as_mut()
                .is_some_and(|s| s.pick_season(&id))
            {
                reset_cursor(a);
                push(a);
            }
        });
    });
    api.on_episode_activated(|i| {
        with_app(|a| {
            let ep = a.core.browse.series.as_ref().and_then(|s| s.episode_at(i));
            if let Some((id, _)) = ep {
                play_episode(a, &id);
            }
        });
    });
    api.on_episode_watched_toggled(|i| {
        with_app(|a| {
            let ep = a.core.browse.series.as_ref().and_then(|s| s.episode_at(i));
            if let Some((id, watched)) = ep {
                toggle_watched(a, &id, !watched);
            }
        });
    });
}

//! Mirrors the session and mpv state into `PlayerApi` properties.
use super::super::state::SlintApp;
use super::super::{AppWindow, PlayerApi, TrackItem};
use parabole_core::playback::chrome;
use parabole_core::playback::probe::PlayerProbe;
use parabole_core::playback::recovery::external_label;
use parabole_core::playback::view::{track_rows, view};
use parabole_core::player::embed;
use parabole_core::player::{TrackInfo, TrackKind};
use slint::{ComponentHandle, ModelRc, SharedString};
use std::time::Instant;

pub fn init_models(a: &SlintApp, win: &AppWindow) {
    let api = win.global::<PlayerApi>();
    api.set_audio_tracks(ModelRc::from(a.player.audio.clone()));
    api.set_sub_tracks(ModelRc::from(a.player.subs.clone()));
    api.set_zap_items(ModelRc::from(a.player.zap_items.clone()));
}

fn items(tracks: &[TrackInfo], kind: TrackKind, off: bool) -> Vec<TrackItem> {
    track_rows(tracks, kind, off)
        .into_iter()
        .map(|t| TrackItem {
            id: t.id,
            label: t.label.into(),
            selected: t.selected,
        })
        .collect()
}

/// Pushes everything the pane shows; cheap enough to run on timer ticks and state transitions.
pub fn push(a: &mut SlintApp) {
    push_with_probe(a, None);
}

/// Same as `push`, reusing an already-fetched `PlayerProbe` to avoid redundant libmpv property locks.
pub fn push_with_probe(a: &mut SlintApp, cached_probe: Option<&PlayerProbe>) {
    let Some(w) = a.win.upgrade() else {
        return;
    };
    let api = w.global::<PlayerApi>();
    let ar = &mut a.player;
    let (Some(core), Some(s)) = (ar.core.as_ref(), ar.session.as_ref()) else {
        api.set_active(false);
        api.set_fullscreen(false);
        api.set_mini(false);
        api.set_pip(false);
        api.set_next_label(SharedString::new());
        api.set_zap_text(SharedString::new());
        api.set_retry_hint(SharedString::new());
        api.set_recovery(false);
        return;
    };
    let st = core.state();
    let v = view(s, st, ar.zap.text(), Instant::now());
    api.set_active(true);
    api.set_fullscreen(ar.fullscreen);
    api.set_mini(ar.mini);
    api.set_pip(ar.mini);
    api.set_paused(v.paused);
    api.set_buffering(v.buffering);
    api.set_is_live(v.is_live);
    api.set_muted(v.muted);
    api.set_volume(v.volume);
    api.set_position(v.position);
    api.set_duration(v.duration);
    api.set_pos_text(v.pos_text.into());
    api.set_dur_text(v.dur_text.into());
    let owned_probe;
    let probe = match cached_probe {
        Some(p) => p,
        None => {
            owned_probe = embed::probe_with_metrics(core, false);
            &owned_probe
        }
    };
    api.set_tech(chrome::tech_line(probe).into());
    api.set_behind(chrome::behind_s(probe));
    api.set_live_ok_s(ar.settings.live_ok() as f32);
    api.set_tag(v.tag.into());
    api.set_title(v.title.into());
    api.set_meta(v.meta.into());
    api.set_error(v.error.into());
    api.set_retry_hint(v.retry_hint.into());
    if v.recovery && !ar.recovery_probed {
        ar.recovery_ext = super::recovery::probe(&ar.settings);
        ar.recovery_probed = true;
    } else if !v.recovery {
        ar.recovery_probed = false;
    }
    api.set_recovery(v.recovery);
    let ext = ar.recovery_ext.clone().filter(|_| v.recovery);
    api.set_recovery_external(ext.map(external_label).unwrap_or_default().into());
    api.set_zap_text(v.zap_text.into());
    api.set_next_label(v.next_label.into());
    api.set_next_secs(v.next_secs);
    if st.tracks != ar.shown_tracks {
        ar.audio.set_vec(items(&st.tracks, TrackKind::Audio, false));
        ar.subs.set_vec(items(&st.tracks, TrackKind::Sub, true));
        ar.shown_tracks = st.tracks.clone();
    }
    if api.get_show_stats() {
        let lines = core.stats().lines();
        let join = |f: fn(&(&'static str, String)) -> String| {
            lines.iter().map(f).collect::<Vec<_>>().join("\n")
        };
        api.set_stats_labels(join(|l| l.0.to_string()).into());
        api.set_stats_values(join(|l| l.1.clone()).into());
    }
}

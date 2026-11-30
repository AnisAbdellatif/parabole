//! Worker events that change app state, reduced to what the UI must then do.
use super::AppCore;
use crate::player::PlayerKind;
use crate::worker::{Event, ScanStatus};

/// A step the UI runs after `reduce`, in order.
#[derive(Debug)]
pub enum UiEffect {
    ReloadSources,
    PushStatus,
    Toast(String),
    /// The guide data changed: refresh now/next lines and the guide panel.
    RefreshEpg,
    /// What is playing now (`AppCore::playing_id` is already set); empty strings when stopped.
    NowPlaying {
        title: String,
        kind: &'static str,
    },
    ScanStatus(ScanStatus),
    /// The app was replaced by a newer copy that is starting: close this one.
    Quit,
}

/// "the built-in player", "mpv", ...
pub fn kind_name(kind: PlayerKind) -> &'static str {
    match kind {
        PlayerKind::Embedded => "the built-in player",
        PlayerKind::Mpv => "mpv",
        PlayerKind::Vlc => "VLC",
        PlayerKind::Custom => "custom player",
    }
}

/// Updates the core state for `ev`. Events other areas own (and nothing else) give no effects.
pub fn reduce(core: &mut AppCore, ev: Event) -> Vec<UiEffect> {
    match ev {
        Event::SourceChanged => vec![UiEffect::ReloadSources],
        Event::RefreshStarted(id) => {
            core.refreshing.insert(id);
            vec![UiEffect::PushStatus]
        }
        Event::RefreshDone(id, res) => {
            core.refreshing.remove(&id);
            let mut out = Vec::new();
            if let Err(e) = res {
                out.push(UiEffect::Toast(format!("Refresh failed: {e}")));
            }
            out.push(UiEffect::ReloadSources);
            out
        }
        Event::EpgUpdated(_, Err(e)) => vec![UiEffect::Toast(format!("Guide update failed: {e}"))],
        Event::EpgUpdated(_, Ok(())) | Event::EpgRelinked => vec![UiEffect::RefreshEpg],
        Event::Playing { title, kind, .. } => {
            core.playing_id = core.play_req;
            vec![UiEffect::NowPlaying {
                title,
                kind: kind_name(kind),
            }]
        }
        Event::PlayerStopped => {
            core.playing_id = None;
            vec![UiEffect::NowPlaying {
                title: String::new(),
                kind: "",
            }]
        }
        Event::PlayFailed(msg) | Event::Error(msg) => vec![UiEffect::Toast(msg)],
        Event::ScanStatus(s) => vec![UiEffect::ScanStatus(s)],
        Event::Update(u) => crate::app::update::reduce(core, u),
        // consumed by the player, browse, dialog, palette and sports areas before they get here
        Event::PlayEmbedded(_)
        | Event::UrlReady(_)
        | Event::InfoLoaded { .. }
        | Event::SeriesLoaded { .. }
        | Event::MetaLoaded { .. }
        | Event::SearchResults { .. }
        | Event::AccountChecked(..)
        | Event::TestResult(_)
        | Event::Trakt(_)
        | Event::Sports(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::bootstrap::started;

    fn texts(effects: &[UiEffect]) -> Vec<String> {
        effects.iter().map(|e| format!("{e:?}")).collect()
    }

    #[test]
    fn refresh_events_track_the_refreshing_set() {
        let (mut core, dir) = started("events-refresh");
        let fx = reduce(&mut core, Event::RefreshStarted(4));
        assert!(core.refreshing.contains(&4));
        assert_eq!(texts(&fx), ["PushStatus"]);
        let fx = reduce(&mut core, Event::RefreshDone(4, Err("timeout".into())));
        assert!(core.refreshing.is_empty());
        assert_eq!(
            texts(&fx),
            [r#"Toast("Refresh failed: timeout")"#, "ReloadSources"]
        );
        assert_eq!(
            texts(&reduce(&mut core, Event::RefreshDone(4, Ok(())))),
            ["ReloadSources"]
        );
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn error_events_become_toasts() {
        let (mut core, dir) = started("events-errors");
        let fx = reduce(&mut core, Event::EpgUpdated(1, Err("404".into())));
        assert_eq!(texts(&fx), [r#"Toast("Guide update failed: 404")"#]);
        assert_eq!(
            texts(&reduce(&mut core, Event::EpgUpdated(1, Ok(())))),
            ["RefreshEpg"]
        );
        assert_eq!(
            texts(&reduce(&mut core, Event::PlayFailed("no".into()))),
            [r#"Toast("no")"#]
        );
        assert_eq!(
            texts(&reduce(&mut core, Event::Error("bad".into()))),
            [r#"Toast("bad")"#]
        );
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn playing_and_stopped_update_the_playing_id() {
        let (mut core, dir) = started("events-playing");
        core.play_req = Some(9);
        let ev = Event::Playing {
            title: "News".into(),
            kind: PlayerKind::Vlc,
            media: crate::model::MediaKind::Live,
        };
        let fx = reduce(&mut core, ev);
        assert_eq!(core.playing_id, Some(9));
        assert_eq!(texts(&fx), [r#"NowPlaying { title: "News", kind: "VLC" }"#]);
        let fx = reduce(&mut core, Event::PlayerStopped);
        assert_eq!(core.playing_id, None);
        assert_eq!(texts(&fx), [r#"NowPlaying { title: "", kind: "" }"#]);
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }
}

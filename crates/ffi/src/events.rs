//! Events the shells receive, mapped from worker events and the UI effects `reduce` returns.
use crate::error::scrub;
use crate::session::PlaySession;
use parabole_core::app::events::UiEffect;
use parabole_core::worker::Event;
use std::sync::Arc;

/// A `None` error means success.
#[derive(uniffi::Enum, Debug, Clone, PartialEq, Eq)]
pub enum CoreEvent {
    SourcesChanged,
    RefreshStarted {
        source: i64,
    },
    RefreshDone {
        source: i64,
        error: Option<String>,
    },
    EpgChanged,
    EpgUpdated {
        guide: i64,
        error: Option<String>,
    },
    Toast {
        text: String,
    },
    Error {
        detail: String,
    },
    /// A stream resolved and is ready: the shell opens `session.request()` in its player and drives it with `tick`.
    PlayReady {
        session: Arc<PlaySession>,
    },
    /// The worker could not start playback (an external player failed to launch).
    PlayFailed {
        detail: String,
    },
}

// Worker events deliberately not mapped yet (later tasks add them): InfoLoaded, SeriesLoaded, MetaLoaded,
// SearchResults, AccountChecked, TestResult, Playing, PlayerStopped, UrlReady, Trakt, Sports, EpgRelinked.

fn outcome(r: &Result<(), String>) -> Option<String> {
    r.as_ref().err().map(|e| scrub(e))
}

/// Events that carry data the shells need and that `reduce` consumes.
pub fn map_data_event(ev: &Event) -> Option<CoreEvent> {
    match ev {
        Event::RefreshStarted(id) => Some(CoreEvent::RefreshStarted { source: *id }),
        Event::RefreshDone(id, r) => Some(CoreEvent::RefreshDone {
            source: *id,
            error: outcome(r),
        }),
        Event::EpgUpdated(id, r) => Some(CoreEvent::EpgUpdated {
            guide: *id,
            error: outcome(r),
        }),
        Event::Error(e) => Some(CoreEvent::Error { detail: scrub(e) }),
        Event::PlayFailed(e) => Some(CoreEvent::PlayFailed { detail: scrub(e) }),
        _ => None,
    }
}

/// `PushStatus`, `NowPlaying`, `ScanStatus` and `Quit` have no shell counterpart yet.
pub fn map_effects(effects: Vec<UiEffect>) -> Vec<CoreEvent> {
    effects
        .into_iter()
        .filter_map(|e| match e {
            UiEffect::ReloadSources => Some(CoreEvent::SourcesChanged),
            UiEffect::RefreshEpg => Some(CoreEvent::EpgChanged),
            UiEffect::Toast(text) => Some(CoreEvent::Toast { text: scrub(&text) }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_errors_are_scrubbed_and_optional() {
        let ev = Event::RefreshDone(3, Err("GET http://u:p@h/x failed".into()));
        let Some(CoreEvent::RefreshDone { source, error }) = map_data_event(&ev) else {
            panic!("expected RefreshDone");
        };
        assert_eq!(source, 3);
        assert!(!error.unwrap().contains("u:p"));
        assert_eq!(
            map_data_event(&Event::RefreshDone(3, Ok(()))),
            Some(CoreEvent::RefreshDone {
                source: 3,
                error: None
            })
        );
        assert_eq!(map_data_event(&Event::SourceChanged), None);
    }

    #[test]
    fn effects_map_and_ignore_the_rest() {
        let out = map_effects(vec![
            UiEffect::PushStatus,
            UiEffect::ReloadSources,
            UiEffect::RefreshEpg,
            UiEffect::Toast("hi".into()),
            UiEffect::Quit,
        ]);
        assert_eq!(
            out,
            [
                CoreEvent::SourcesChanged,
                CoreEvent::EpgChanged,
                CoreEvent::Toast { text: "hi".into() }
            ]
        );
    }
}

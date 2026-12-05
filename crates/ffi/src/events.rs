//! Events the shells receive, mapped from worker events and the UI effects `reduce` returns.
use crate::error::scrub;
use crate::session::PlaySession;
use crate::types::{EpisodeItem, InfoItem, MediaKind, SeasonItem, StreamItem};
use parabole_core::app::events::UiEffect;
use parabole_core::worker::Event;
use std::sync::Arc;

/// A `None` error means success.
#[derive(uniffi::Enum, Debug, Clone, PartialEq)]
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
    SearchResults {
        seq: u64,
        rows: Vec<StreamItem>,
    },
    InfoLoaded {
        source: i64,
        media: MediaKind,
        key: String,
        info: Option<InfoItem>,
        error: Option<String>,
    },
    SeriesLoaded {
        source: i64,
        key: String,
        seasons: Vec<SeasonItem>,
        episodes: Vec<EpisodeItem>,
        error: Option<String>,
    },
    MetaLoaded {
        source: i64,
        media: MediaKind,
        key: String,
        info: Option<InfoItem>,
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

// Worker events deliberately not mapped yet (later tasks add them):
// AccountChecked, TestResult, Playing, PlayerStopped, UrlReady, Trakt, Sports, EpgRelinked.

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
        Event::SearchResults { seq, rows } => Some(CoreEvent::SearchResults {
            seq: *seq,
            rows: rows.iter().cloned().map(StreamItem::from).collect(),
        }),
        Event::InfoLoaded {
            source,
            media,
            key,
            result,
        } => {
            let (info, error) = match result {
                Ok(i) => (Some(InfoItem::from_provider(i)), None),
                Err(e) => (None, Some(scrub(e))),
            };
            Some(CoreEvent::InfoLoaded {
                source: *source,
                media: (*media).into(),
                key: key.clone(),
                info,
                error,
            })
        }
        Event::SeriesLoaded {
            source,
            key,
            result,
        } => {
            let (seasons, episodes, error) = match result {
                Ok(list) => {
                    let seasons = list.iter().map(SeasonItem::from).collect();
                    let episodes = list
                        .iter()
                        .flat_map(|s| {
                            s.episodes.iter().map(|ep| {
                                EpisodeItem::from_episode(ep.clone(), s.number, None, false)
                            })
                        })
                        .collect();
                    (seasons, episodes, None)
                }
                Err(e) => (Vec::new(), Vec::new(), Some(scrub(e))),
            };
            Some(CoreEvent::SeriesLoaded {
                source: *source,
                key: key.clone(),
                seasons,
                episodes,
                error,
            })
        }
        Event::MetaLoaded {
            source,
            media,
            key,
            meta,
        } => Some(CoreEvent::MetaLoaded {
            source: *source,
            media: (*media).into(),
            key: key.clone(),
            info: meta.as_ref().map(InfoItem::from_meta),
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
#[path = "events_tests.rs"]
mod tests;

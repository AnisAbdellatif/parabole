//! Playback entry points: `ParaboleCore::play*` ask the worker to resolve a stream; the answer arrives as
//! `CoreEvent::PlayReady` carrying the `PlaySession` the native player drives.
use crate::core::{ParaboleCore, lock_recover};
use crate::error::CoreError;
use crate::events::CoreEvent;
use crate::pump::Shared;
use crate::session::PlaySession;
use crate::types::{Directive, PlayRequestItem, TickReport};
use parabole_core::app::AppCore;
use parabole_core::model::MediaKind;
use parabole_core::playback::alternate::switched_text;
use parabole_core::player::PlayerKind;
use parabole_core::worker::{Command, EmbedPlay};
use std::sync::{Arc, Mutex, Weak};

/// Automatic source-switch bookkeeping that outlives a single session.
#[derive(Default)]
pub(crate) struct PlayCtx {
    /// Stream picked by the automatic source switch; it never switches again.
    pub switched_to: Option<i64>,
    /// (stream, source name) of an automatic switch waiting to be loaded.
    pub pending_switch: Option<(i64, String)>,
}

/// What the pump needs to turn a resolved `EmbedPlay` into a session.
pub(crate) struct PlayHub {
    core: Weak<Mutex<Option<AppCore>>>,
    ctx: Arc<Mutex<PlayCtx>>,
}

impl PlayHub {
    pub fn new(inner: &Shared) -> Self {
        Self {
            core: Arc::downgrade(inner),
            ctx: Arc::default(),
        }
    }

    /// `PlayReady`, or `Error` when the resolved request fails validation.
    pub fn open(&self, play: EmbedPlay) -> CoreEvent {
        if let Err(e) = PlayRequestItem::try_from(play.req.clone()) {
            return CoreEvent::Error {
                detail: e.to_string(),
            };
        }
        let announce = {
            let mut ctx = lock_recover(&self.ctx);
            let announce = match ctx.pending_switch.take() {
                Some((id, source)) if play.stream_id == Some(id) => Some(switched_text(&source)),
                _ => None,
            };
            // the guard only protects the stream the switch picked
            if ctx.switched_to != play.stream_id {
                ctx.switched_to = None;
            }
            announce
        };
        let session = PlaySession::new(play, announce, self.core.clone(), self.ctx.clone());
        CoreEvent::PlayReady {
            session: Arc::new(session),
        }
    }
}

/// Mobile players are always the in-app one.
pub(crate) fn embedded(mut cmd: Command) -> Command {
    match &mut cmd {
        Command::Play { kind, .. } | Command::PlayEpisode { kind, .. } => {
            *kind = Some(PlayerKind::Embedded);
        }
        _ => {}
    }
    cmd
}

#[uniffi::export]
impl ParaboleCore {
    /// Resolves `stream_id`; answered by `CoreEvent::PlayReady` (or `Error`/`PlayFailed`).
    pub fn play(&self, stream_id: i64) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.worker.send(embedded(Command::Play {
                profile: c.profile(),
                stream_id,
                kind: None,
            }));
            Ok(())
        })
    }

    /// Plays an episode of the open series page (`source`/`series_key` must match it, so the next episode
    /// can follow); `NotFound` when that page is not open or has no such episode.
    pub fn play_episode(
        &self,
        source: i64,
        series_key: String,
        episode_id: String,
    ) -> Result<(), CoreError> {
        self.with_core(|c| {
            let cmd = c
                .browse
                .series
                .as_ref()
                .filter(|s| s.info_key() == (source, MediaKind::Series, series_key))
                .and_then(|s| s.play_command(c.profile(), &episode_id))
                .ok_or(CoreError::NotFound)?;
            c.worker.send(embedded(cmd));
            Ok(())
        })
    }

    /// Stops any external player the worker holds; an open `PlaySession` is closed by its owner.
    pub fn stop(&self) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.worker.send(Command::StopPlayer);
            Ok(())
        })
    }
}

#[uniffi::export]
impl PlaySession {
    /// The stream to open, validated; `start_s` is the saved resume position. `url` may hold credentials.
    pub fn request(&self) -> Result<PlayRequestItem, CoreError> {
        self.request_item()
    }

    pub fn title(&self) -> String {
        self.meta().0.to_owned()
    }

    pub fn is_live(&self) -> bool {
        self.meta().1
    }

    pub fn stream_id(&self) -> Option<i64> {
        self.meta().2
    }

    /// Call about once a second and on every player state change; returns what the shell must do.
    pub fn tick(&self, report: TickReport) -> Vec<Directive> {
        self.run_tick(report)
    }

    /// Answers an `AutoNext` countdown. True: the next episode was requested and arrives as a new
    /// `PlayReady`. False: nothing follows (cancelled, or unresolvable) and the session is closed.
    pub fn autonext_confirm(&self, play_now: bool) -> bool {
        self.run_autonext(play_now)
    }

    /// Retry after `GaveUp` (live only): a fresh retry budget; the shell reopens the returned request.
    pub fn retry(&self) -> Option<PlayRequestItem> {
        self.run_retry()
    }

    /// Saves the final position and stops the scrobble; idempotent, also done on drop.
    pub fn shutdown(&self) {
        self.run_close();
    }
}

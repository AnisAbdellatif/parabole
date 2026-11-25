//! Opening and closing an embedded session, and which worker events belong to it.
use super::scrobble;
use super::session::Session;
use crate::player::PlayerKind;
use crate::worker::{Command, EmbedPlay, Event, Handle};

/// Before a session is replaced or ends: store the resume point and close the Trakt scrobble.
pub fn close_out(s: Option<&mut Session>, worker: &Handle) {
    let Some(s) = s else {
        return;
    };
    if let Some(cmd) = s.save_position() {
        worker.send(cmd);
    }
    scrobble::stop(worker, s, false);
}

/// What the UI does once the embedded player answered a play request.
pub enum Opened {
    Playing(Box<Playing>),
    /// The embedded player is unusable: toast, then hand the request to mpv.
    Fallback {
        toast: String,
        command: Box<Command>,
    },
}

pub struct Playing {
    pub session: Session,
    /// The channel to go back to; set only when the stream changed.
    pub prev_stream: Option<i64>,
    pub title: String,
    pub stream_id: Option<i64>,
}

/// `old` is the session being replaced; `result` is the embedded player's `play` outcome.
pub fn opened(old: Option<&Session>, play: EmbedPlay, result: anyhow::Result<()>) -> Opened {
    match result {
        Ok(()) => {
            let old = old.and_then(|s| s.stream_id);
            Opened::Playing(Box::new(Playing {
                prev_stream: old.filter(|_| old != play.stream_id),
                title: play.req.title.clone(),
                stream_id: play.stream_id,
                session: Session::new(play),
            }))
        }
        Err(e) => Opened::Fallback {
            toast: format!("Embedded player unavailable ({e:#}); using mpv"),
            command: Box::new(Command::LaunchRequest {
                req: play.req,
                kind: PlayerKind::Mpv,
                track: play.track,
                stream_id: play.stream_id,
            }),
        },
    }
}

/// Where a worker event goes first.
pub enum Route {
    Embed(Box<EmbedPlay>),
    /// An external player took over: stop the session, then let others see the event.
    StopThenPass(Event),
    /// Dropped: the external player stopping must not clear the embedded session's status.
    Swallow,
    Pass(Event),
}

pub fn route(ev: Event, session_active: bool) -> Route {
    match ev {
        Event::PlayEmbedded(play) => Route::Embed(play),
        Event::Playing { .. } if session_active => Route::StopThenPass(ev),
        Event::PlayerStopped if session_active => Route::Swallow,
        other => Route::Pass(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MediaKind, PlayRequest};

    fn play(stream_id: Option<i64>) -> EmbedPlay {
        EmbedPlay {
            req: PlayRequest {
                url: "http://x".into(),
                title: "News".into(),
                headers: Default::default(),
                media: MediaKind::Live,
                start_s: None,
            },
            track: None,
            stream_id,
            series: None,
        }
    }

    #[test]
    fn remembers_the_previous_channel_only_when_it_changed() {
        let old = Session::new(play(Some(1)));
        let prev = |old: Option<&Session>, id| match opened(old, play(id), Ok(())) {
            Opened::Playing(p) => p.prev_stream,
            Opened::Fallback { .. } => panic!("fallback"),
        };
        assert_eq!(prev(Some(&old), Some(2)), Some(1));
        assert_eq!(prev(Some(&old), Some(1)), None);
        assert_eq!(prev(None, Some(2)), None);
        assert_eq!(prev(Some(&Session::new(play(None))), Some(2)), None);
    }

    #[test]
    fn failure_falls_back_to_mpv() {
        let Opened::Fallback { toast, command } =
            opened(None, play(Some(3)), Err(anyhow::anyhow!("no gl")))
        else {
            panic!("playing");
        };
        assert_eq!(toast, "Embedded player unavailable (no gl); using mpv");
        assert!(matches!(
            *command,
            Command::LaunchRequest {
                kind: PlayerKind::Mpv,
                stream_id: Some(3),
                ..
            }
        ));
    }

    #[test]
    fn routes_events_by_session_state() {
        let playing = || Event::Playing {
            title: "x".into(),
            kind: PlayerKind::Mpv,
            media: MediaKind::Live,
        };
        assert!(matches!(route(playing(), true), Route::StopThenPass(_)));
        assert!(matches!(route(playing(), false), Route::Pass(_)));
        assert!(matches!(route(Event::PlayerStopped, true), Route::Swallow));
        assert!(matches!(route(Event::PlayerStopped, false), Route::Pass(_)));
        let embed = Event::PlayEmbedded(Box::new(play(None)));
        assert!(matches!(route(embed, false), Route::Embed(_)));
    }
}

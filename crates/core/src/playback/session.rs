use super::autonext::AutoNext;
use super::scrobble::Scrobble;
use super::track_memory::TrackMemory;
use crate::model::{MediaKind, PlayRequest};
use crate::player::retry;
use crate::worker::{Command, EmbedPlay, SeriesCtx, Track};
use std::time::{Duration, Instant};

pub const SAVE_EVERY: Duration = Duration::from_secs(10);
/// Playing this long resets the live retry budget.
pub const STABLE_AFTER_S: f64 = 10.0;
/// Live playback with no position progress for this long is treated as a server stall and reopened.
pub const LIVE_STALL_TIMEOUT: Duration = Duration::from_secs(6);
/// Live open/reopen with no first frame for this long is treated as a hung server connect.
pub const LIVE_OPEN_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a gave-up stream waits for its alternate source before the recovery buttons show.
pub const ALTERNATE_GRACE: Duration = Duration::from_secs(8);

/// What to do when a file ends on its own.
#[derive(Debug, PartialEq, Eq)]
pub enum EndAction {
    Retry(Duration),
    GiveUp,
    Finish,
}

/// Live streams that drop (error or end) are retried with backoff; VOD just finishes.
pub fn end_action(media: MediaKind, attempt: u32, failed: bool) -> EndAction {
    match (media, failed) {
        (MediaKind::Live, _) => retry::backoff(attempt).map_or(EndAction::GiveUp, EndAction::Retry),
        (_, true) => EndAction::GiveUp,
        (_, false) => EndAction::Finish,
    }
}

/// The stream currently loaded in the embedded player.
pub struct Session {
    pub req: PlayRequest,
    pub track: Option<Track>,
    pub stream_id: Option<i64>,
    pub attempt: u32,
    pub retry_at: Option<Instant>,
    /// A reopen was posted and mpv has not loaded the stream (or failed) yet.
    pub reopening: bool,
    /// An alternate source was requested; the terminal error stays hidden until then.
    pub alt_until: Option<Instant>,
    /// Toast text for when mpv actually loads this session (an automatic source switch).
    pub announce: Option<String>,
    pub last_save: Instant,
    pub error: Option<String>,
    /// Last seen (position, duration) in seconds; survives the properties vanishing at end of file.
    pub known: Option<(f64, f64)>,
    pub series: Option<SeriesCtx>,
    pub autonext: Option<AutoNext>,
    pub memory: TrackMemory,
    pub opened_at: Instant,
    /// Last live `time_pos` observed while playing; used to detect frozen server streams.
    pub last_pos: Option<f64>,
    /// Last instant live playback progressed (or opened/resumed); drives stall recovery.
    pub last_progress_at: Instant,
    /// Time to the first decoded position; measured once per session.
    pub startup_ms: Option<i64>,
    pub quality_saved: bool,
    pub scrobble: Scrobble,
    /// Held while playing so the display and system stay awake; dropped on pause or stop.
    #[cfg(feature = "desktop")]
    pub awake: Option<keepawake::KeepAwake>,
}

impl Session {
    pub fn new(play: EmbedPlay) -> Self {
        Self {
            req: play.req,
            track: play.track,
            stream_id: play.stream_id,
            attempt: 0,
            retry_at: None,
            reopening: false,
            alt_until: None,
            announce: None,
            last_save: Instant::now(),
            error: None,
            known: None,
            series: play.series,
            autonext: None,
            memory: TrackMemory::default(),
            opened_at: Instant::now(),
            last_pos: None,
            last_progress_at: Instant::now(),
            startup_ms: None,
            quality_saved: false,
            scrobble: Scrobble::default(),
            #[cfg(feature = "desktop")]
            awake: None,
        }
    }

    #[cfg(not(feature = "desktop"))]
    pub fn keep_awake(&mut self, _paused: bool) {}

    #[cfg(feature = "desktop")]
    pub fn keep_awake(&mut self, paused: bool) {
        if paused {
            self.awake = None;
        } else if self.awake.is_none() {
            // best effort: a failed inhibit only means the machine may sleep
            self.awake = keepawake::Builder::default()
                .display(true)
                .idle(true)
                .app_name("Parabole")
                .reason("Playing video")
                .create()
                .ok();
        }
    }

    pub fn is_live(&self) -> bool {
        self.req.media == MediaKind::Live
    }

    /// A live stream is being brought back: a retry is queued or its reopen is in flight.
    pub fn reconnecting(&self) -> bool {
        self.is_live() && self.error.is_none() && (self.retry_at.is_some() || self.reopening)
    }

    /// Recovery is still running: reconnecting, or waiting for the alternate source.
    pub fn recovering(&self, now: Instant) -> bool {
        self.reconnecting() || self.alt_until.is_some_and(|t| now < t)
    }

    /// Explicit Retry of a stopped live stream: fresh budget, the reopen is about to be posted.
    pub fn restart(&mut self) {
        self.attempt = 0;
        self.retry_at = None;
        self.alt_until = None;
        self.error = None;
        self.reopening = true;
        self.last_pos = None;
        self.last_progress_at = Instant::now();
    }

    /// Resume point to store for a VOD session; marks the save time.
    pub fn save_position(&mut self) -> Option<Command> {
        if self.is_live() {
            return None;
        }
        let (track, (position_s, duration_s)) = self.track.clone().zip(self.known)?;
        self.last_save = Instant::now();
        Some(Command::SavePosition {
            track,
            position_s,
            duration_s,
        })
    }

    pub fn autonext_due(&self, now: Instant) -> bool {
        self.autonext.as_ref().is_some_and(|n| now >= n.deadline)
    }

    /// Resolves the countdown: `play_now` false cancels. None when no countdown was running.
    pub fn autonext_choice(&mut self, play_now: bool) -> Option<NextChoice> {
        let next = self.autonext.take()?;
        let cmd = play_now
            .then(|| {
                let (series, track) = self.series.as_ref().zip(self.track.as_ref())?;
                series.play_command(track.profile, track.source, &next.episode_id)
            })
            .flatten();
        Some(cmd.map_or(NextChoice::Stop, |c| NextChoice::Play(Box::new(c))))
    }
}

/// How an "up next" countdown ended.
#[derive(Debug)]
pub enum NextChoice {
    Play(Box<Command>),
    /// Cancelled, or the episode could not be resolved: the player stops.
    Stop,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_retries_five_times_then_gives_up() {
        let a = |n| end_action(MediaKind::Live, n, true);
        assert_eq!(a(0), EndAction::Retry(Duration::from_millis(250)));
        assert_eq!(a(4), EndAction::Retry(Duration::from_secs(4)));
        assert_eq!(a(5), EndAction::GiveUp);
        assert_eq!(
            end_action(MediaKind::Live, 0, false),
            EndAction::Retry(Duration::from_millis(250))
        );
    }

    #[test]
    fn vod_finishes_or_fails_without_retry() {
        assert_eq!(end_action(MediaKind::Movie, 0, false), EndAction::Finish);
        assert_eq!(end_action(MediaKind::Series, 0, true), EndAction::GiveUp);
    }
}

//! `PlaySession`: the native player reports ticks and obeys the returned `Directive`s. Resume, retry,
//! auto-next, scrobbling and track memory stay in core (`playback::*`); this only translates, mirroring
//! the Slint glue (`src/slint_ui/player/playback.rs`).
use crate::core::lock_recover;
use crate::error::{CoreError, scrub};
use crate::playback::{PlayCtx, embedded};
use crate::types::{Directive, PlayRequestItem, PlayerState, TickReport};
use parabole_core::app::AppCore;
use parabole_core::playback::lifecycle::close_out;
use parabole_core::playback::session::{NextChoice, Session};
use parabole_core::playback::zap::ZapBuffer;
use parabole_core::player::Notice;
use parabole_core::worker::EmbedPlay;
use std::fmt;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// After a `Reopen` the shell may still report the old terminal state for a moment; it is not a new failure.
const REOPEN_GRACE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Loading,
    Active,
    Terminal,
}

pub(crate) struct State {
    pub session: Session,
    pub zap: ZapBuffer,
    pub closed: bool,
    phase: Option<Phase>,
    ignore_terminal_until: Option<Instant>,
    awake: Option<bool>,
    gave_up: bool,
    autonext_shown: bool,
}

/// One playing stream. Methods lock only this session; the `AppCore` lock is taken briefly, never across
/// a foreign call.
#[derive(uniffi::Object)]
pub struct PlaySession {
    pub(crate) state: Mutex<State>,
    pub(crate) core: Weak<Mutex<Option<AppCore>>>,
    ctx: Arc<Mutex<PlayCtx>>,
    title: String,
    is_live: bool,
    stream_id: Option<i64>,
}

impl fmt::Debug for PlaySession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaySession")
            .field("title", &self.title)
            .field("stream_id", &self.stream_id)
            .finish()
    }
}

/// Identity: two handles are equal when they are the same session (lets `CoreEvent` stay comparable).
impl PartialEq for PlaySession {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
impl Eq for PlaySession {}

impl PlaySession {
    pub(crate) fn new(
        play: EmbedPlay,
        announce: Option<String>,
        core: Weak<Mutex<Option<AppCore>>>,
        ctx: Arc<Mutex<PlayCtx>>,
    ) -> Self {
        let (title, stream_id) = (play.req.title.clone(), play.stream_id);
        let mut session = Session::new(play);
        session.announce = announce;
        Self {
            is_live: session.is_live(),
            title: scrub(&title),
            stream_id,
            ctx,
            core,
            state: Mutex::new(State {
                session,
                zap: ZapBuffer::default(),
                closed: false,
                phase: None,
                ignore_terminal_until: None,
                awake: None,
                gave_up: false,
                autonext_shown: false,
            }),
        }
    }

    pub(crate) fn with_core<T>(&self, f: impl FnOnce(&mut AppCore) -> T) -> Option<T> {
        let shared = self.core.upgrade()?;
        let mut guard = lock_recover(&shared);
        guard.as_mut().map(f)
    }

    pub(crate) fn meta(&self) -> (&str, bool, Option<i64>) {
        (&self.title, self.is_live, self.stream_id)
    }

    pub(crate) fn request_item(&self) -> Result<PlayRequestItem, CoreError> {
        PlayRequestItem::try_from(lock_recover(&self.state).session.req.clone())
    }

    pub(crate) fn run_tick(&self, report: TickReport) -> Vec<Directive> {
        let mut st = lock_recover(&self.state);
        if st.closed {
            return Vec::new();
        }
        self.with_core(|core| st.tick(core, &self.ctx, report))
            .unwrap_or_else(|| {
                st.closed = true;
                vec![Directive::Stop]
            })
    }

    pub(crate) fn run_autonext(&self, play_now: bool) -> bool {
        let mut st = lock_recover(&self.state);
        if st.closed {
            return false;
        }
        self.with_core(|core| st.autonext(core, play_now, &mut Vec::new()))
            .unwrap_or(false)
    }

    pub(crate) fn run_retry(&self) -> Option<PlayRequestItem> {
        let mut guard = lock_recover(&self.state);
        let st = &mut *guard;
        let now = Instant::now();
        let s = &mut st.session;
        if st.closed || !s.is_live() || s.error.is_none() || s.recovering(now) {
            return None;
        }
        s.restart();
        st.gave_up = false;
        st.begin_reopen(now);
        let mut ctx = lock_recover(&self.ctx);
        ctx.switched_to = None;
        ctx.pending_switch = None;
        PlayRequestItem::try_from(st.session.req.clone()).ok()
    }

    pub(crate) fn run_close(&self) {
        let mut st = lock_recover(&self.state);
        if st.closed {
            return;
        }
        st.closed = true;
        // the last position and the scrobble stop must reach the worker while it still runs
        self.with_core(|core| close_out(Some(&mut st.session), &core.worker));
    }
}

impl Drop for PlaySession {
    fn drop(&mut self) {
        self.run_close();
    }
}

impl State {
    fn begin_reopen(&mut self, now: Instant) {
        self.phase = None;
        self.ignore_terminal_until = Some(now + REOPEN_GRACE);
    }

    /// Edge-detects the player state: core wants one notice per transition, not one per tick.
    fn notices(&mut self, state: &PlayerState, now: Instant) -> Vec<Notice> {
        let phase = match state {
            PlayerState::Loading => Phase::Loading,
            PlayerState::Playing | PlayerState::Paused => Phase::Active,
            PlayerState::Ended | PlayerState::Failed { .. } => Phase::Terminal,
        };
        if phase != Phase::Terminal {
            self.ignore_terminal_until = None;
        } else if self.ignore_terminal_until.is_some_and(|t| now < t) {
            return Vec::new();
        }
        let prev = self.phase.replace(phase);
        match phase {
            Phase::Active if prev != Some(Phase::Active) => vec![Notice::Loaded],
            Phase::Terminal if prev != Some(Phase::Terminal) => vec![Notice::Ended {
                failed: matches!(state, PlayerState::Failed { .. }),
            }],
            _ => Vec::new(),
        }
    }

    fn awake(&mut self, on: bool, out: &mut Vec<Directive>) {
        if self.awake != Some(on) {
            self.awake = Some(on);
            out.push(Directive::KeepScreenOn { on });
        }
    }

    /// The session is over: the shell stops its player; the final save and scrobble stop go out here.
    fn finish(&mut self, core: &AppCore, out: &mut Vec<Directive>) {
        self.awake(false, out);
        out.push(Directive::Stop);
        self.closed = true;
        close_out(Some(&mut self.session), &core.worker);
    }

    /// True when the next episode was requested (it arrives as a new `PlayReady`); false stops the session.
    fn autonext(&mut self, core: &AppCore, play_now: bool, out: &mut Vec<Directive>) -> bool {
        self.autonext_shown = false;
        match self.session.autonext_choice(play_now) {
            Some(NextChoice::Play(cmd)) => {
                core.worker.send(embedded(*cmd));
                true
            }
            Some(NextChoice::Stop) => {
                self.finish(core, out);
                false
            }
            None => false,
        }
    }
}

mod tick_map;

//! The tick -> directive mapping: one `step` of core's tick, each `TickAction` run like the Slint glue does.
use super::State;
use crate::core::lock_recover;
use crate::error::scrub;
use crate::playback::{PlayCtx, embedded};
use crate::types::{Directive, PlayRequestItem, PlayerState, TickReport, TrackKindItem};
use parabole_core::app::AppCore;
use parabole_core::playback::alternate::{Switch, pick_alternate, trying_text};
use parabole_core::playback::probe::PlayerProbe;
use parabole_core::playback::session::ALTERNATE_GRACE;
use parabole_core::playback::tick::{self, TickAction, TickInput};
use parabole_core::playback::{quality, scrobble, track_memory};
use parabole_core::smart::view::next_variant;
use std::sync::Mutex;
use std::time::Instant;

impl State {
    pub(super) fn tick(
        &mut self,
        core: &mut AppCore,
        ctx: &Mutex<PlayCtx>,
        r: TickReport,
    ) -> Vec<Directive> {
        let now = Instant::now();
        let mut out = Vec::new();
        if self.session.autonext_due(now) {
            self.autonext(core, true, &mut out);
            if self.closed {
                return out;
            }
        }
        let paused = matches!(r.state, PlayerState::Paused);
        let live_pos = matches!(r.state, PlayerState::Playing | PlayerState::Paused);
        let mut probe: PlayerProbe = r.probe.map(Into::into).unwrap_or_default();
        if live_pos && probe.time_pos.is_none() {
            probe.time_pos = r.position_s;
        }
        let notices = self.notices(&r.state, now);
        let input = TickInput {
            notices: &notices,
            time_pos: r.position_s,
            duration: r.duration_s,
            paused,
            now,
        };
        let (mut stop, mut switch) = (false, None);
        for action in tick::step(&mut self.session, &input) {
            match action {
                TickAction::RecordFailure => quality::on_give_up(&core.writer, &self.session),
                TickAction::Quality => quality::on_tick(&core.writer, &probe, &mut self.session),
                TickAction::Reopen => match PlayRequestItem::try_from(self.session.req.clone()) {
                    Ok(request) => {
                        self.begin_reopen(now);
                        out.push(Directive::Reopen { request });
                    }
                    Err(e) => out.push(Directive::GaveUp {
                        detail: e.to_string(),
                    }),
                },
                TickAction::Announce(text) => out.push(Directive::Toast { text: scrub(&text) }),
                TickAction::Send(cmd) => core.worker.send(*cmd),
                TickAction::ScrobbleStop => {
                    scrobble::stop(&core.worker, &mut self.session, true);
                    self.awake(false, &mut out);
                }
                TickAction::KeepAwake => self.awake(!paused, &mut out),
                TickAction::Scrobble => scrobble::tick(&core.worker, &mut self.session, paused),
                TickAction::TrackMemory => {
                    let (_, choice) =
                        track_memory::tick(&core.db, &core.writer, &probe, &mut self.session);
                    for (kind, id) in choice.into_iter().flat_map(|c| {
                        [(TrackKindItem::Audio, c.audio), (TrackKindItem::Sub, c.sub)]
                    }) {
                        if let Some(id) = id {
                            out.push(Directive::SelectTrack { kind, id });
                        }
                    }
                }
                TickAction::SwitchAlternate(id) => switch = Some(id),
                TickAction::StopEmbedded => stop = true,
            }
        }
        if stop {
            self.finish(core, &mut out);
            return out;
        }
        if let Some(failed) = switch {
            self.switch_alternate(core, ctx, failed, now, &mut out);
        }
        self.announce_state(now, &mut out);
        out
    }

    /// Directives that follow from the session's state rather than from one action.
    fn announce_state(&mut self, now: Instant, out: &mut Vec<Directive>) {
        let s = &self.session;
        if let Some(n) = s.autonext.as_ref().filter(|_| !self.autonext_shown) {
            let seconds = n
                .deadline
                .saturating_duration_since(now)
                .as_secs_f64()
                .ceil() as u32;
            let title = match &s.series {
                Some(ctx) => format!("{} {}", ctx.title, n.label),
                None => n.label.clone(),
            };
            self.autonext_shown = true;
            out.push(Directive::AutoNext {
                seconds,
                title: scrub(&title),
            });
        }
        if let Some(e) = s
            .error
            .as_ref()
            .filter(|_| !s.recovering(now) && !self.gave_up)
        {
            let detail = scrub(e);
            self.gave_up = true;
            out.push(Directive::GaveUp { detail });
        }
    }

    /// Core picks another source of the failed channel; the answer is a new session (`PlayReady`).
    fn switch_alternate(
        &mut self,
        core: &mut AppCore,
        ctx: &Mutex<PlayCtx>,
        failed: i64,
        now: Instant,
        out: &mut Vec<Directive>,
    ) {
        let profile = core.profile();
        let smart = core
            .state
            .smart
            .then(|| next_variant(&core.smart, failed))
            .flatten()
            .map(|r| (r.id, core.source_name(r.source_id).to_string()));
        let mut ctx = lock_recover(ctx);
        let db = &core.db;
        let pick = pick_alternate(failed, profile, &mut ctx.switched_to, smart, || {
            db.alternates(profile, failed)
        });
        match pick {
            Some(Switch::Play {
                command,
                stream_id,
                source,
            }) => {
                out.push(Directive::Toast {
                    text: scrub(&trying_text(&source)),
                });
                self.session.alt_until = Some(now + ALTERNATE_GRACE);
                ctx.pending_switch = Some((stream_id, source));
                core.worker.send(embedded(*command));
            }
            Some(Switch::Failed(msg)) => out.push(Directive::Toast { text: scrub(&msg) }),
            None => {}
        }
    }
}

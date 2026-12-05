//! Background thread for network, DB-write and player jobs. The UI talks to it
//! through `Command`/`Event` channels and never blocks on it.

pub mod auto_refresh;
mod embed;
pub mod epg;
mod jobs;
pub mod meta;
mod play;
pub mod player_settings;
#[cfg(test)]
mod retention_tests;
pub mod scan;
mod sports;
pub mod sports_settings;
#[cfg(test)]
mod tests;
pub mod trakt;
#[cfg(feature = "self-update")]
mod update;

pub use embed::{EmbedPlay, SeriesCtx, Track, episode_key};
pub use scan::{ScanControl, ScanStatus};
pub use sports::SportsUpdate;
pub use trakt::TraktUpdate;
#[cfg(feature = "self-update")]
pub use update::{UpdateEvent, channel as update_channel};

use crate::db::Db;
use crate::model::{
    Episode, GuideId, MediaInfo, MediaKind, Meta, ParsedPlaylist, PlayRequest, ProfileId, Season,
    Source, SourceId, StreamRow,
};
use crate::player::{ExternalPlayer, PlayerKind};
use crate::sources;
use anyhow::{Context, Result};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

pub type Repaint = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug)]
pub enum Command {
    /// Loads one sport of the Sports tab: cached data at once, then refreshes stale parts in the background.
    Sports {
        sport: String,
        langs: Vec<String>,
    },
    AddSource(ProfileId, Source),
    UpdateSource(Source),
    DeleteSource(SourceId),
    Refresh(SourceId),
    RefreshAll(ProfileId),
    /// Refreshes the profile's sources older than the `auto_refresh_hours` setting, one at a time.
    AutoRefresh(ProfileId),
    CheckAccount(SourceId),
    AccountChecked(SourceId, Result<String, String>),
    TestSource(Source),
    LoadInfo {
        source: SourceId,
        media: MediaKind,
        key: String,
    },
    LoadSeries {
        source: SourceId,
        key: String,
    },
    /// Resolves online (IMDb/Trakt) details; answered by `Event::MetaLoaded`.
    LoadMeta {
        source: SourceId,
        media: MediaKind,
        key: String,
    },
    Play {
        profile: ProfileId,
        stream_id: i64,
        kind: Option<PlayerKind>,
    },
    PlayEpisode {
        profile: ProfileId,
        source: SourceId,
        episode: Episode,
        title: String,
        kind: Option<PlayerKind>,
        series: Option<SeriesCtx>,
    },
    CopyUrl {
        stream_id: i64,
    },
    /// Command-palette search across every media kind; answered by `Event::SearchResults`.
    Search {
        profile: ProfileId,
        query: String,
        seq: u64,
    },
    /// Hand an already-resolved request to a player (embedded-player fallback).
    LaunchRequest {
        req: PlayRequest,
        kind: PlayerKind,
        track: Option<Track>,
        stream_id: Option<i64>,
    },
    SavePosition {
        track: Track,
        position_s: f64,
        duration_s: f64,
    },
    /// Reload the external mpv stream, landing on the live edge.
    GoLive,
    StopPlayer,
    Fetched(SourceId, Result<ParsedPlaylist, String>),
    /// Refreshes one source's TV guide; guide jobs run one at a time.
    RefreshEpg(GuideId),
    EpgFetched(GuideId, Result<crate::epg::ParsedGuide, String>),
    RelinkEpg,
    TraktConnect(ProfileId),
    TraktCancel,
    TraktDisconnect(ProfileId),
    /// Reports playback to Trakt (episodes need `series_key` and `episode` = season, number).
    Scrobble {
        track: Track,
        series_key: Option<String>,
        episode: Option<(i64, i64)>,
        action: crate::trakt::scrobble::Action,
        progress: f32,
    },
    /// Mirrors a manual watched mark of an episode to Trakt.
    TraktHistory {
        profile: ProfileId,
        source: SourceId,
        series_key: String,
        season: i64,
        number: i64,
        watched: bool,
    },
    /// `current` is the running app's version; answered by `Event::Update`.
    #[cfg(feature = "self-update")]
    CheckUpdate {
        current: String,
        manual: bool,
    },
    #[cfg(feature = "self-update")]
    InstallUpdate(crate::update::Offer),
    #[cfg(feature = "self-update")]
    ToggleUpdateChannel {
        current: String,
    },
    Quit,
}

#[derive(Debug)]
pub enum Event {
    #[cfg(feature = "self-update")]
    Update(UpdateEvent),
    Sports(SportsUpdate),
    Trakt(TraktUpdate),
    ScanStatus(ScanStatus),
    SourceChanged,
    RefreshStarted(SourceId),
    RefreshDone(SourceId, Result<(), String>),
    EpgUpdated(GuideId, Result<(), String>),
    EpgRelinked,
    AccountChecked(SourceId, Result<(), String>),
    TestResult(Result<String, String>),
    InfoLoaded {
        source: SourceId,
        media: MediaKind,
        key: String,
        result: Result<MediaInfo, String>,
    },
    SeriesLoaded {
        source: SourceId,
        key: String,
        result: Result<Vec<Season>, String>,
    },
    MetaLoaded {
        source: SourceId,
        media: MediaKind,
        key: String,
        meta: Option<Meta>,
    },
    SearchResults {
        seq: u64,
        rows: Vec<StreamRow>,
    },
    Playing {
        title: String,
        kind: PlayerKind,
        media: MediaKind,
    },
    PlayEmbedded(Box<EmbedPlay>),
    PlayerStopped,
    PlayFailed(String),
    UrlReady(String),
    Error(String),
}

pub struct Handle {
    pub tx: Sender<Command>,
    pub rx: Receiver<Event>,
    pub scan: Arc<ScanControl>,
}

impl Handle {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }

    /// Background scans wait while the embedded player is running.
    pub fn set_embedded_playing(&self, on: bool) {
        self.scan.embedded_playing.store(on, Ordering::Relaxed);
    }
}

pub fn spawn(db_path: PathBuf, repaint: Repaint) -> Result<Handle> {
    let db = Db::open(&db_path).context("open worker database")?;
    let (tx, cmd_rx) = channel();
    let (ev_tx, rx) = channel();
    let scan = scan::spawn(&db_path, ev_tx.clone(), repaint.clone())?;
    let trakt = trakt::spawn(&db_path, ev_tx.clone(), repaint.clone())?;
    let mut worker = Worker {
        scan: scan.clone(),
        trakt,
        db,
        db_path: db_path.clone(),
        sports_busy: Arc::new(AtomicBool::new(false)),
        player: ExternalPlayer::default(),
        cmd_tx: tx.clone(),
        ev_tx,
        repaint,
        was_playing: false,
        auto_queue: VecDeque::new(),
        in_flight: HashSet::new(),
        epg_queue: VecDeque::new(),
        epg_busy: None,
        epg_dirty: false,
    };
    thread::Builder::new()
        .name("worker".into())
        .spawn(move || worker.run(cmd_rx))
        .context("spawn worker thread")?;
    Ok(Handle { tx, rx, scan })
}

struct Worker {
    scan: Arc<ScanControl>,
    trakt: Sender<trakt::Job>,
    db: Db,
    db_path: PathBuf,
    sports_busy: Arc<AtomicBool>,
    player: ExternalPlayer,
    cmd_tx: Sender<Command>,
    ev_tx: Sender<Event>,
    repaint: Repaint,
    was_playing: bool,
    auto_queue: VecDeque<SourceId>,
    in_flight: HashSet<SourceId>,
    epg_queue: VecDeque<GuideId>,
    epg_busy: Option<GuideId>,
    epg_dirty: bool,
}

impl Worker {
    fn emit(&self, ev: Event) {
        let _ = self.ev_tx.send(ev);
        (self.repaint)();
    }

    fn run(&mut self, rx: Receiver<Command>) {
        loop {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(cmd) => self.handle(cmd),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let playing = self.player.is_running();
            if self.was_playing && !playing {
                self.emit(Event::PlayerStopped);
            }
            self.was_playing = playing;
            self.scan.external_playing.store(playing, Ordering::Relaxed);
        }
        self.player.stop();
    }

    fn handle(&mut self, cmd: Command) {
        let result = match cmd {
            Command::AddSource(profile, src) => self.add_source(profile, &src),
            Command::UpdateSource(src) => self.db.update_source(&src).map(|_| self.changed()),
            Command::DeleteSource(id) => self.db.delete_source(id).map(|_| self.changed()),
            Command::Refresh(id) => self.start_refresh(id),
            Command::RefreshAll(profile) => self.refresh_all(profile),
            Command::AutoRefresh(profile) => self.auto_refresh(profile),
            Command::CheckAccount(id) => self.check_account(id),
            Command::AccountChecked(id, res) => self.apply_account(id, res),
            Command::TestSource(src) => {
                self.test_source(src);
                Ok(())
            }
            Command::LoadInfo { source, media, key } => self.load_info(source, media, key),
            Command::LoadSeries { source, key } => self.load_series(source, key),
            Command::LoadMeta { source, media, key } => self.load_meta(source, media, key),
            Command::Fetched(id, res) => self.apply_fetched(id, res),
            Command::RefreshEpg(id) => {
                self.queue_epg(id);
                Ok(())
            }
            Command::RelinkEpg => {
                self.relink_epg();
                Ok(())
            }
            Command::EpgFetched(id, res) => {
                self.apply_epg(id, res);
                Ok(())
            }
            Command::Play {
                profile,
                stream_id,
                kind,
            } => self.play(profile, stream_id, kind.as_ref()),
            Command::PlayEpisode {
                profile,
                source,
                episode,
                title,
                kind,
                series,
            } => self.play_episode(profile, source, &episode, title, kind.as_ref(), series),
            Command::CopyUrl { stream_id } => self.copy_url(stream_id),
            Command::Search {
                profile,
                query,
                seq,
            } => self.db.search(profile, None, None, &query, 20).map(|rows| {
                self.emit(Event::SearchResults { seq, rows });
            }),
            Command::LaunchRequest {
                req,
                kind,
                track,
                stream_id,
            } => self.launch_request(req, kind, track, stream_id),
            Command::SavePosition {
                track,
                position_s,
                duration_s,
            } => self.save_position(&track, position_s, duration_s),
            Command::GoLive => self.player.go_live(),
            Command::StopPlayer => {
                self.player.stop();
                Ok(())
            }
            Command::Sports { sport, langs } => self.sports(sport, langs),
            #[cfg(feature = "self-update")]
            Command::CheckUpdate { current, manual } => {
                self.check_update(current, manual);
                Ok(())
            }
            #[cfg(feature = "self-update")]
            Command::InstallUpdate(offer) => {
                self.install_update(offer);
                Ok(())
            }
            #[cfg(feature = "self-update")]
            Command::ToggleUpdateChannel { current } => self.toggle_update_channel(current),
            Command::TraktConnect(p) => self.trakt_job(trakt::Job::Connect(p)),
            Command::TraktCancel => self.trakt_job(trakt::Job::CancelConnect),
            Command::TraktDisconnect(p) => self.trakt_job(trakt::Job::Disconnect(p)),
            Command::Scrobble {
                track,
                series_key,
                episode,
                action,
                progress,
            } => self.trakt_job(trakt::Job::Scrobble {
                track,
                series_key,
                episode,
                action,
                progress,
            }),
            Command::TraktHistory {
                profile,
                source,
                series_key,
                season,
                number,
                watched,
            } => self.trakt_job(trakt::Job::History {
                profile,
                source,
                series_key,
                season,
                number,
                watched,
            }),
            Command::Quit => Ok(()),
        };
        if let Err(e) = result {
            self.emit(Event::Error(format!("{e:#}")));
        }
    }

    fn trakt_job(&self, job: trakt::Job) -> Result<()> {
        self.trakt.send(job).context("Trakt thread is gone")
    }

    fn changed(&self) {
        self.emit(Event::SourceChanged);
    }

    fn add_source(&mut self, profile: ProfileId, src: &Source) -> Result<()> {
        let id = self.db.add_source(profile, src)?;
        self.changed();
        self.start_refresh(id)
    }

    fn refresh_all(&mut self, profile: ProfileId) -> Result<()> {
        for s in self.db.profile_sources(profile)? {
            self.start_refresh(s.id)?;
        }
        Ok(())
    }

    fn start_refresh(&mut self, id: SourceId) -> Result<()> {
        let source = self.db.source(id)?;
        // a running refresh will emit RefreshDone for this request too
        if !self.in_flight.insert(id) {
            return Ok(());
        }
        self.emit(Event::RefreshStarted(id));
        let tx = self.cmd_tx.clone();
        let repaint = self.repaint.clone();
        thread::spawn(move || {
            let res = sources::fetch(&source).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Command::Fetched(id, res));
            repaint();
        });
        Ok(())
    }

    fn apply_fetched(&mut self, id: SourceId, res: Result<ParsedPlaylist, String>) -> Result<()> {
        self.in_flight.remove(&id);
        let outcome = match res {
            Ok(data) => self
                .db
                .replace_source_data(id, &data)
                .map_err(|e| format!("{e:#}")),
            Err(e) => Err(e),
        };
        self.db
            .set_refresh_result(id, outcome.as_ref().err().map(String::as_str))?;
        let imported = outcome.is_ok();
        self.emit(Event::RefreshDone(id, outcome));
        if imported {
            epg::relink(&mut self.db)?;
            if let Some(g) = self.db.provider_guide(id)? {
                self.queue_epg(g);
            }
        }
        self.next_auto();
        Ok(())
    }

    fn load_series(&mut self, source: SourceId, key: String) -> Result<()> {
        let src = self.db.source(source)?;
        let (tx, repaint) = (self.ev_tx.clone(), self.repaint.clone());
        thread::spawn(move || {
            let fetched = sources::fetch_series(&src, &key).map_err(|e| format!("{e:#}"));
            let result = match fetched {
                Ok((info, seasons)) => {
                    let _ = tx.send(Event::InfoLoaded {
                        source,
                        media: MediaKind::Series,
                        key: key.clone(),
                        result: Ok(info),
                    });
                    Ok(seasons)
                }
                Err(e) => Err(e),
            };
            let _ = tx.send(Event::SeriesLoaded {
                source,
                key,
                result,
            });
            repaint();
        });
        Ok(())
    }
}

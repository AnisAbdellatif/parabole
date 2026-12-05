//! Shared fixture: a core over a local M3U, and helpers for playing the fake native player.
#![allow(dead_code)]
use parabole_core::db::Db;
use parabole_ffi::{
    CoreConfig, CoreEvent, EventListener, ParaboleCore, Platform, PlaySession, PlayerState,
    SourceDraft, SourceKindItem, TickReport, TrackItem, TrackKindItem,
};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const WAIT: Duration = Duration::from_secs(10);
pub const M3U: &str = "#EXTM3U\n\
#EXTINF:-1 tvg-chno=\"11\" group-title=\"News\",One\nhttp://127.0.0.1:1/live/secretuser/secretpw/1.ts\n\
#EXTINF:-1 tvg-chno=\"12\" group-title=\"News\",Twelve\nhttp://127.0.0.1:1/live/secretuser/secretpw/2.ts\n\
#EXTINF:-1 tvg-chno=\"13\" group-title=\"News\",Three\nhttp://127.0.0.1:1/live/secretuser/secretpw/3.ts\n\
#EXTINF:-1 group-title=\"Films\",Film\nhttp://127.0.0.1:1/movie/film.mp4\n";

pub struct Fwd(Mutex<Sender<CoreEvent>>);

impl EventListener for Fwd {
    fn on_event(&self, event: CoreEvent) {
        let _ = self.0.lock().unwrap().send(event);
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub core: Arc<ParaboleCore>,
    pub events: Receiver<CoreEvent>,
}

impl Rig {
    pub fn db_path(&self) -> PathBuf {
        self.dir.path().join("data/iptv.db")
    }

    pub fn wait_for(&self, pred: impl Fn(&CoreEvent) -> bool) -> CoreEvent {
        let end = Instant::now() + WAIT;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let ev = self
                .events
                .recv_timeout(left)
                .expect("event within timeout");
            if pred(&ev) {
                return ev;
            }
        }
    }

    pub fn id_of(&self, name: &str) -> i64 {
        let conn = rusqlite::Connection::open(self.db_path()).unwrap();
        conn.query_row("SELECT id FROM streams WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .unwrap()
    }

    pub fn session(&self, name: &str) -> Arc<PlaySession> {
        self.core.play(self.id_of(name)).unwrap();
        match self.wait_for(|e| matches!(e, CoreEvent::PlayReady { .. })) {
            CoreEvent::PlayReady { session } => session,
            _ => unreachable!(),
        }
    }

    /// Waits for the stored resume position of `name` (history is written by the worker, asynchronously).
    pub fn saved_position(&self, name: &str, want: f64) {
        let id = self.id_of(name);
        let end = Instant::now() + WAIT;
        loop {
            let db = Db::open(&self.db_path()).unwrap();
            let info = db.play_info(id).unwrap();
            let profile = self.core.profiles().unwrap()[0].id;
            let got = db
                .resume_position(profile, info.source_id, info.media, &info.key)
                .unwrap();
            if got == Some(want) {
                return;
            }
            assert!(
                Instant::now() < end,
                "position {want} not saved, have {got:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Workspace builds unify core's `desktop` feature in without `embedded-mpv`; the worker then hands streams to an external player.
pub fn skip() -> bool {
    let skip = !parabole_core::player::IN_APP_PLAYER;
    if skip {
        eprintln!("skipped: core built without an in-app player");
    }
    skip
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (tx, events) = channel();
    let config = CoreConfig {
        data_dir: dir.path().join("data").to_string_lossy().into_owned(),
        cache_dir: dir.path().join("cache").to_string_lossy().into_owned(),
        platform: Platform::AndroidTv,
        app_version: "test".into(),
    };
    let core = ParaboleCore::open(config, Arc::new(Fwd(Mutex::new(tx)))).unwrap();
    let list = dir.path().join("list.m3u");
    std::fs::write(&list, M3U).unwrap();
    core.add_source(SourceDraft {
        name: "Local".into(),
        kind: SourceKindItem::M3uFile,
        url: list.to_string_lossy().into_owned(),
        username: String::new(),
        password: String::new(),
        epg_url: None,
    })
    .unwrap();
    let rig = Rig { dir, core, events };
    rig.wait_for(|e| matches!(e, CoreEvent::RefreshDone { error: None, .. }));
    rig
}

pub fn report(state: PlayerState, pos: Option<f64>, dur: Option<f64>) -> TickReport {
    TickReport {
        position_s: pos,
        duration_s: dur,
        state,
        probe: None,
    }
}

pub fn track(id: i64, lang: &str, selected: bool) -> TrackItem {
    TrackItem {
        id,
        kind: TrackKindItem::Audio,
        lang: Some(lang.into()),
        title: None,
        selected,
    }
}

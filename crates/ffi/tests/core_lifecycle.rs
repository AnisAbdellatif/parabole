use parabole_ffi::{
    CoreConfig, CoreError, CoreEvent, EventListener, ParaboleCore, Platform, SourceDraft,
    SourceKindItem,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10);

struct Recorder {
    tx: Mutex<Sender<CoreEvent>>,
    panic_first: AtomicBool,
    core: OnceLock<Arc<ParaboleCore>>,
    reentered: Mutex<Sender<usize>>,
}

impl EventListener for Recorder {
    fn on_event(&self, event: CoreEvent) {
        if let Some(core) = self.core.get() {
            let n = core.profiles().map(|p| p.len()).unwrap_or(0);
            let _ = self.reentered.lock().unwrap().send(n);
        }
        let _ = self.tx.lock().unwrap().send(event);
        if self.panic_first.swap(false, Ordering::SeqCst) {
            panic!("listener failure");
        }
    }
}

struct Rig {
    dir: tempfile::TempDir,
    rec: Arc<Recorder>,
    events: Receiver<CoreEvent>,
    reentered: Receiver<usize>,
    core: Arc<ParaboleCore>,
}

fn open(panic_first: bool, reenter: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (tx, events) = channel();
    let (rtx, reentered) = channel();
    let rec = Arc::new(Recorder {
        tx: Mutex::new(tx),
        panic_first: AtomicBool::new(panic_first),
        core: OnceLock::new(),
        reentered: Mutex::new(rtx),
    });
    let config = CoreConfig {
        data_dir: dir.path().join("data").to_string_lossy().into_owned(),
        cache_dir: dir.path().join("cache").to_string_lossy().into_owned(),
        platform: Platform::AndroidTv,
        app_version: "test".into(),
    };
    let core = ParaboleCore::open(config, rec.clone()).expect("open");
    if reenter {
        rec.core.set(core.clone()).ok();
    }
    Rig {
        dir,
        rec,
        events,
        reentered,
        core,
    }
}

fn file_draft(rig: &Rig) -> SourceDraft {
    let path = rig.dir.path().join("list.m3u");
    std::fs::write(
        &path,
        "#EXTM3U\n#EXTINF:-1 group-title=\"News\",One\nhttp://127.0.0.1:1/1.ts\n",
    )
    .unwrap();
    SourceDraft {
        name: "Local".into(),
        kind: SourceKindItem::M3uFile,
        url: path.to_string_lossy().into_owned(),
        username: String::new(),
        password: String::new(),
        epg_url: None,
    }
}

fn wait_for(rx: &Receiver<CoreEvent>, pred: impl Fn(&CoreEvent) -> bool) -> CoreEvent {
    let end = Instant::now() + WAIT;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let ev = rx.recv_timeout(left).expect("event within timeout");
        if pred(&ev) {
            return ev;
        }
    }
}

fn done_ok(ev: &CoreEvent) -> bool {
    matches!(ev, CoreEvent::RefreshDone { error: None, .. })
}

#[test]
fn close_is_idempotent_and_later_calls_fail_closed() {
    let rig = open(false, false);
    rig.core.shutdown();
    rig.core.shutdown();
    assert_eq!(rig.core.profiles(), Err(CoreError::Closed));
    assert_eq!(rig.core.sources(), Err(CoreError::Closed));
    assert_eq!(rig.core.refresh_all(), Err(CoreError::Closed));
    assert_eq!(rig.core.on_background(), Err(CoreError::Closed));
}

#[test]
fn open_creates_the_database_and_default_profile() {
    let rig = open(false, false);
    assert!(rig.dir.path().join("data/iptv.db").exists());
    assert!(!rig.core.profiles().unwrap().is_empty());
    rig.core.shutdown();
}

#[test]
fn unknown_ids_are_not_found() {
    let rig = open(false, false);
    assert_eq!(rig.core.select_profile(9999), Err(CoreError::NotFound));
    assert_eq!(rig.core.refresh(9999), Err(CoreError::NotFound));
    assert_eq!(rig.core.delete_source(9999), Err(CoreError::NotFound));
    rig.core.shutdown();
}

#[test]
fn add_then_refresh_reports_started_and_done() {
    let rig = open(false, false);
    let id = rig.core.add_source(file_draft(&rig)).unwrap();
    assert!(id > 0);
    wait_for(&rig.events, done_ok);
    rig.core.refresh(id).unwrap();
    let started = wait_for(&rig.events, |e| {
        matches!(e, CoreEvent::RefreshStarted { .. })
    });
    assert_eq!(started, CoreEvent::RefreshStarted { source: id });
    wait_for(&rig.events, done_ok);
    let list = rig.core.sources().unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].refreshing);
    assert_eq!(list[0].error, None);
    rig.core.delete_source(id).unwrap();
    let end = Instant::now() + WAIT;
    while !rig.core.sources().unwrap().is_empty() {
        assert!(Instant::now() < end, "source not deleted");
        std::thread::sleep(Duration::from_millis(20));
    }
    rig.core.shutdown();
}

#[test]
fn listener_may_call_back_into_the_core() {
    let rig = open(false, true);
    rig.core.add_source(file_draft(&rig)).unwrap();
    // a call made under the core lock would deadlock and miss this timeout
    let n = rig.reentered.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(n >= 1);
    rig.core.shutdown();
}

#[test]
fn panicking_listener_does_not_stop_delivery() {
    let rig = open(true, false);
    let id = rig.core.add_source(file_draft(&rig)).unwrap();
    wait_for(&rig.events, done_ok);
    rig.core.refresh(id).unwrap();
    wait_for(&rig.events, |e| {
        matches!(e, CoreEvent::RefreshStarted { .. })
    });
    assert!(!rig.rec.panic_first.load(Ordering::SeqCst));
    rig.core.shutdown();
}

#[test]
fn close_while_events_flow_does_not_hang() {
    let rig = open(false, false);
    rig.core.add_source(file_draft(&rig)).unwrap();
    rig.core.refresh_all().unwrap();
    let (tx, rx) = channel();
    let core = rig.core.clone();
    std::thread::spawn(move || {
        core.shutdown();
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(5)).expect("close hung");
}

#[test]
fn source_list_never_exposes_credentials() {
    let rig = open(false, false);
    let draft = SourceDraft {
        name: "Provider".into(),
        kind: SourceKindItem::Xtream,
        url: "http://127.0.0.1:9".into(),
        username: "distinctive_user_123".into(),
        password: "distinctive_pass_456".into(),
        epg_url: None,
    };
    rig.core.add_source(draft).unwrap();
    let failed = wait_for(&rig.events, |e| {
        matches!(e, CoreEvent::RefreshDone { error: Some(_), .. })
    });
    let shown = format!("{:?}{failed:?}", rig.core.sources().unwrap());
    for secret in [
        "127.0.0.1:9",
        "distinctive_user_123",
        "distinctive_pass_456",
    ] {
        assert!(!shown.contains(secret), "leaked {secret}: {shown}");
    }
    rig.core.shutdown();
}

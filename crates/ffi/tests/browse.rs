use parabole_ffi::{
    CoreConfig, CoreError, CoreEvent, EventListener, MediaKind, ParaboleCore, Platform,
    SourceDraft, SourceKindItem,
};
use std::fmt::Write as _;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10);
const SECRET_HOST: &str = "secret-host.example:9999";
const SECRET_USER: &str = "distinctive_user_123";
const SECRET_PASS: &str = "distinctive_pass_456";

struct Recorder(Mutex<Sender<CoreEvent>>);

impl EventListener for Recorder {
    fn on_event(&self, event: CoreEvent) {
        let _ = self.0.lock().unwrap().send(event);
    }
}

struct Rig {
    dir: tempfile::TempDir,
    events: Receiver<CoreEvent>,
    core: Arc<ParaboleCore>,
}

fn open() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (tx, events) = channel();
    let config = CoreConfig {
        data_dir: dir.path().join("data").to_string_lossy().into_owned(),
        cache_dir: dir.path().join("cache").to_string_lossy().into_owned(),
        platform: Platform::AndroidTv,
        app_version: "test".into(),
    };
    let core = ParaboleCore::open(config, Arc::new(Recorder(Mutex::new(tx)))).expect("open");
    Rig { dir, events, core }
}

fn build_fixture_m3u() -> String {
    let mut m3u = String::from("#EXTM3U\n");
    for i in 1..=25 {
        let _ = writeln!(
            m3u,
            "#EXTINF:-1 group-title=\"Alpha\",Alpha {i:02}\nhttp://{SECRET_USER}:{SECRET_PASS}@{SECRET_HOST}/live/a{i}.ts"
        );
    }
    let _ = writeln!(
        m3u,
        "#EXTINF:-1 group-title=\"Beta\" tvg-logo=\"https://cdn.example.com/b1.png\",Beta Zephyr\nhttp://{SECRET_USER}:{SECRET_PASS}@{SECRET_HOST}/live/b1.ts"
    );
    let _ = writeln!(
        m3u,
        "#EXTINF:-1 group-title=\"Beta\" tvg-logo=\"javascript:alert(1)\",Beta Two\nhttp://{SECRET_USER}:{SECRET_PASS}@{SECRET_HOST}/live/b2.ts"
    );
    let _ = writeln!(
        m3u,
        "#EXTINF:-1 group-title=\"Beta\",Beta Three\nhttp://{SECRET_USER}:{SECRET_PASS}@{SECRET_HOST}/live/b3.ts"
    );
    for i in 1..=2 {
        let _ = writeln!(
            m3u,
            "#EXTINF:-1 group-title=\"Gamma\",Gamma {i}\nhttp://{SECRET_USER}:{SECRET_PASS}@{SECRET_HOST}/live/g{i}.ts"
        );
    }
    m3u
}

fn add_fixture_source(rig: &Rig, name: &str, body: &str) -> i64 {
    let path = rig.dir.path().join(format!("{name}.m3u"));
    std::fs::write(&path, body).unwrap();
    let draft = SourceDraft {
        name: name.into(),
        kind: SourceKindItem::M3uFile,
        url: path.to_string_lossy().into_owned(),
        username: String::new(),
        password: String::new(),
        epg_url: None,
    };
    let id = rig.core.add_source(draft).unwrap();
    wait_for(
        &rig.events,
        |e| matches!(e, CoreEvent::RefreshDone { source, error: None } if *source == id),
    );
    id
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

fn assert_no_secrets(debug_text: &str) {
    for secret in [SECRET_HOST, SECRET_USER, SECRET_PASS] {
        assert!(
            !debug_text.contains(secret),
            "leaked {secret}: {debug_text}"
        );
    }
}

#[test]
fn categories_and_streams_pagination_and_limit_clamping() {
    let rig = open();
    let src = add_fixture_source(&rig, "fixture", &build_fixture_m3u());

    let cats = rig.core.categories(src, MediaKind::Live).unwrap();
    let counts: Vec<(&str, i64)> = cats.iter().map(|c| (c.key.as_str(), c.count)).collect();
    assert_eq!(counts, [("Alpha", 25), ("Beta", 3), ("Gamma", 2)]);

    let p0 = rig
        .core
        .streams(src, MediaKind::Live, "Alpha".into(), 0, 10)
        .unwrap();
    assert_eq!(p0.rows.len(), 10);
    assert_eq!(p0.total, 25);
    assert_eq!(p0.offset, 0);
    assert_eq!(p0.rows[0].name, "Alpha 01");
    assert_eq!(p0.rows[9].name, "Alpha 10");

    let p2 = rig
        .core
        .streams(src, MediaKind::Live, "Alpha".into(), 20, 10)
        .unwrap();
    assert_eq!(p2.rows.len(), 5);
    assert_eq!(p2.total, 25);
    assert_eq!(p2.rows[0].name, "Alpha 21");

    let p3 = rig
        .core
        .streams(src, MediaKind::Live, "Alpha".into(), 30, 10)
        .unwrap();
    assert_eq!(p3.rows.len(), 0);
    assert_eq!(p3.total, 25);

    // limit=0 clamps to 1
    let min_lim = rig
        .core
        .streams(src, MediaKind::Live, "Alpha".into(), 0, 0)
        .unwrap();
    assert_eq!(min_lim.rows.len(), 1);

    // limit=5000 clamps to 500 on a >500-row category
    let mut big = String::from("#EXTM3U\n");
    for i in 1..=505 {
        let _ = writeln!(
            big,
            "#EXTINF:-1 group-title=\"Big\",Big {i:03}\nhttp://{SECRET_USER}:{SECRET_PASS}@{SECRET_HOST}/live/big{i}.ts"
        );
    }
    let big_src = add_fixture_source(&rig, "big", &big);
    let clamped = rig
        .core
        .streams(big_src, MediaKind::Live, "Big".into(), 0, 5000)
        .unwrap();
    assert_eq!(clamped.rows.len(), 500);
    assert_eq!(clamped.total, 505);

    assert_no_secrets(&format!("{cats:?}{p0:?}{p2:?}{clamped:?}"));
    rig.core.shutdown();
}

#[test]
fn favorites_toggle_and_unknown_stream_not_found() {
    let rig = open();
    let src = add_fixture_source(&rig, "fav", &build_fixture_m3u());

    let beta = rig
        .core
        .streams(src, MediaKind::Live, "Beta".into(), 0, 10)
        .unwrap();
    assert_eq!(
        beta.rows[0].logo_url.as_deref(),
        Some("https://cdn.example.com/b1.png")
    );
    assert_eq!(beta.rows[1].logo_url, None);

    let target_id = beta.rows[0].id;
    rig.core.set_favorite(target_id, true).unwrap();

    let favs = rig.core.favorites(MediaKind::Live, 0, 50).unwrap();
    assert_eq!(favs.total, 1);
    assert_eq!(favs.rows.len(), 1);
    assert_eq!(favs.rows[0].id, target_id);
    assert!(favs.rows[0].favorite);

    rig.core.set_favorite(target_id, false).unwrap();
    let favs_after = rig.core.favorites(MediaKind::Live, 0, 50).unwrap();
    assert_eq!(favs_after.total, 0);
    assert!(favs_after.rows.is_empty());

    assert_eq!(
        rig.core.set_favorite(999_999, true),
        Err(CoreError::NotFound)
    );
    assert_no_secrets(&format!("{beta:?}{favs:?}"));
    rig.core.shutdown();
}

#[test]
fn search_delivers_tagged_events_for_matching_and_empty_queries() {
    let rig = open();
    add_fixture_source(&rig, "search", &build_fixture_m3u());

    rig.core.search("Zephyr".into(), 11).unwrap();
    rig.core.search("Gamma".into(), 12).unwrap();
    rig.core.search("   ".into(), 13).unwrap();

    let e11 = wait_for(&rig.events, |e| {
        matches!(e, CoreEvent::SearchResults { seq: 11, .. })
    });
    let e12 = wait_for(&rig.events, |e| {
        matches!(e, CoreEvent::SearchResults { seq: 12, .. })
    });
    let e13 = wait_for(&rig.events, |e| {
        matches!(e, CoreEvent::SearchResults { seq: 13, .. })
    });

    match &e11 {
        CoreEvent::SearchResults { seq: 11, rows } => {
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].name, "Beta Zephyr");
        }
        other => panic!("unexpected {other:?}"),
    }
    match &e12 {
        CoreEvent::SearchResults { seq: 12, rows } => {
            assert_eq!(rows.len(), 2);
            assert!(rows.iter().all(|r| r.name.starts_with("Gamma")));
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(
        e13,
        CoreEvent::SearchResults {
            seq: 13,
            rows: Vec::new()
        }
    );
    assert_no_secrets(&format!("{e11:?}{e12:?}{e13:?}"));
    rig.core.shutdown();
}

#[test]
fn guide_page_now_next_and_schedule_work_without_epg() {
    let rig = open();
    let src = add_fixture_source(&rig, "epg", &build_fixture_m3u());

    let page = rig.core.guide_page(src, "Alpha".into(), 0, 0).unwrap();
    assert_eq!(page.total, 25);
    assert_eq!(page.page, 0);
    assert_eq!(page.rows.len(), 25);
    assert_eq!(page.ticks.len(), 6);
    assert!(page.rows.iter().all(|r| r.available && r.blocks.is_empty()));

    // Out-of-bounds page clamps to last valid page (0).
    let clamped_page = rig.core.guide_page(src, "Alpha".into(), 9, 0).unwrap();
    assert_eq!(clamped_page.page, 0);
    assert_eq!(clamped_page.rows.len(), 25);

    let empty_cat = rig
        .core
        .guide_page(src, "NoSuchCategory".into(), 0, 3)
        .unwrap();
    assert_eq!(empty_cat.total, 0);
    assert!(empty_cat.rows.is_empty());

    let ids: Vec<i64> = page.rows.iter().take(3).map(|r| r.id).collect();
    let nn = rig.core.now_next(ids.clone()).unwrap();
    assert_eq!(nn.len(), 3);
    assert!(nn.iter().all(|x| x.now.is_none() && x.next.is_none()));

    let sched = rig.core.schedule(ids[0], 0, 10_000).unwrap();
    assert!(sched.is_empty());

    assert!(rig.core.recent(MediaKind::Live, 10).unwrap().is_empty());
    assert!(rig.core.continue_watching(10).unwrap().is_empty());

    assert_no_secrets(&format!("{page:?}{nn:?}{sched:?}"));
    rig.core.shutdown();
}

#[test]
fn load_info_without_provider_details_completes_without_hanging_or_leaking() {
    let rig = open();
    let m3u_src = add_fixture_source(&rig, "info", &build_fixture_m3u());

    rig.core
        .load_info(m3u_src, MediaKind::Movie, "k1".into())
        .unwrap();
    let m3u_ev = wait_for(
        &rig.events,
        |e| matches!(e, CoreEvent::InfoLoaded { source, .. } if *source == m3u_src),
    );
    assert!(matches!(
        m3u_ev,
        CoreEvent::InfoLoaded {
            info: None,
            error: Some(_),
            ..
        }
    ));

    // Also verify an Xtream failure event scrubs URL and credentials.
    let dead_xtream = "127.0.0.1:9";
    let xtream_src = rig
        .core
        .add_source(SourceDraft {
            name: "Dead Xtream".into(),
            kind: SourceKindItem::Xtream,
            url: format!("http://{dead_xtream}"),
            username: SECRET_USER.into(),
            password: SECRET_PASS.into(),
            epg_url: None,
        })
        .unwrap();
    rig.core
        .load_info(xtream_src, MediaKind::Movie, "42".into())
        .unwrap();
    let xtream_ev = wait_for(
        &rig.events,
        |e| matches!(e, CoreEvent::InfoLoaded { source, .. } if *source == xtream_src),
    );
    assert!(matches!(
        xtream_ev,
        CoreEvent::InfoLoaded {
            info: None,
            error: Some(_),
            ..
        }
    ));
    let dumped = format!("{m3u_ev:?}{xtream_ev:?}");
    assert_no_secrets(&dumped);
    assert!(
        !dumped.contains(dead_xtream),
        "leaked {dead_xtream}: {dumped}"
    );
    assert_eq!(
        rig.core.load_info(999_999, MediaKind::Movie, "k".into()),
        Err(CoreError::NotFound)
    );
    rig.core.load_series(m3u_src, "s1".into()).unwrap();
    let series_ev = wait_for(
        &rig.events,
        |e| matches!(e, CoreEvent::SeriesLoaded { source, .. } if *source == m3u_src),
    );
    assert!(matches!(
        series_ev,
        CoreEvent::SeriesLoaded { error: Some(_), .. }
    ));
    assert_no_secrets(&format!("{series_ev:?}"));
    rig.core.shutdown();
}

use super::*;
use crate::model::{Episode, EpisodeRef};

fn xtream() -> Source {
    Source {
        id: 1,
        name: "X".into(),
        kind: SourceKind::Xtream,
        url: String::new(),
        mirrors: Vec::new(),
        username: None,
        password: None,
        user_agent: None,
        output_format: None,
        last_refresh: None,
        last_error: None,
    }
}

fn row(resume: Option<&str>) -> StreamRow {
    StreamRow {
        id: 9,
        source_id: 1,
        media: MediaKind::Series,
        key: "show".into(),
        name: "Show".into(),
        num: None,
        logo: None,
        favorite: false,
        hidden: false,
        missing: false,
        progress: None,
        resume_episode: resume.map(|id| EpisodeRef {
            id: id.into(),
            label: "S01E02".into(),
        }),
    }
}

fn ep(id: &str, num: Option<i64>) -> Episode {
    Episode {
        id: id.into(),
        title: format!("t{id}"),
        episode_num: num,
        container_ext: None,
    }
}

fn seasons() -> Vec<Season> {
    vec![
        Season {
            number: 1,
            name: String::new(),
            episodes: vec![ep("a", Some(1)), ep("b", None)],
        },
        Season {
            number: 2,
            name: "Finale".into(),
            episodes: vec![ep("c", Some(1))],
        },
    ]
}

fn open() -> SeriesState {
    SeriesState::open(&[xtream()], &row(Some("b"))).unwrap()
}

#[test]
fn open_needs_an_xtream_source() {
    let mut other = xtream();
    other.kind = SourceKind::M3uUrl;
    let err = SeriesState::open(&[other], &row(None)).err();
    assert_eq!(err, Some("Episode lists need an Xtream source"));
    assert!(SeriesState::open(&[], &row(None)).is_err());
    let s = open();
    assert!(matches!(
        s.load_command(),
        Command::LoadSeries { source: 1, .. }
    ));
    assert_eq!(s.info_key(), (1, MediaKind::Series, "show".into()));
}

#[test]
fn loaded_matches_the_open_series_and_autoplays_once() {
    let mut s = open();
    assert_eq!(s.loaded(2, "show", Ok(seasons())), Loaded::Stale);
    assert_eq!(s.loaded(1, "other", Ok(seasons())), Loaded::Stale);
    assert!(s.view().loading);
    assert_eq!(
        s.loaded(1, "show", Ok(seasons())),
        Loaded::Ready {
            autoplay: Some("b".into())
        }
    );
    assert_eq!(
        s.loaded(1, "show", Ok(seasons())),
        Loaded::Ready { autoplay: None }
    );
    assert_eq!(
        s.loaded(1, "show", Err("down".into())),
        Loaded::Failed("Could not load series: down".into())
    );
}

#[test]
fn view_names_seasons_and_marks_the_picked_one() {
    let mut s = open();
    assert!(s.view().loading && s.view().season.is_none() && !s.view().empty);
    s.loaded(1, "show", Ok(seasons()));
    let v = s.view();
    let season = v.season.unwrap();
    assert_eq!(season.label, "Season 1");
    let menu: Vec<_> = season
        .menu
        .iter()
        .map(|m| (m.id.as_str(), m.label.as_str()))
        .collect();
    assert_eq!(
        menu,
        [("season:0", "✓ Season 1"), ("season:1", "    Finale")]
    );
    let nums: Vec<_> = season.episodes.iter().map(|e| e.num.as_str()).collect();
    assert_eq!(nums, ["E1", ""]);
    assert!(s.pick_season("season:1") && !s.pick_season("x") && !s.pick_season("season:z"));
    assert_eq!(s.view().season.unwrap().label, "Finale");
    s.pick_season("season:9");
    assert!(
        s.view().season.is_none(),
        "out-of-range season shows nothing"
    );
}

#[test]
fn empty_means_loaded_without_seasons() {
    let mut s = open();
    s.loaded(1, "show", Ok(Vec::new()));
    assert!(s.view().empty);
}

#[test]
fn episode_rows_follow_the_watched_rule() {
    let mut s = open();
    s.loaded(1, "show", Ok(seasons()));
    s.progress = HashMap::from([(episode_key("a"), 0.4), (episode_key("b"), 0.99)]);
    let eps = s.view().season.unwrap().episodes;
    assert_eq!((eps[0].progress, eps[0].watched), (0.4, false));
    assert_eq!((eps[1].progress, eps[1].watched), (0.0, true));
    assert_eq!(s.episode_at(1), Some(("b".into(), true)));
    assert_eq!(s.episode_at(0), Some(("a".into(), false)));
    assert_eq!(s.episode_at(2), None);
    assert_eq!(s.episode_at(-1), None);
}

#[test]
fn play_command_needs_a_known_episode() {
    let mut s = open();
    s.loaded(1, "show", Ok(seasons()));
    assert!(matches!(
        s.play_command(1, "c"),
        Some(Command::PlayEpisode { .. })
    ));
    assert!(s.play_command(1, "zzz").is_none());
}

#[test]
fn watched_job_mirrors_to_trakt_only_with_an_episode_number() {
    let mut s = open();
    s.loaded(1, "show", Ok(seasons()));
    let with = s.watched_job(1, "a", true);
    let Then::SeriesWatched(Some(cmd)) = with.then else {
        panic!("expected a Trakt command");
    };
    assert!(matches!(
        *cmd,
        Command::TraktHistory {
            season: 1,
            number: 1,
            watched: true,
            ..
        }
    ));
    assert!(matches!(
        s.watched_job(1, "b", true).then,
        Then::SeriesWatched(None)
    ));
    assert!(matches!(
        s.watched_job(1, "zzz", false).then,
        Then::SeriesWatched(None)
    ));
}

#[test]
fn refresh_progress_reports_changes_only() {
    let mut db = Db::open_in_memory().unwrap();
    let p = db.ensure_default_profile().unwrap();
    let mut src = xtream();
    src.url = "http://example.test".into();
    let source = db.add_source(p, &src).unwrap();
    let mut s = SeriesState::open(
        &[Source {
            id: source,
            ..xtream()
        }],
        &StreamRow {
            source_id: source,
            ..row(None)
        },
    )
    .unwrap();
    assert!(!s.refresh_progress(&db, p), "nothing watched yet");
    db.set_watched(p, source, MediaKind::Series, &episode_key("a"), true)
        .unwrap();
    assert!(s.refresh_progress(&db, p));
    assert!(!s.refresh_progress(&db, p));
    let _ = &mut db;
}

use super::*;
use crate::model::{EpisodeRef, Programme};

fn row(media: MediaKind, progress: Option<f32>) -> StreamRow {
    StreamRow {
        id: 1,
        source_id: 5,
        media,
        key: "k".into(),
        name: "bbc one hd".into(),
        num: Some(12),
        logo: None,
        favorite: true,
        hidden: false,
        missing: false,
        progress,
        resume_episode: None,
    }
}

fn nownext() -> NowNext {
    NowNext {
        now: Programme {
            channel: "c".into(),
            start: 1000,
            stop: 2000,
            title: "News".into(),
            descr: None,
        },
        next: None,
    }
}

struct Maps {
    names: HashMap<SourceId, String>,
    badges: HashMap<i64, String>,
    epg: HashMap<i64, NowNext>,
}

fn maps() -> Maps {
    Maps {
        names: HashMap::from([(5, "Prov".to_string())]),
        badges: HashMap::new(),
        epg: HashMap::new(),
    }
}

fn ctx(m: &Maps, show_source: bool) -> RowCtx<'_> {
    RowCtx {
        show_source,
        source_names: &m.names,
        badges: &m.badges,
        epg: &m.epg,
        playing: None,
        now: 1500,
    }
}

#[test]
fn initials_use_the_shared_text_helper() {
    let r = row(MediaKind::Live, None);
    assert_eq!(row_view(&r, &ctx(&maps(), false)).initials, "BO");
}

#[test]
fn watch_marks_bar_only_while_partial() {
    let m = maps();
    let marks = |p| {
        let r = row(MediaKind::Movie, p);
        let v = row_view(&r, &ctx(&m, false));
        (v.progress, v.watched)
    };
    assert_eq!(marks(None), (0.0, false));
    assert_eq!(marks(Some(0.01)), (0.0, false));
    assert_eq!(marks(Some(0.5)), (0.5, false));
    assert_eq!(marks(Some(0.95)), (0.0, true));
}

#[test]
fn airing_progress_wins_for_live_and_hides_watched() {
    let mut m = maps();
    m.epg.insert(1, nownext());
    let live_row = row(MediaKind::Live, Some(0.95));
    let live = row_view(&live_row, &ctx(&m, false));
    assert_eq!((live.progress, live.watched), (0.5, false));
    // a movie with the same id ignores the guide
    let movie_row = row(MediaKind::Movie, Some(0.95));
    let movie = row_view(&movie_row, &ctx(&m, false));
    assert_eq!((movie.progress, movie.watched), (0.0, true));
}

#[test]
fn meta_orders_badge_guide_source_and_channel_number() {
    let mut m = maps();
    let r = row(MediaKind::Live, None);
    assert_eq!(row_view(&r, &ctx(&m, false)).meta, "Channel 12");
    assert_eq!(row_view(&r, &ctx(&m, true)).meta, "Prov · Channel 12");
    m.badges.insert(1, "1080p".into());
    assert_eq!(
        row_view(&r, &ctx(&m, true)).meta,
        "1080p · Prov · Channel 12"
    );
    m.epg.insert(1, nownext());
    let with_guide = row_view(&r, &ctx(&m, true)).meta;
    assert!(with_guide.starts_with("1080p · News · "), "{with_guide}");
    assert!(
        with_guide.ends_with(" · Prov"),
        "no channel number next to a guide line"
    );
    m.badges.insert(1, String::new());
    assert!(row_view(&r, &ctx(&m, false)).meta.starts_with("News · "));
}

#[test]
fn missing_rows_say_so_and_playing_follows_the_id() {
    let m = maps();
    let mut r = row(MediaKind::Live, None);
    r.missing = true;
    let mut c = ctx(&m, true);
    c.playing = Some(1);
    let v = row_view(&r, &c);
    assert_eq!(v.meta, "No longer listed by the provider");
    assert!(v.playing && v.missing && v.favorite);
    c.playing = Some(2);
    assert!(!row_view(&r, &c).playing);
}

#[test]
fn tile_shows_the_resume_label_and_ignores_the_guide() {
    let mut r = row(MediaKind::Series, Some(0.4));
    assert_eq!(tile_view(&r).sub, "");
    r.resume_episode = Some(EpisodeRef {
        id: "e".into(),
        label: "S01E02".into(),
    });
    let t = tile_view(&r);
    assert_eq!((t.sub, t.progress, t.watched), ("S01E02", 0.4, false));
    assert_eq!(t.initials, "BO");
}

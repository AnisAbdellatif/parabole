//! A failed refresh must leave the saved catalog, favorites, guide links and programmes alone.
use super::tests::{m3u_source, worker};
use super::*;
use crate::model::*;

const NOW: i64 = 1_000;

struct Seed {
    w: Worker,
    rx: Receiver<Event>,
    profile: ProfileId,
    source: SourceId,
    guide: GuideId,
    stream: i64,
}

fn seed() -> Seed {
    let mut db = Db::open_in_memory().unwrap();
    let profile = db.ensure_default_profile().unwrap();
    let source = db.add_source(profile, &m3u_source("/x.m3u")).unwrap();
    let stream = ParsedStream {
        media: MediaKind::Live,
        ext_key: "1".into(),
        category_key: Some("c".into()),
        name: "News".into(),
        epg_id: Some("news.tv".into()),
        ..Default::default()
    };
    let data = ParsedPlaylist {
        categories: vec![ParsedCategory {
            media: MediaKind::Live,
            ext_key: "c".into(),
            name: "Cat".into(),
        }],
        streams: vec![stream],
        ..Default::default()
    };
    db.replace_source_data(source, &data).unwrap();
    db.set_favorite(profile, source, MediaKind::Live, "1", true)
        .unwrap();
    let guide = db.add_epg_guide("http://a.test/g.xml", "G").unwrap();
    let channels = [GuideChannel {
        id: "news.tv".into(),
        names: vec!["News".into()],
    }];
    let airing = Programme {
        channel: "news.tv".into(),
        start: 0,
        stop: 2 * NOW,
        title: "Evening news".into(),
        descr: None,
    };
    db.replace_guide(guide, &channels, &[airing], 1).unwrap();
    assert_eq!(super::epg::relink(&mut db).unwrap(), 1);
    let (w, rx) = worker(db);
    let stream = w.db.favorites(profile, MediaKind::Live).unwrap()[0].id;
    Seed {
        w,
        rx,
        profile,
        source,
        guide,
        stream,
    }
}

fn assert_saved(s: &Seed) {
    let db = &s.w.db;
    let rows = db.favorites(s.profile, MediaKind::Live).unwrap();
    assert_eq!((rows.len(), rows[0].name.as_str()), (1, "News"));
    let cats = db
        .categories(s.profile, None, MediaKind::Live, true)
        .unwrap();
    assert_eq!(cats.len(), 1);
    let now = db.epg_now_next(&[s.stream], NOW).unwrap();
    assert_eq!(now[&s.stream].now.title, "Evening news");
    assert_eq!(db.epg_schedule(s.stream, 0, 3 * NOW).unwrap().len(), 1);
}

#[test]
fn failed_playlist_refresh_keeps_the_saved_catalog() {
    let mut s = seed();
    s.w.in_flight.insert(s.source);
    let url_error = "error for url (http://h/get.php?password=secret): timeout";
    s.w.apply_fetched(s.source, Err(url_error.into())).unwrap();
    assert_saved(&s);
    assert!(!s.w.in_flight.contains(&s.source));
    let src = s.w.db.source(s.source).unwrap();
    assert!(src.last_error.is_some() && src.last_refresh.is_none());
    let failed =
        s.rx.try_iter()
            .any(|e| matches!(e, Event::RefreshDone(id, Err(_)) if id == s.source));
    assert!(failed);
}

#[test]
fn failed_guide_refresh_keeps_programmes_and_links_and_reports() {
    let mut s = seed();
    s.w.epg_busy = Some(s.guide);
    s.w.apply_epg(s.guide, Err("HTTP 503".into()));
    assert_saved(&s);
    let guide = s.w.db.epg_guide(s.guide).unwrap();
    assert_eq!(guide.last_error.as_deref(), Some("HTTP 503"));
    let status = s.w.db.epg_channel_status(s.stream, s.source).unwrap();
    assert!(status.linked && status.refresh_failed);
    let reported =
        s.rx.try_iter()
            .any(|e| matches!(e, Event::EpgUpdated(id, Err(_)) if id == s.guide));
    assert!(reported);
}

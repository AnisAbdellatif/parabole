use super::*;
use parabole_core::model::{self, Episode, MediaInfo, Meta, Season, StreamRow};

#[test]
fn refresh_errors_are_scrubbed_and_optional() {
    let ev = Event::RefreshDone(3, Err("GET http://u:p@h/x failed".into()));
    let Some(CoreEvent::RefreshDone { source, error }) = map_data_event(&ev) else {
        panic!("expected RefreshDone");
    };
    assert_eq!(source, 3);
    assert!(!error.unwrap().contains("u:p"));
    assert_eq!(
        map_data_event(&Event::RefreshDone(3, Ok(()))),
        Some(CoreEvent::RefreshDone {
            source: 3,
            error: None
        })
    );
    assert_eq!(map_data_event(&Event::SourceChanged), None);
}

#[test]
fn effects_map_and_ignore_the_rest() {
    let out = map_effects(vec![
        UiEffect::PushStatus,
        UiEffect::ReloadSources,
        UiEffect::RefreshEpg,
        UiEffect::Toast("hi".into()),
        UiEffect::Quit,
    ]);
    assert_eq!(
        out,
        [
            CoreEvent::SourcesChanged,
            CoreEvent::EpgChanged,
            CoreEvent::Toast { text: "hi".into() }
        ]
    );
}

#[test]
fn search_and_details_events_map_and_scrub() {
    let row = StreamRow {
        id: 4,
        source_id: 1,
        media: model::MediaKind::Live,
        key: "k4".into(),
        name: "News".into(),
        num: None,
        logo: Some("file:///bad.png".into()),
        favorite: false,
        hidden: false,
        missing: false,
        progress: None,
        resume_episode: None,
    };
    let Some(CoreEvent::SearchResults { seq, rows }) = map_data_event(&Event::SearchResults {
        seq: 9,
        rows: vec![row],
    }) else {
        panic!("expected SearchResults");
    };
    assert_eq!((seq, rows.len(), &rows[0].logo_url), (9, 1, &None));

    let err_ev = Event::InfoLoaded {
        source: 2,
        media: model::MediaKind::Movie,
        key: "m1".into(),
        result: Err("GET http://u:p@host/vod failed".into()),
    };
    let Some(CoreEvent::InfoLoaded {
        info: None,
        error: Some(err),
        ..
    }) = map_data_event(&err_ev)
    else {
        panic!("expected InfoLoaded err");
    };
    assert!(!err.contains("u:p"));

    let ok_info = Event::InfoLoaded {
        source: 2,
        media: model::MediaKind::Movie,
        key: "m1".into(),
        result: Ok(MediaInfo {
            plot: Some("Plot".into()),
            cover: Some("https://cdn.example.com/c.jpg".into()),
            ..Default::default()
        }),
    };
    let Some(CoreEvent::InfoLoaded {
        info: Some(info),
        error: None,
        ..
    }) = map_data_event(&ok_info)
    else {
        panic!("expected InfoLoaded ok");
    };
    assert_eq!(
        info.poster_url.as_deref(),
        Some("https://cdn.example.com/c.jpg")
    );

    let series_ev = Event::SeriesLoaded {
        source: 2,
        key: "s1".into(),
        result: Ok(vec![Season {
            number: 3,
            name: "Season 3".into(),
            episodes: vec![Episode {
                id: "99".into(),
                title: "Ep".into(),
                episode_num: Some(4),
                container_ext: None,
            }],
        }]),
    };
    let Some(CoreEvent::SeriesLoaded {
        seasons,
        episodes,
        error: None,
        ..
    }) = map_data_event(&series_ev)
    else {
        panic!("expected SeriesLoaded");
    };
    assert_eq!((seasons.len(), episodes.len()), (1, 1));
    assert_eq!((episodes[0].season, episodes[0].number), (3, 4));

    let meta_ev = Event::MetaLoaded {
        source: 2,
        media: model::MediaKind::Movie,
        key: "m1".into(),
        meta: Some(Meta {
            origin: "IMDb".into(),
            title: "Heat".into(),
            ..Default::default()
        }),
    };
    let Some(CoreEvent::MetaLoaded {
        info: Some(info), ..
    }) = map_data_event(&meta_ev)
    else {
        panic!("expected MetaLoaded");
    };
    assert_eq!(info.title, "Heat");
}

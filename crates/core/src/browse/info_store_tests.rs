use super::*;

fn xtream(id: SourceId) -> Source {
    Source {
        id,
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

fn key() -> InfoKey {
    (1, MediaKind::Movie, "k".into())
}

fn info(cover: &str) -> MediaInfo {
    MediaInfo {
        cover: Some(cover.into()),
        plot: Some("plot".into()),
        ..Default::default()
    }
}

#[test]
fn info_is_requested_once_and_only_for_xtream() {
    let mut st = InfoStore::default();
    assert!(st.request(&[], &key()).is_none());
    assert_eq!(st.state(&key()), InfoState::Idle);
    assert!(matches!(
        st.request(&[xtream(1)], &key()),
        Some(Command::LoadInfo { source: 1, .. })
    ));
    assert_eq!(st.state(&key()), InfoState::Loading);
    assert!(st.request(&[xtream(1)], &key()).is_none());
}

#[test]
fn loaded_ok_is_ready_and_stops_requests() {
    let mut st = InfoStore::default();
    st.request(&[xtream(1)], &key());
    assert!(st.loaded(key(), Ok(info("c"))).is_none());
    assert_eq!(st.state(&key()), InfoState::Ready);
    assert!(st.request(&[xtream(1)], &key()).is_none());
    assert!(st.cached(&key()).is_some());
}

#[test]
fn failure_is_failed_until_retry_and_never_loops() {
    let mut st = InfoStore::default();
    st.request(&[xtream(1)], &key());
    let toast = st.loaded(key(), Err("boom".into()));
    assert_eq!(toast.as_deref(), Some("Could not load details: boom"));
    assert_eq!(st.state(&key()), InfoState::Failed);
    assert!(
        st.request(&[xtream(1)], &key()).is_none(),
        "empty cache entry blocks a retry loop"
    );
    st.open_row(&row());
    assert_eq!(st.retry(), Some(key()));
    assert_eq!(st.state(&key()), InfoState::Idle);
    assert!(st.request(&[xtream(1)], &key()).is_some());
    assert_eq!(st.state(&key()), InfoState::Loading);
}

fn row() -> StreamRow {
    StreamRow {
        id: 1,
        source_id: 1,
        media: MediaKind::Movie,
        key: "k".into(),
        name: "Film".into(),
        num: None,
        logo: Some("http://logo".into()),
        favorite: false,
        hidden: false,
        missing: false,
        progress: None,
        resume_episode: None,
    }
}

#[test]
fn online_meta_alone_makes_it_ready_and_a_miss_does_not() {
    let mut st = InfoStore::default();
    assert!(st.request_meta(&key()).is_some());
    assert!(st.request_meta(&key()).is_none());
    assert_eq!(st.state(&key()), InfoState::Loading);
    st.meta_loaded(key(), None);
    assert_eq!(st.state(&key()), InfoState::Idle);
    assert!(st.request_meta(&key()).is_none(), "a miss is remembered");
    let meta = Meta {
        poster: Some("http://p".into()),
        ..Default::default()
    };
    st.meta_loaded(key(), Some(meta));
    assert_eq!(st.state(&key()), InfoState::Ready);
}

#[test]
fn meta_is_only_for_movies_and_series() {
    let mut st = InfoStore::default();
    assert!(st.request_meta(&(1, MediaKind::Live, "k".into())).is_none());
}

#[test]
fn series_page_hides_everything_but_ready() {
    assert_eq!(InfoState::Ready.ready_only(), InfoState::Ready);
    for s in [InfoState::Loading, InfoState::Failed, InfoState::Idle] {
        assert_eq!(s.ready_only(), InfoState::Idle);
    }
}

#[test]
fn poster_precedence_and_shown_check() {
    let mut st = InfoStore::default();
    st.loaded(key(), Ok(info("http://cover")));
    assert_eq!(
        st.view(&key(), Some("http://fb")).poster_url.as_deref(),
        Some("http://cover")
    );
    let meta = Meta {
        poster: Some("http://online".into()),
        ..Default::default()
    };
    st.meta_loaded(key(), Some(meta));
    assert_eq!(
        st.view(&key(), None).poster_url.as_deref(),
        Some("http://online")
    );
    assert!(st.poster_shown("http://cover") && st.poster_shown("http://online"));
    assert!(!st.poster_shown("http://logo"));
    st.open_row(&row());
    assert!(st.poster_shown("http://logo"));
    let other = (2, MediaKind::Movie, "z".into());
    assert_eq!(
        st.view(&other, Some("http://fb")).poster_url.as_deref(),
        Some("http://fb")
    );
    assert!(st.close() && !st.close());
}

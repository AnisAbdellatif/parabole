use super::*;
use crate::error::CoreError;
use parabole_core::model;
use parabole_core::playback::probe::PlayerProbe;
use parabole_core::playback::zap::ZapBuffer;
use parabole_core::player::{TrackInfo, TrackKind};
use std::time::Instant;

#[test]
fn play_request_validates_and_redacts_debug() {
    let bad = PlayRequest {
        url: "file:///etc/passwd".into(),
        ..Default::default()
    };
    assert!(matches!(
        PlayRequestItem::try_from(bad),
        Err(CoreError::Invalid { .. })
    ));

    let req = PlayRequest {
        url: "http://user:secret_pw@host/live/1.ts".into(),
        title: "News\r\nLive".into(),
        headers: model::Headers {
            user_agent: Some("UA".into()),
            referrer: Some("http://ref".into()),
            origin: Some("http://orig".into()),
        },
        media: model::MediaKind::Live,
        start_s: None,
    };
    let item = PlayRequestItem::try_from(req).expect("valid request");
    assert!(item.is_live);
    assert_eq!(item.title, "NewsLive");
    assert_eq!(item.user_agent.as_deref(), Some("UA"));
    assert_eq!(
        item.headers,
        vec![
            Header {
                name: "Referer".into(),
                value: "http://ref".into()
            },
            Header {
                name: "Origin".into(),
                value: "http://orig".into()
            },
        ]
    );
    let debug = format!("{item:?}");
    assert!(!debug.contains("secret_pw"), "{debug}");
    assert!(debug.contains("<redacted>"), "{debug}");
}

#[test]
fn probe_and_tracks_round_trip() {
    let probe = PlayerProbe {
        tracks: vec![TrackInfo {
            id: 2,
            kind: TrackKind::Audio,
            title: Some("Stereo".into()),
            lang: Some("eng".into()),
            selected: true,
        }],
        time_pos: Some(12.5),
        video_codec: Some("h264".into()),
        width: Some(1920),
        height: Some(1080),
        fps: Some(50.0),
        video_bitrate: Some(4_500_000.0),
        channels: Some(2),
        buffer_s: Some(1.5),
    };
    let item = ProbeItem::from(probe.clone());
    let back = PlayerProbe::from(item);
    assert_eq!(back, probe);
}

#[test]
fn zap_view_from_buffer() {
    let mut buf = ZapBuffer::default();
    buf.push('4', Instant::now());
    buf.push('2', Instant::now());
    assert_eq!(
        ZapView::from_buffer(&buf, Some("BBC Two".into())),
        ZapView {
            digits: "42".into(),
            title: Some("BBC Two".into()),
        }
    );
}

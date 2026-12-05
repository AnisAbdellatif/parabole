//! Records the measured quality of live streams played in the embedded player.
use super::probe::PlayerProbe;
use super::session::{STABLE_AFTER_S, Session};
use crate::db::writer::Writer;
use crate::model::{MediaKind, Quality};
use crate::worker::Track;

fn live_track(s: &Session) -> Option<&Track> {
    s.track.as_ref().filter(|t| t.media == MediaKind::Live)
}

/// Notes startup time, then saves one measurement once playback is stable.
pub fn on_tick(writer: &Writer, p: &PlayerProbe, s: &mut Session) {
    if p.time_pos.is_none() {
        return;
    }
    let elapsed_ms = s.opened_at.elapsed().as_millis() as i64;
    let startup_ms = *s.startup_ms.get_or_insert(elapsed_ms);
    // Live time_pos can start at the stream's own timestamp, so count wall time since the first frame.
    let stable = (elapsed_ms - startup_ms) as f64 > STABLE_AFTER_S * 1000.0;
    if !s.is_live() || !stable || s.quality_saved {
        return;
    }
    if p.height.is_none() {
        return;
    }
    s.quality_saved = true;
    let Some(track) = live_track(s) else {
        return;
    };
    let q = Quality {
        width: p.width,
        height: p.height,
        fps: p.fps,
        video_codec: p.video_codec.clone(),
        bitrate: p.video_bitrate,
        startup_ms: s.startup_ms,
        fails: 0,
    };
    // Like track_memory: a failed write only loses a hint, never worth a toast.
    let (source, key) = (track.source, track.key.clone());
    writer.run(move |db| {
        let _ = db.save_quality(source, &key, &q);
    });
}

pub fn on_give_up(writer: &Writer, s: &Session) {
    if let Some(track) = live_track(s) {
        let (source, key) = (track.source, track.key.clone());
        writer.run(move |db| {
            let _ = db.record_failure(source, &key);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PlayRequest;
    use crate::worker::EmbedPlay;
    use std::time::{Duration, Instant};

    fn session(playing_for: Duration) -> Session {
        let mut s = Session::new(EmbedPlay {
            req: PlayRequest {
                url: "http://x/1".into(),
                title: "t".into(),
                headers: Default::default(),
                media: MediaKind::Live,
                start_s: None,
            },
            track: Some(Track {
                profile: 1,
                source: 2,
                media: MediaKind::Live,
                key: "k".into(),
            }),
            stream_id: None,
            series: None,
        });
        s.opened_at = Instant::now() - playing_for;
        s.startup_ms = Some(0);
        s
    }

    fn probe(time_pos: Option<f64>, height: Option<i64>) -> PlayerProbe {
        PlayerProbe {
            time_pos,
            height,
            ..Default::default()
        }
    }

    fn writer(tag: &str) -> Writer {
        let path = std::env::temp_dir().join(format!("quality-{tag}-{}.db", std::process::id()));
        Writer::spawn(&path).unwrap()
    }

    #[test]
    fn saves_once_playback_is_stable_and_measured() {
        let (w, mut s) = (writer("saves"), session(Duration::from_secs(11)));
        on_tick(&w, &probe(Some(1.0), None), &mut s);
        assert!(!s.quality_saved, "height unknown");
        on_tick(&w, &probe(Some(1.0), Some(720)), &mut s);
        assert!(s.quality_saved);
    }

    #[test]
    fn waits_for_stability_and_a_position() {
        let w = writer("waits");
        let mut s = session(Duration::from_secs(1));
        on_tick(&w, &probe(Some(1.0), Some(720)), &mut s);
        assert!(!s.quality_saved, "not stable yet");
        let mut s = session(Duration::from_secs(11));
        s.startup_ms = None;
        on_tick(&w, &probe(None, Some(720)), &mut s);
        assert!(!s.quality_saved && s.startup_ms.is_none(), "no position");
    }
}

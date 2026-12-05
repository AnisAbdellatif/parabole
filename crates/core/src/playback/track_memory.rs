//! Remembers the audio/subtitle language picked for a stream and restores it on the next load.
use super::probe::PlayerProbe;
use super::session::Session;
use crate::db::Db;
use crate::db::track_prefs::LangKind;
use crate::db::writer::Writer;
use crate::player::{TrackInfo, TrackKind};
use crate::worker::Track;
use std::time::{Duration, Instant};

/// mpv needs a moment to reflect our own track selection; changes seen before then are not the user's.
const SETTLE: Duration = Duration::from_millis(1500);
const OFF: &str = "off";

#[derive(Default)]
pub struct TrackMemory {
    applied: bool,
    settle_until: Option<Instant>,
    armed: bool,
    audio: Option<i64>,
    sub: Option<i64>,
}

/// What the player should select; outer `None` = leave as is, inner `None` = turn the track type off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrackChoice {
    pub audio: Option<Option<i64>>,
    pub sub: Option<Option<i64>>,
}

/// Which track to select to honour `pref`: None = leave as is, Some(None) = subtitles off.
fn choose(tracks: &[TrackInfo], kind: TrackKind, pref: Option<&str>) -> Option<Option<i64>> {
    let pref = pref?;
    let of_kind = || tracks.iter().filter(|t| t.kind == kind);
    if pref == OFF {
        return of_kind().any(|t| t.selected).then_some(None);
    }
    let wanted = of_kind().find(|t| {
        t.lang
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case(pref))
    })?;
    (!wanted.selected).then_some(Some(wanted.id))
}

fn selected(tracks: &[TrackInfo], kind: TrackKind) -> Option<&TrackInfo> {
    tracks.iter().find(|t| t.kind == kind && t.selected)
}

/// Returns when to call again (a settle timer is pending), if at all, and the selection the player must apply.
pub fn tick(
    db: &Db,
    writer: &Writer,
    probe: &PlayerProbe,
    s: &mut Session,
) -> (Option<Duration>, Option<TrackChoice>) {
    let tracks = &probe.tracks;
    if tracks.is_empty() {
        s.memory = TrackMemory::default();
        return (None, None);
    }
    let Some(track) = s.track.clone() else {
        return (None, None);
    };
    let m = &mut s.memory;
    if !m.applied {
        let langs = db
            .track_langs(track.profile, track.source, track.media, &track.key)
            .unwrap_or_default();
        let choice = TrackChoice {
            audio: choose(tracks, TrackKind::Audio, langs.audio.as_deref()),
            sub: choose(tracks, TrackKind::Sub, langs.sub.as_deref()),
        };
        m.applied = true;
        m.settle_until = Some(Instant::now() + SETTLE);
        let again = Some(SETTLE + Duration::from_millis(100));
        return (again, (choice != TrackChoice::default()).then_some(choice));
    }
    if !m.armed {
        if m.settle_until.is_some_and(|t| Instant::now() < t) {
            return (None, None);
        }
        m.audio = selected(tracks, TrackKind::Audio).map(|t| t.id);
        m.sub = selected(tracks, TrackKind::Sub).map(|t| t.id);
        m.armed = true;
        return (None, None);
    }
    let audio = selected(tracks, TrackKind::Audio);
    if audio.map(|t| t.id) != m.audio {
        m.audio = audio.map(|t| t.id);
        if let Some(lang) = audio.and_then(|t| t.lang.as_deref()) {
            save_lang(writer, &track, LangKind::Audio, lang);
        }
    }
    let sub = selected(tracks, TrackKind::Sub);
    if sub.map(|t| t.id) != m.sub {
        m.sub = sub.map(|t| t.id);
        let lang = match sub {
            None => Some(OFF),
            Some(t) => t.lang.as_deref(),
        };
        if let Some(lang) = lang {
            save_lang(writer, &track, LangKind::Sub, lang);
        }
    }
    (None, None)
}

fn save_lang(writer: &Writer, track: &Track, kind: LangKind, lang: &str) {
    let (track, lang) = (track.clone(), lang.to_owned());
    writer.run(move |db| {
        let _ = db.set_track_lang(
            track.profile,
            track.source,
            track.media,
            &track.key,
            kind,
            &lang,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::model::{MediaKind, PlayRequest, Source, SourceKind};
    use crate::worker::EmbedPlay;

    fn session(profile: i64, source: i64) -> Session {
        Session::new(EmbedPlay {
            req: PlayRequest {
                url: "http://x/1".into(),
                title: "t".into(),
                headers: Default::default(),
                media: MediaKind::Live,
                start_s: None,
            },
            track: Some(Track {
                profile,
                source,
                media: MediaKind::Live,
                key: "k".into(),
            }),
            stream_id: None,
            series: None,
        })
    }

    fn probe(tracks: Vec<TrackInfo>) -> PlayerProbe {
        PlayerProbe {
            tracks,
            ..Default::default()
        }
    }

    /// A stream session whose remembered audio language is `lang`.
    fn fixture(lang: &str, tag: &str) -> (Db, Writer, Session) {
        let path =
            std::env::temp_dir().join(format!("track-memory-{tag}-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path).unwrap();
        let p = db.ensure_default_profile().unwrap();
        let src = Source {
            id: 0,
            name: "A".into(),
            kind: SourceKind::M3uUrl,
            url: "http://example.test/list.m3u".into(),
            mirrors: vec![],
            username: None,
            password: None,
            user_agent: None,
            output_format: None,
            last_refresh: None,
            last_error: None,
        };
        let src = db.add_source(p, &src).unwrap();
        db.set_track_lang(p, src, MediaKind::Live, "k", LangKind::Audio, lang)
            .unwrap();
        (db, Writer::spawn(&path).unwrap(), session(p, src))
    }

    #[test]
    fn preferred_language_is_applied_once_after_load() {
        let (db, w, mut s) = fixture("fra", "apply");
        let p = probe(vec![
            t(1, TrackKind::Audio, "eng", true),
            t(2, TrackKind::Audio, "fra", false),
        ]);
        let (again, choice) = tick(&db, &w, &p, &mut s);
        assert_eq!(again, Some(SETTLE + Duration::from_millis(100)));
        assert_eq!(
            choice,
            Some(TrackChoice {
                audio: Some(Some(2)),
                sub: None
            })
        );
        assert_eq!(tick(&db, &w, &p, &mut s), (None, None), "still settling");
        s.memory.settle_until = Some(Instant::now() - Duration::from_secs(1));
        assert_eq!(tick(&db, &w, &p, &mut s), (None, None), "arms, no choice");
        assert_eq!(tick(&db, &w, &p, &mut s), (None, None), "never re-applied");
    }

    #[test]
    fn nothing_to_apply_when_already_correct() {
        let (db, w, mut s) = fixture("eng", "noop");
        let p = probe(vec![
            t(1, TrackKind::Audio, "eng", true),
            t(2, TrackKind::Audio, "fra", false),
        ]);
        let (again, choice) = tick(&db, &w, &p, &mut s);
        assert!(again.is_some());
        assert_eq!(choice, None);
    }

    #[test]
    fn no_tracks_resets_and_does_nothing() {
        let (db, w, mut s) = fixture("fra", "empty");
        s.memory.applied = true;
        assert_eq!(tick(&db, &w, &probe(vec![]), &mut s), (None, None));
        assert!(!s.memory.applied);
    }

    fn t(id: i64, kind: TrackKind, lang: &str, selected: bool) -> TrackInfo {
        TrackInfo {
            id,
            kind,
            title: None,
            lang: Some(lang.into()),
            selected,
        }
    }

    #[test]
    fn matches_language_case_insensitively() {
        let tracks = [
            t(1, TrackKind::Audio, "eng", true),
            t(2, TrackKind::Audio, "fra", false),
        ];
        let pick = |pref| choose(&tracks, TrackKind::Audio, pref);
        assert_eq!(pick(Some("FRA")), Some(Some(2)));
        assert_eq!(pick(Some("eng")), None);
        assert_eq!(pick(Some("deu")), None);
        assert_eq!(pick(None), None);
    }

    #[test]
    fn off_only_acts_when_a_subtitle_is_on() {
        let on = [t(3, TrackKind::Sub, "eng", true)];
        let off = [t(3, TrackKind::Sub, "eng", false)];
        assert_eq!(choose(&on, TrackKind::Sub, Some("off")), Some(None));
        assert_eq!(choose(&off, TrackKind::Sub, Some("off")), None);
        assert_eq!(choose(&off, TrackKind::Sub, Some("eng")), Some(Some(3)));
    }
}

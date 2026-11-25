//! The banner above a poster grid: what it says about the focused row.
use crate::db::progress::{Watch, classify};
use crate::model::{MediaInfo, MediaKind, StreamRow};

pub struct HeroView<'a> {
    /// Provider backdrop, else its cover, else the row's logo.
    pub backdrop_url: Option<&'a str>,
    pub meta: String,
    pub plot: String,
    /// Button label: "Play", "Resume 1:12:00", "Episodes", "Resume S01E02 – title".
    pub action: String,
}

/// Live rows have no hero.
pub fn shows_hero(row: &StreamRow) -> bool {
    row.media != MediaKind::Live
}

/// "02:00:00" -> 7200; None unless it is clock-style (at least minutes:seconds).
fn parse_secs(s: &str) -> Option<u64> {
    let mut parts = s.trim().split(':');
    let (mut total, mut n) = (0u64, 0);
    for p in parts.by_ref() {
        total = total * 60 + p.trim().parse::<u64>().ok()?;
        n += 1;
    }
    (n >= 2).then_some(total)
}

fn fmt_hms(secs: u64) -> String {
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

fn meta(info: &MediaInfo) -> String {
    let year = info
        .release_date
        .as_deref()
        .and_then(|d| d.get(..4))
        .filter(|y| y.chars().all(|c| c.is_ascii_digit()));
    [year, info.duration.as_deref(), info.rating.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn action(row: &StreamRow, info: Option<&MediaInfo>) -> String {
    if row.media == MediaKind::Series {
        return row
            .resume_episode
            .as_ref()
            .map_or("Episodes".into(), |e| format!("Resume {}", e.label));
    }
    if classify(row.progress) != Watch::Partial {
        return "Play".into();
    }
    let at = info
        .and_then(|i| i.duration.as_deref())
        .and_then(parse_secs)
        .zip(row.progress)
        .map(|(d, f)| fmt_hms((d as f64 * f64::from(f)) as u64));
    at.map_or("Resume".into(), |t| format!("Resume {t}"))
}

/// None for rows without a hero. `info` is the provider's details if already fetched.
pub fn hero_view<'a>(row: &'a StreamRow, info: Option<&'a MediaInfo>) -> Option<HeroView<'a>> {
    if !shows_hero(row) {
        return None;
    }
    Some(HeroView {
        backdrop_url: info
            .and_then(|i| i.backdrop.as_deref().or(i.cover.as_deref()))
            .or(row.logo.as_deref()),
        meta: info.map(meta).unwrap_or_default(),
        plot: info.and_then(|i| i.plot.clone()).unwrap_or_default(),
        action: action(row, info),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EpisodeRef;

    fn row(media: MediaKind, progress: Option<f32>) -> StreamRow {
        StreamRow {
            id: 1,
            source_id: 1,
            media,
            key: "k".into(),
            name: "n".into(),
            num: None,
            logo: Some("http://logo".into()),
            favorite: false,
            hidden: false,
            missing: false,
            progress,
            resume_episode: None,
        }
    }

    fn info(duration: &str) -> MediaInfo {
        MediaInfo {
            duration: Some(duration.into()),
            ..Default::default()
        }
    }

    #[test]
    fn resume_time_formats_from_duration_and_fraction() {
        assert_eq!(parse_secs("02:00:00"), Some(7200));
        assert_eq!(parse_secs("45:10"), Some(2710));
        assert_eq!(parse_secs("108 min"), None);
        assert_eq!(parse_secs("90"), None);
        assert_eq!(fmt_hms((7200.0 * 0.6) as u64), "1:12:00");
    }

    #[test]
    fn meta_joins_year_duration_rating() {
        let i = MediaInfo {
            release_date: Some("1999-03-31".into()),
            duration: Some("02:16:00".into()),
            rating: Some("8.7".into()),
            ..Default::default()
        };
        assert_eq!(meta(&i), "1999 · 02:16:00 · 8.7");
        assert_eq!(meta(&MediaInfo::default()), "");
        let junk = MediaInfo {
            release_date: Some("n/a".into()),
            ..Default::default()
        };
        assert_eq!(meta(&junk), "");
    }

    #[test]
    fn action_by_media_and_progress() {
        let partial = row(MediaKind::Movie, Some(0.6));
        assert_eq!(action(&partial, Some(&info("02:00:00"))), "Resume 1:12:00");
        assert_eq!(action(&partial, None), "Resume");
        assert_eq!(action(&partial, Some(&info("108 min"))), "Resume");
        assert_eq!(action(&row(MediaKind::Movie, None), None), "Play");
        assert_eq!(action(&row(MediaKind::Movie, Some(0.99)), None), "Play");
        let mut series = row(MediaKind::Series, None);
        assert_eq!(action(&series, None), "Episodes");
        series.resume_episode = Some(EpisodeRef {
            id: "e".into(),
            label: "S01E02 – x".into(),
        });
        assert_eq!(action(&series, None), "Resume S01E02 – x");
    }

    #[test]
    fn backdrop_prefers_backdrop_then_cover_then_logo_and_live_has_none() {
        let r = row(MediaKind::Movie, None);
        let mut i = MediaInfo {
            cover: Some("http://cover".into()),
            ..Default::default()
        };
        assert_eq!(
            hero_view(&r, Some(&i)).unwrap().backdrop_url,
            Some("http://cover")
        );
        i.backdrop = Some("http://back".into());
        assert_eq!(
            hero_view(&r, Some(&i)).unwrap().backdrop_url,
            Some("http://back")
        );
        assert_eq!(
            hero_view(&r, None).unwrap().backdrop_url,
            Some("http://logo")
        );
        assert!(hero_view(&row(MediaKind::Live, None), None).is_none());
        assert!(!shows_hero(&row(MediaKind::Live, None)));
    }
}

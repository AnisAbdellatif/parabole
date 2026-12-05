use super::http_url;
use parabole_core::model::{Episode, MediaInfo, Meta, Season};

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct SeasonItem {
    pub number: i64,
    pub episodes: i64,
}

impl From<&Season> for SeasonItem {
    fn from(s: &Season) -> Self {
        Self {
            number: s.number,
            episodes: s.episodes.len() as i64,
        }
    }
}

impl From<Season> for SeasonItem {
    fn from(s: Season) -> Self {
        Self::from(&s)
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct EpisodeItem {
    pub id: String,
    pub season: i64,
    pub number: i64,
    pub title: String,
    pub progress: Option<f32>,
    pub watched: bool,
}

impl EpisodeItem {
    pub fn from_episode(ep: Episode, season: i64, progress: Option<f32>, watched: bool) -> Self {
        Self {
            id: ep.id,
            season,
            number: ep.episode_num.unwrap_or(0),
            title: ep.title,
            progress: progress.filter(|p| !p.is_nan()).map(|p| p.clamp(0.0, 1.0)),
            watched,
        }
    }
}

impl From<Episode> for EpisodeItem {
    fn from(ep: Episode) -> Self {
        Self::from_episode(ep, 0, None, false)
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct InfoItem {
    pub title: String,
    pub plot: Option<String>,
    pub year: Option<String>,
    pub rating: Option<f32>,
    pub genres: Vec<String>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub cast: Vec<String>,
}

fn split_csv(raw: Option<&str>) -> Vec<String> {
    raw.map(|s| {
        s.split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default()
}

impl InfoItem {
    pub fn from_provider(info: &MediaInfo) -> Self {
        Self::from_core(String::new(), Some(info), None)
    }

    pub fn from_meta(meta: &Meta) -> Self {
        Self::from_core(meta.title.clone(), None, Some(meta))
    }

    pub fn from_core(
        fallback_title: String,
        provider: Option<&MediaInfo>,
        meta: Option<&Meta>,
    ) -> Self {
        let title = meta
            .map(|m| m.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or(fallback_title);
        let plot = meta
            .and_then(|m| m.plot.clone())
            .or_else(|| provider.and_then(|i| i.plot.clone()));
        let year = provider
            .and_then(|i| i.release_date.clone())
            .or_else(|| meta.and_then(|m| m.year.map(|y| y.to_string())));
        let rating = meta
            .and_then(|m| m.rating)
            .or_else(|| provider.and_then(|i| i.rating.as_deref()?.trim().parse::<f32>().ok()));
        let genres = meta
            .filter(|m| !m.genres.is_empty())
            .map(|m| m.genres.clone())
            .unwrap_or_else(|| split_csv(provider.and_then(|i| i.genre.as_deref())));
        let poster_url = meta
            .and_then(|m| m.poster.as_deref())
            .or_else(|| provider.and_then(|i| i.cover.as_deref()))
            .and_then(http_url);
        let backdrop_url = provider
            .and_then(|i| i.backdrop.as_deref())
            .and_then(http_url);
        let cast = meta
            .filter(|m| !m.cast.is_empty())
            .map(|m| m.cast.clone())
            .unwrap_or_else(|| split_csv(provider.and_then(|i| i.cast.as_deref())));
        Self {
            title,
            plot,
            year,
            rating,
            genres,
            poster_url,
            backdrop_url,
            cast,
        }
    }
}

impl From<MediaInfo> for InfoItem {
    fn from(info: MediaInfo) -> Self {
        Self::from_provider(&info)
    }
}

impl From<Meta> for InfoItem {
    fn from(meta: Meta) -> Self {
        Self::from_meta(&meta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_and_episode_convert() {
        let ep = Episode {
            id: "101".into(),
            title: "Pilot".into(),
            episode_num: Some(1),
            container_ext: Some("mkv".into()),
        };
        let season = Season {
            number: 2,
            name: "Season 2".into(),
            episodes: vec![ep.clone()],
        };
        assert_eq!(
            SeasonItem::from(&season),
            SeasonItem {
                number: 2,
                episodes: 1
            }
        );
        let item = EpisodeItem::from_episode(ep, 2, Some(0.5), false);
        assert_eq!(item.id, "101");
        assert_eq!(item.season, 2);
        assert_eq!(item.number, 1);
        assert_eq!(item.progress, Some(0.5));
        assert!(!item.watched);
    }

    #[test]
    fn info_merges_meta_and_provider_and_filters_urls() {
        let provider = MediaInfo {
            plot: Some("Provider plot".into()),
            cast: Some("Alice, Bob".into()),
            genre: Some("Action, Drama".into()),
            release_date: Some("2020-05-01".into()),
            rating: Some("7.5".into()),
            cover: Some("file:///cover.jpg".into()),
            backdrop: Some("https://cdn.example.com/bg.jpg".into()),
            ..Default::default()
        };
        let meta = Meta {
            origin: "IMDb".into(),
            title: "Show".into(),
            year: Some(2020),
            rating: Some(8.4),
            plot: Some("Online plot".into()),
            poster: Some("https://cdn.example.com/poster.jpg".into()),
            genres: vec!["Sci-Fi".into()],
            cast: vec!["Carol".into()],
            ..Default::default()
        };
        let merged = InfoItem::from_core("Fallback".into(), Some(&provider), Some(&meta));
        assert_eq!(merged.title, "Show");
        assert_eq!(merged.plot.as_deref(), Some("Online plot"));
        assert_eq!(merged.year.as_deref(), Some("2020-05-01"));
        assert_eq!(merged.rating, Some(8.4));
        assert_eq!(merged.genres, vec!["Sci-Fi"]);
        assert_eq!(
            merged.poster_url.as_deref(),
            Some("https://cdn.example.com/poster.jpg")
        );
        assert_eq!(
            merged.backdrop_url.as_deref(),
            Some("https://cdn.example.com/bg.jpg")
        );
        assert_eq!(merged.cast, vec!["Carol"]);

        let provider_only = InfoItem::from(provider);
        assert_eq!(provider_only.poster_url, None);
        assert_eq!(provider_only.genres, vec!["Action", "Drama"]);
        assert_eq!(provider_only.cast, vec!["Alice", "Bob"]);
        assert_eq!(provider_only.rating, Some(7.5));
    }

    #[test]
    fn info_from_meta_only_filters_urls() {
        let meta = Meta {
            origin: "IMDb".into(),
            title: "Arrival".into(),
            year: Some(2016),
            rating: Some(7.9),
            plot: Some("First contact.".into()),
            poster: Some("javascript:alert(1)".into()),
            genres: vec!["Drama".into(), "Sci-Fi".into()],
            cast: vec!["Amy Adams".into()],
            ..Default::default()
        };
        let item = InfoItem::from_meta(&meta);
        assert_eq!(item.title, "Arrival");
        assert_eq!(item.year.as_deref(), Some("2016"));
        assert_eq!(item.rating, Some(7.9));
        assert_eq!(item.plot.as_deref(), Some("First contact."));
        assert_eq!(item.poster_url, None);
        assert_eq!(item.backdrop_url, None);
        assert_eq!(item.genres, vec!["Drama", "Sci-Fi"]);
        assert_eq!(item.cast, vec!["Amy Adams"]);
    }
}

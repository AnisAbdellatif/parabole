use super::{MediaKind, http_url};
use parabole_core::model::StreamRow;

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct StreamItem {
    pub id: i64,
    pub source: i64,
    pub media: MediaKind,
    pub name: String,
    pub logo_url: Option<String>,
    pub favorite: bool,
    pub progress: Option<f32>,
    pub now: Option<String>,
    pub next: Option<String>,
}

impl StreamItem {
    pub fn from_row(row: StreamRow, now: Option<String>, next: Option<String>) -> Self {
        Self {
            id: row.id,
            source: row.source_id,
            media: row.media.into(),
            name: row.name,
            logo_url: row.logo.as_deref().and_then(http_url),
            favorite: row.favorite,
            progress: row
                .progress
                .filter(|p| !p.is_nan())
                .map(|p| p.clamp(0.0, 1.0)),
            now,
            next,
        }
    }
}

impl From<StreamRow> for StreamItem {
    fn from(row: StreamRow) -> Self {
        Self::from_row(row, None, None)
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct StreamPage {
    pub rows: Vec<StreamItem>,
    pub total: i64,
    pub offset: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use parabole_core::model;

    fn sample_row(logo: Option<&str>, progress: Option<f32>) -> StreamRow {
        StreamRow {
            id: 10,
            source_id: 2,
            media: model::MediaKind::Movie,
            key: "k10".into(),
            name: "Film".into(),
            num: Some(1),
            logo: logo.map(Into::into),
            favorite: true,
            hidden: false,
            missing: false,
            progress,
            resume_episode: None,
        }
    }

    #[test]
    fn logo_url_filters_non_http_and_progress_clamps() {
        let js = StreamItem::from(sample_row(Some("javascript:alert(1)"), Some(-0.2)));
        assert_eq!(js.logo_url, None);
        assert_eq!(js.progress, Some(0.0));

        let file = StreamItem::from(sample_row(Some("file:///etc/passwd"), Some(1.8)));
        assert_eq!(file.logo_url, None);
        assert_eq!(file.progress, Some(1.0));

        let https = StreamItem::from_row(
            sample_row(Some("https://cdn.example.com/logo.png"), Some(0.45)),
            Some("Now".into()),
            Some("Next".into()),
        );
        assert_eq!(
            https.logo_url.as_deref(),
            Some("https://cdn.example.com/logo.png")
        );
        assert_eq!(https.progress, Some(0.45));
        assert_eq!(https.now.as_deref(), Some("Now"));
        assert_eq!(https.next.as_deref(), Some("Next"));
    }
}

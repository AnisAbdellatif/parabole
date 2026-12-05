use crate::error::{CoreError, scrub};
use parabole_core::epg::format::now_secs;
use parabole_core::model::{Source, SourceKind};
use parabole_core::text::refreshed_ago;
use std::fmt;

#[derive(uniffi::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKindItem {
    Xtream,
    M3uUrl,
    M3uFile,
}

impl From<SourceKind> for SourceKindItem {
    fn from(k: SourceKind) -> Self {
        match k {
            SourceKind::Xtream => Self::Xtream,
            SourceKind::M3uUrl => Self::M3uUrl,
            SourceKind::M3uFile => Self::M3uFile,
        }
    }
}

impl From<SourceKindItem> for SourceKind {
    fn from(k: SourceKindItem) -> Self {
        match k {
            SourceKindItem::Xtream => Self::Xtream,
            SourceKindItem::M3uUrl => Self::M3uUrl,
            SourceKindItem::M3uFile => Self::M3uFile,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct SourceItem {
    pub id: i64,
    pub name: String,
    pub kind: SourceKindItem,
    pub account_line: Option<String>,
    pub refreshed_ago: Option<String>,
    pub refreshing: bool,
    pub error: Option<String>,
}

impl SourceItem {
    /// Builds a UI-safe source summary; never copies URLs or credentials.
    pub fn from_source(
        source: &Source,
        account_line: Option<String>,
        refreshing: bool,
        now: i64,
    ) -> Self {
        Self {
            id: source.id,
            name: source.name.clone(),
            kind: source.kind.into(),
            account_line,
            refreshed_ago: source.last_refresh.map(|t| refreshed_ago(t, now)),
            refreshing,
            error: source.last_error.as_deref().map(scrub),
        }
    }
}

impl From<&Source> for SourceItem {
    fn from(source: &Source) -> Self {
        Self::from_source(source, None, false, now_secs())
    }
}

impl From<Source> for SourceItem {
    fn from(source: Source) -> Self {
        Self::from(&source)
    }
}

/// Write-only input for creating or updating a source.
/// An empty `password` on update means keep the stored one.
#[derive(uniffi::Record, Clone, PartialEq, Eq)]
pub struct SourceDraft {
    pub name: String,
    pub kind: SourceKindItem,
    pub url: String,
    pub username: String,
    pub password: String,
    pub epg_url: Option<String>,
}

impl fmt::Debug for SourceDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceDraft")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("url", &"<redacted>")
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .field("epg_url", &self.epg_url.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

fn validate_http(raw: &str, label: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).map_err(|_| CoreError::Invalid {
        detail: format!("{label} is not a valid URL"),
    })?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(CoreError::Invalid {
            detail: format!("{label} must use http or https"),
        });
    }
    Ok(trimmed.to_string())
}

fn validate_file_path(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Invalid {
            detail: "playlist path is required".into(),
        });
    }
    if trimmed.contains("://") {
        let parsed = url::Url::parse(trimmed).map_err(|_| CoreError::Invalid {
            detail: "invalid playlist file URL".into(),
        })?;
        if parsed.scheme() != "file" {
            return Err(CoreError::Invalid {
                detail: "playlist file must be a local path".into(),
            });
        }
        return parsed
            .to_file_path()
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|()| CoreError::Invalid {
                detail: "invalid playlist file path".into(),
            });
    }
    Ok(trimmed.to_string())
}

impl SourceDraft {
    /// Validates fields and converts to a core `Source` (without persisting `epg_url`).
    pub fn into_core(self, id: Option<i64>) -> Result<Source, CoreError> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err(CoreError::Invalid {
                detail: "source name is required".into(),
            });
        }
        let url = match self.kind {
            SourceKindItem::Xtream | SourceKindItem::M3uUrl => {
                validate_http(&self.url, "source URL")?
            }
            SourceKindItem::M3uFile => validate_file_path(&self.url)?,
        };
        if let Some(epg) = self.epg_url.as_deref().map(str::trim)
            && !epg.is_empty()
        {
            validate_http(epg, "EPG URL")?;
        }
        let (username, password) = if self.kind == SourceKindItem::Xtream {
            let u = self.username.trim().to_string();
            (
                (!u.is_empty()).then_some(u),
                (!self.password.is_empty()).then_some(self.password),
            )
        } else {
            (None, None)
        };
        Ok(Source {
            id: id.unwrap_or_default(),
            name,
            kind: self.kind.into(),
            url,
            mirrors: Vec::new(),
            username,
            password,
            user_agent: None,
            output_format: None,
            last_refresh: None,
            last_error: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_kind_round_trips() {
        for k in [
            SourceKindItem::Xtream,
            SourceKindItem::M3uUrl,
            SourceKindItem::M3uFile,
        ] {
            let core: SourceKind = k.into();
            assert_eq!(SourceKindItem::from(core), k);
        }
    }

    #[test]
    fn source_item_never_contains_url_or_credentials() {
        let src = Source {
            id: 9,
            name: "Provider".into(),
            kind: SourceKind::Xtream,
            url: "http://secret-host.example:8080".into(),
            mirrors: vec!["http://mirror-secret.example".into()],
            username: Some("distinctive_user_123".into()),
            password: Some("distinctive_pass_456".into()),
            user_agent: Some("UA".into()),
            output_format: None,
            last_refresh: Some(1_000),
            last_error: Some("GET http://distinctive_user_123:distinctive_pass_456@secret-host.example:8080/get.php failed".into()),
        };
        let item = SourceItem::from_source(&src, Some("Active".into()), true, 1_120);
        let dumped = format!("{item:?}");
        assert!(!dumped.contains("secret-host.example"), "{dumped}");
        assert!(!dumped.contains("mirror-secret"), "{dumped}");
        assert!(!dumped.contains("distinctive_user_123"), "{dumped}");
        assert!(!dumped.contains("distinctive_pass_456"), "{dumped}");
        assert_eq!(item.refreshed_ago.as_deref(), Some("refreshed 2 min ago"));
        assert!(item.error.as_deref().unwrap().contains("<url>"));
    }

    #[test]
    fn draft_validates_name_and_url() {
        let bad_name = SourceDraft {
            name: "   ".into(),
            kind: SourceKindItem::M3uUrl,
            url: "https://example.com/list.m3u".into(),
            username: String::new(),
            password: String::new(),
            epg_url: None,
        };
        assert!(matches!(
            bad_name.into_core(None),
            Err(CoreError::Invalid { .. })
        ));

        let bad_scheme = SourceDraft {
            name: "Test".into(),
            kind: SourceKindItem::M3uUrl,
            url: "ftp://example.com/list.m3u".into(),
            username: String::new(),
            password: String::new(),
            epg_url: None,
        };
        assert!(matches!(
            bad_scheme.into_core(None),
            Err(CoreError::Invalid { .. })
        ));

        let ok = SourceDraft {
            name: "My IPTV".into(),
            kind: SourceKindItem::Xtream,
            url: "https://tv.example.com:8443".into(),
            username: "u".into(),
            password: "p".into(),
            epg_url: Some("https://tv.example.com/epg.xml".into()),
        }
        .into_core(Some(5))
        .expect("valid draft");
        assert_eq!(ok.id, 5);
        assert_eq!(ok.kind, SourceKind::Xtream);
        assert_eq!(ok.username.as_deref(), Some("u"));
        assert_eq!(ok.password.as_deref(), Some("p"));
    }
}

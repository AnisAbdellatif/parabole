//! Splits a pasted playlist/Xtream link into form fields (no network, no state).
use crate::types::SourceKindItem;
use parabole_core::sources::form::detect_paste as detect;

/// Holds credentials: deliberately no `Debug`.
#[derive(uniffi::Record, Clone, PartialEq, Eq)]
pub struct PasteGuess {
    /// Human line such as "Detected: M3U playlist URL"; contains the username, never the password.
    pub status: String,
    /// `None` when the text was not recognised.
    pub kind: Option<SourceKindItem>,
    pub url: String,
    pub username: String,
    pub password: String,
}

#[uniffi::export]
pub fn detect_paste(text: String) -> PasteGuess {
    let (status, _xtream_fields, parts) = detect(&text);
    let Some((url, username, password)) = parts else {
        return PasteGuess {
            status,
            kind: None,
            url: String::new(),
            username: String::new(),
            password: String::new(),
        };
    };
    let kind = if !username.is_empty() {
        SourceKindItem::Xtream
    } else if url.starts_with("http://") || url.starts_with("https://") {
        SourceKindItem::M3uUrl
    } else {
        SourceKindItem::M3uFile
    };
    PasteGuess {
        status,
        kind: Some(kind),
        url,
        username,
        password,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_get_php_link_into_xtream_fields() {
        let g = detect_paste(
            "http://host.example:8080/get.php?username=u1&password=p1&type=m3u".into(),
        );
        assert_eq!(g.kind, Some(SourceKindItem::Xtream));
        assert_eq!((g.username.as_str(), g.password.as_str()), ("u1", "p1"));
        assert!(!g.status.contains("p1"));
    }

    #[test]
    fn plain_playlist_url_is_m3u_and_junk_is_unrecognised() {
        let g = detect_paste("https://example.com/list.m3u8".into());
        assert_eq!(g.kind, Some(SourceKindItem::M3uUrl));
        assert_eq!(detect_paste("hello".into()).kind, None);
    }
}

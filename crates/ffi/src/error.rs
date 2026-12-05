use thiserror::Error;

#[derive(uniffi::Error, Error, Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("invalid input: {detail}")]
    Invalid { detail: String },
    #[error("network error: {detail}")]
    Network { detail: String },
    #[error("storage error: {detail}")]
    Storage { detail: String },
    #[error("not found")]
    NotFound,
    #[error("closed")]
    Closed,
}

fn scrub_userinfo(word: &str) -> String {
    if word.contains("://") {
        return word.to_string();
    }
    if let Some(at) = word.find('@')
        && word[..at].contains(':')
    {
        return format!("<redacted>{}", &word[at..]);
    }
    word.to_string()
}

/// Hides URLs and `user:pass@` credentials in error text before crossing FFI.
pub fn scrub(err: &str) -> String {
    let cleaned = err
        .split_whitespace()
        .map(scrub_userinfo)
        .collect::<Vec<_>>()
        .join(" ");
    parabole_core::epg::guides_dialog::scrub(&cleaned)
}

impl From<anyhow::Error> for CoreError {
    fn from(err: anyhow::Error) -> Self {
        let detail = scrub(&format!("{err:#}"));
        for cause in err.chain() {
            if cause.downcast_ref::<reqwest::Error>().is_some() {
                return Self::Network { detail };
            }
            if cause.downcast_ref::<rusqlite::Error>().is_some() {
                return Self::Storage { detail };
            }
        }
        Self::Invalid { detail }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn scrub_redacts_urls_and_userinfo() {
        let s = scrub("failed GET http://u:p@host/x?password=1 during sync");
        assert!(!s.contains("http://"), "{s}");
        assert!(!s.contains("u:p"), "{s}");
        assert!(!s.contains("password=1"), "{s}");
        assert!(s.contains("<url>"), "{s}");

        let bare = scrub("auth failed for u:p@host:8080/live");
        assert!(!bare.contains("u:p"), "{bare}");
        assert!(bare.contains("<redacted>@host:8080/live"), "{bare}");
    }

    #[test]
    fn from_anyhow_maps_reqwest_rusqlite_and_other() {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
        let client = reqwest::blocking::Client::builder()
            .tls_backend_preconfigured(tls)
            .build()
            .unwrap();
        let req_err = client.get("not a url").send().unwrap_err();
        let net = CoreError::from(anyhow::Error::new(req_err).context("fetch failed"));
        assert!(matches!(net, CoreError::Network { .. }), "{net:?}");

        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let sql_err = conn.execute("SELECT * FROM missing_tbl", []).unwrap_err();
        let storage = CoreError::from(anyhow::Error::new(sql_err).context("db failed"));
        assert!(matches!(storage, CoreError::Storage { .. }), "{storage:?}");

        let other = CoreError::from(anyhow::anyhow!("bad http://u:p@host/x?password=1"));
        match other {
            CoreError::Invalid { detail } => {
                assert!(!detail.contains("u:p"));
                assert!(!detail.contains("password=1"));
            }
            _ => panic!("expected Invalid, got {other:?}"),
        }
    }
}

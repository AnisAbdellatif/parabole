//! `parabole-ffi`: UniFFI bindings crate for Parabole native TV apps.

mod browse;
mod config;
mod core;
mod epg;
mod error;
mod events;
mod info;
mod paste;
mod playback;
mod pump;
mod search;
mod session;
mod sources;
mod types;
mod zap;

use error::scrub;
use std::sync::Arc;
use std::time::Duration;

pub use config::{CoreConfig, Platform};
pub use core::ParaboleCore;
pub use error::CoreError;
pub use events::CoreEvent;
pub use session::PlaySession;
pub use types::*;

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn http_client() -> Result<reqwest::blocking::Client, CoreError> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| CoreError::Network {
            detail: scrub(&e.to_string()),
        })?
        .with_root_certificates(roots)
        .with_no_client_auth();
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .tls_backend_preconfigured(tls)
        .build()
        .map_err(|_| CoreError::Network {
            detail: "client build failed".into(),
        })
}

/// Blocking GET; returns the first 200 bytes of the body.
#[uniffi::export]
pub fn fetch_text(url: String) -> Result<String, CoreError> {
    let parsed = reqwest::Url::parse(&url).map_err(|_| CoreError::Invalid {
        detail: "not a valid URL".into(),
    })?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(CoreError::Invalid {
            detail: "only http/https allowed".into(),
        });
    }
    // Error text never carries the URL: Xtream credentials live in it.
    let body = http_client()?
        .get(parsed)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.bytes())
        .map_err(|e| CoreError::Network {
            detail: scrub(&e.without_url().to_string()),
        })?;
    let head = &body[..body.len().min(200)];
    Ok(String::from_utf8_lossy(head).into_owned())
}

fn storage(e: rusqlite::Error) -> CoreError {
    CoreError::Storage {
        detail: scrub(&e.to_string()),
    }
}

#[uniffi::export]
pub fn db_roundtrip(path: String) -> Result<String, CoreError> {
    let conn = rusqlite::Connection::open(path).map_err(storage)?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS stub (id INTEGER PRIMARY KEY, v TEXT NOT NULL)",
        [],
    )
    .map_err(storage)?;
    conn.execute("INSERT INTO stub (v) VALUES (?1)", ["hello"])
        .map_err(storage)?;
    conn.query_row("SELECT v FROM stub ORDER BY id DESC LIMIT 1", [], |r| {
        r.get(0)
    })
    .map_err(storage)
}

#[uniffi::export(with_foreign)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: CoreEvent);
}

#[uniffi::export(with_foreign)]
pub trait StubListener: Send + Sync {
    fn on_event(&self, text: String);
}

/// Spawns a thread that calls `on_event` `count` times; panics are caught, not propagated.
#[uniffi::export]
pub fn emit_from_thread(listener: Arc<dyn StubListener>, count: u32) {
    std::thread::spawn(move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for i in 0..count {
                listener.on_event(format!("event {i}"));
            }
        }));
    });
}

#[cfg(test)]
mod tests;

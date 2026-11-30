use anyhow::{Context, Result};
use std::time::Duration;

fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(600))
        .user_agent(concat!("parabole/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("http client")
}

pub fn get_text(url: &str) -> Result<String> {
    Ok(client()?.get(url).send()?.error_for_status()?.text()?)
}

/// Whole file in memory: signature verification needs every byte, and builds are well under 200 MB.
pub fn get_bytes(url: &str) -> Result<Vec<u8>> {
    Ok(client()?
        .get(url)
        .send()?
        .error_for_status()?
        .bytes()?
        .to_vec())
}

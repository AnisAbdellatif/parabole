use anyhow::{Context, Result, bail};
use semver::Version;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    pub fn id(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "stable" => Some(Channel::Stable),
            "beta" => Some(Channel::Beta),
            _ => None,
        }
    }

    /// The channel a build came from: a pre-release version (`0.3.0-beta.1`) is a beta.
    pub fn of_version(version: &str) -> Self {
        match Version::parse(version) {
            Ok(v) if !v.pre.is_empty() => Channel::Beta,
            _ => Channel::Stable,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub url: String,
    /// Hex ed25519 signature over the asset's bytes.
    pub sig: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Feed {
    pub version: String,
    pub notes_url: String,
    /// Keyed by `platform_key()`, e.g. `macos-aarch64`.
    pub assets: HashMap<String, Asset>,
}

/// A newer release this machine can install.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub version: String,
    pub notes_url: String,
    pub url: String,
    pub sig: String,
}

const RELEASE_URL_PREFIX: &str = "https://github.com/AnisAbdellatif/parabole/releases/download/";

pub fn platform_key() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Fetches the channel's feed; `None` when it is not newer than `current` (never a downgrade).
pub fn check(base: &str, channel: Channel, current: &str) -> Result<Option<Offer>> {
    let url = format!("{base}/{}.json", channel.id());
    let body = crate::update::download::get_text(&url).context("fetch update feed")?;
    offer_from(&body, current, &platform_key())
}

pub(crate) fn offer_from(body: &str, current: &str, platform: &str) -> Result<Option<Offer>> {
    let feed: Feed = serde_json::from_str(body).context("parse update feed")?;
    let latest = Version::parse(&feed.version).context("feed version")?;
    let current = Version::parse(current).context("current version")?;
    if latest <= current {
        return Ok(None);
    }
    let Some(asset) = feed.assets.get(platform) else {
        bail!("feed {} has no build for {platform}", feed.version);
    };
    if !asset.url.starts_with(RELEASE_URL_PREFIX) {
        bail!("feed asset URL is not a Parabole release: refusing it");
    }
    Ok(Some(Offer {
        version: feed.version,
        notes_url: feed.notes_url,
        url: asset.url.clone(),
        sig: asset.sig.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"version":"0.3.0","notes_url":"https://x.example/n","assets":{"macos-aarch64":{"url":"https://github.com/AnisAbdellatif/parabole/releases/download/v0.3.0/a.dmg","sig":"00"}}}"#;

    #[test]
    fn offers_only_newer() {
        assert!(
            offer_from(BODY, "0.2.2", "macos-aarch64")
                .unwrap()
                .is_some()
        );
        assert!(
            offer_from(BODY, "0.3.0", "macos-aarch64")
                .unwrap()
                .is_none()
        );
        assert!(
            offer_from(BODY, "0.4.0-beta.1", "macos-aarch64")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn stable_beats_its_own_beta() {
        assert!(
            offer_from(BODY, "0.3.0-beta.2", "macos-aarch64")
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn foreign_url_is_refused() {
        let body = BODY.replace("github.com/AnisAbdellatif", "evil.example");
        assert!(offer_from(&body, "0.2.2", "macos-aarch64").is_err());
    }

    #[test]
    fn missing_platform_is_an_error() {
        assert!(offer_from(BODY, "0.2.2", "linux-x86_64").is_err());
    }

    #[test]
    fn channel_from_version() {
        assert_eq!(Channel::of_version("0.3.0-beta.1"), Channel::Beta);
        assert_eq!(Channel::of_version("0.3.0"), Channel::Stable);
    }
}

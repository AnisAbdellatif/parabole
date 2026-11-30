//! Self-update: per-channel signed feed, download, signature check, per-OS install.
//! The feed is static JSON on GitHub Pages; every asset is ed25519-signed by the release workflow.

mod download;
mod feed;
mod install;
mod verify;

pub use feed::{Asset, Channel, Feed, Offer, check, platform_key};
pub use install::{InstallOutcome, cleanup, install};

pub const FEED_BASE: &str = "https://anisabdellatif.github.io/parabole/updates";
/// Raw ed25519 public key (hex) matching the `UPDATE_SIGNING_KEY` secret of the release workflow.
pub const PUBLIC_KEY_HEX: &str = "acc278d281a5e6cb718fa0e7ffcc1f246abdabb05f58baca76676a17d4d45fe8";

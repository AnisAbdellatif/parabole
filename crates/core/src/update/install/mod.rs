//! Replaces the running app with a verified download, per OS, then relaunches it.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use super::{Offer, PUBLIC_KEY_HEX, download, verify};
use anyhow::{Context, Result};
use std::path::PathBuf;

#[derive(Debug, PartialEq)]
pub enum InstallOutcome {
    /// The new version was started; the caller should exit now.
    Restart,
    /// The running copy can't be replaced in place (dev build, read-only location): the verified file was saved here.
    Saved(PathBuf),
}

/// Downloads the offer, verifies its signature, and installs it.
pub fn install(offer: &Offer) -> Result<InstallOutcome> {
    let data = download::get_bytes(&offer.url).context("download update")?;
    verify::verify(PUBLIC_KEY_HEX, &offer.sig, &data)?;
    install_verified(&data, offer)
}

/// Removes files a previous Windows update left behind; call once at startup.
pub fn cleanup() {
    #[cfg(windows)]
    windows::cleanup();
}

#[cfg(not(windows))]
fn save_download(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    let name = offer.url.rsplit('/').next().unwrap_or("Parabole-update");
    #[cfg(feature = "desktop")]
    let dir = directories::UserDirs::new()
        .and_then(|d| d.download_dir().map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir);
    #[cfg(not(feature = "desktop"))]
    let dir = std::env::temp_dir();
    let path = dir.join(name);
    std::fs::write(&path, data).with_context(|| format!("save {}", path.display()))?;
    Ok(InstallOutcome::Saved(path))
}

#[cfg(target_os = "macos")]
fn install_verified(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    macos::install(data, offer)
}
#[cfg(windows)]
fn install_verified(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    windows::install(data, offer)
}
#[cfg(target_os = "linux")]
fn install_verified(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    linux::install(data, offer)
}
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn install_verified(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    save_download(data, offer)
}

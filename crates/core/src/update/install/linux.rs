use super::{InstallOutcome, save_download};
use crate::update::Offer;
use anyhow::{Context, Result};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

/// Only an AppImage (`$APPIMAGE`) can replace itself; a distro or Flatpak install is updated by its package manager.
pub fn install(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    let Some(target) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return save_download(data, offer);
    };
    let staged = target.with_extension("AppImage.new");
    std::fs::write(&staged, data).with_context(|| format!("write {}", staged.display()))?;
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
    // rename over a running executable is fine on Linux: the old inode stays mapped until exit
    std::fs::rename(&staged, &target).context("replace the AppImage")?;
    Command::new(&target).spawn().context("relaunch")?;
    Ok(InstallOutcome::Restart)
}

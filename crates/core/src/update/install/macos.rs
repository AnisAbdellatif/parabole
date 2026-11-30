use super::{InstallOutcome, save_download};
use crate::update::Offer;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(cmd: &mut Command) -> Result<()> {
    let out = cmd.output().context("run tool")?;
    if !out.status.success() {
        bail!(
            "{:?} failed: {}",
            cmd.get_program(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// The `.app` the running binary lives in, if any (`cargo run` has none).
fn running_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = exe.ancestors().nth(3)?;
    (app.extension()? == "app").then(|| app.to_path_buf())
}

pub fn install(data: &[u8], offer: &Offer) -> Result<InstallOutcome> {
    let Some(app) = running_bundle() else {
        return save_download(data, offer);
    };
    let parent = app.parent().context("bundle has no parent")?;
    let work = tempdir_in(parent).or_else(|_| tempdir_in(&std::env::temp_dir()))?;
    let result = swap(data, &app, &work);
    let _ = std::fs::remove_dir_all(&work);
    match result {
        Ok(()) => {
            Command::new("open")
                .arg("-n")
                .arg(&app)
                .spawn()
                .context("relaunch")?;
            Ok(InstallOutcome::Restart)
        }
        Err(e) => {
            let saved = save_download(data, offer)?;
            tracing_free_note(&e);
            Ok(saved)
        }
    }
}

fn tracing_free_note(e: &anyhow::Error) {
    eprintln!("in-place update failed, saved the download instead: {e:#}");
}

fn tempdir_in(dir: &Path) -> Result<PathBuf> {
    let p = dir.join(format!(".parabole-update-{}", std::process::id()));
    std::fs::create_dir_all(&p).with_context(|| format!("create {}", p.display()))?;
    Ok(p)
}

fn swap(data: &[u8], app: &Path, work: &Path) -> Result<()> {
    let dmg = work.join("update.dmg");
    let mount = work.join("mnt");
    std::fs::write(&dmg, data)?;
    std::fs::create_dir(&mount)?;
    run(Command::new("hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-readonly",
            "-noverify",
            "-mountpoint",
        ])
        .arg(&mount)
        .arg(&dmg))?;
    let staged = work.join("new.app");
    let copied = run(Command::new("ditto")
        .arg(mount.join("Parabole.app"))
        .arg(&staged));
    let _ = run(Command::new("hdiutil")
        .arg("detach")
        .arg("-force")
        .arg(&mount));
    copied?;
    let old = work.join("old.app");
    // same volume as the app keeps both renames atomic; if work is on another volume the first rename fails and nothing changed
    std::fs::rename(app, &old).context("move the current app aside (no write access?)")?;
    if let Err(e) = std::fs::rename(&staged, app) {
        let _ = std::fs::rename(&old, app);
        return Err(e).context("move the new app into place");
    }
    Ok(())
}

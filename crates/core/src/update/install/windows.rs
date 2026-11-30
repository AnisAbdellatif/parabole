use super::InstallOutcome;
use crate::update::Offer;
use anyhow::{Context, Result};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

const OLD: &str = "old";

/// A running exe or loaded dll can be renamed but not overwritten: move it aside, put the new file in its place.
pub fn install(data: &[u8], _offer: &Offer) -> Result<InstallOutcome> {
    let exe = std::env::current_exe().context("current exe")?;
    let dir = exe.parent().context("exe has no parent")?;
    replace_files(data, dir)?;
    Command::new(&exe).spawn().context("relaunch")?;
    Ok(InstallOutcome::Restart)
}

fn replace_files(zip_bytes: &[u8], dir: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).context("open zip")?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Ok(full) = entry.name() else { continue };
        let Some(name) = full.rsplit(['/', '\\']).next().map(str::to_owned) else {
            continue;
        };
        let mut body = Vec::new();
        entry.read_to_end(&mut body)?;
        let target = dir.join(&name);
        let staged = dir.join(format!("{name}.new"));
        std::fs::write(&staged, &body).with_context(|| format!("write {}", staged.display()))?;
        if target.exists() {
            let old = dir.join(format!("{name}.{OLD}"));
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&target, &old).with_context(|| format!("move {name} aside"))?;
        }
        std::fs::rename(&staged, &target).with_context(|| format!("place {name}"))?;
    }
    Ok(())
}

pub fn cleanup() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else { return };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p: PathBuf = e.path();
        if p.extension().is_some_and(|x| x == OLD) {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn replaces_and_keeps_old_aside() {
        let dir = std::env::temp_dir().join(format!("parabole-upd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.exe"), b"old").unwrap();
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("Parabole/a.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"new").unwrap();
            w.finish().unwrap();
        }
        replace_files(buf.get_ref(), &dir).unwrap();
        assert_eq!(std::fs::read(dir.join("a.exe")).unwrap(), b"new");
        assert_eq!(std::fs::read(dir.join("a.exe.old")).unwrap(), b"old");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

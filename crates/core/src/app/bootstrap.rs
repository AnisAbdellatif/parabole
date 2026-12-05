//! Startup and shutdown: open the stores, start the background threads, load the saved state.
use super::AppCore;
use super::browse_state::BrowseState;
use super::dialogs::DialogState;
use super::state::Persisted;
use super::toasts::Toasts;
use crate::db::Db;
use crate::db::writer::Writer;
use crate::model::ProfileId;
use crate::palette::build::PaletteState;
#[cfg(feature = "desktop")]
use crate::paths::install_mpv_script;
use crate::sports::view::state::SportsState;
use crate::worker::{self, Command, Repaint, sports_settings};
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::Path;

/// Window-owned values that are saved with the state.
pub struct WindowPrefs {
    pub sidebar_width: f32,
    pub player_dock_bottom: bool,
    pub player_pane_w: f32,
    pub player_pane_h: f32,
}

/// Opens the database, starts the writer and the worker (`wake` fires when it has events), loads the state
/// from `state_file` next to the database (each UI has its own). Lists stay empty until the UI reloads.
pub fn init(path: &Path, state_file: &str, wake: Repaint) -> Result<AppCore> {
    #[cfg(feature = "desktop")]
    install_mpv_script(path);
    open(path, state_file, wake)
}

/// `init` without the mpv script install, which sets a process-wide path (tests must not).
fn open(path: &Path, state_file: &str, wake: Repaint) -> Result<AppCore> {
    let db = Db::open(path).context("open database")?;
    let writer = Writer::spawn(path)?;
    let default_profile = db.ensure_default_profile()?;
    let worker = worker::spawn(path.to_path_buf(), wake)?;
    let state_path = path.with_file_name(state_file);
    let mut state = Persisted::load(&state_path);
    state.profile.get_or_insert(default_profile);
    let sports = SportsState::new(sports_settings::load(&db));
    Ok(AppCore {
        #[cfg(feature = "self-update")]
        update: None,
        db,
        writer,
        worker,
        state,
        state_path,
        profiles: Vec::new(),
        sources: Vec::new(),
        categories: Vec::new(),
        groups: Vec::new(),
        smart: Vec::new(),
        scan_status: None,
        play_req: None,
        playing_id: None,
        search_text: String::new(),
        search_applied: String::new(),
        refreshing: HashSet::new(),
        browse: BrowseState::default(),
        toasts: Toasts::default(),
        sports,
        palette: PaletteState::default(),
        dialogs: DialogState::default(),
        guide: None,
    })
}

impl AppCore {
    /// Asks the worker to refresh the stale sources of `profile`.
    pub fn start_auto_refresh(&self, profile: ProfileId) {
        self.worker.send(Command::AutoRefresh(profile));
    }

    /// The window is closing: saves the state (a failure is ignored, it is only a convenience) and stops the worker.
    pub fn shutdown(&mut self, window: Option<WindowPrefs>) {
        if let Some(w) = window {
            self.state.sidebar_width = w.sidebar_width;
            self.state.player_dock_bottom = w.player_dock_bottom;
            self.state.player_pane_w = w.player_pane_w;
            self.state.player_pane_h = w.player_pane_h;
        }
        let _ = self.state.save(&self.state_path);
        self.worker.send(Command::Quit);
    }
}

/// A started core on a temp dir (removed by the caller), for tests.
#[cfg(test)]
pub(crate) fn started(name: &str) -> (AppCore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("app-core-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let core = open(&dir.join("iptv.db"), "ui.json", std::sync::Arc::new(|| {})).unwrap();
    (core, dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::nav::Tab;
    use crate::app::state::Sel;

    #[test]
    fn init_picks_the_default_profile_and_shutdown_saves_the_window() {
        let (mut core, dir) = started("init");
        assert_eq!(
            core.state.profile,
            Some(core.db.ensure_default_profile().unwrap())
        );
        assert!(core.reload_profiles().is_empty() && core.reload_sources().is_empty());
        core.shutdown(Some(WindowPrefs {
            sidebar_width: 300.0,
            player_dock_bottom: true,
            player_pane_w: 500.0,
            player_pane_h: 350.0,
        }));
        let saved = Persisted::load(&dir.join("ui.json"));
        assert_eq!(
            (saved.sidebar_width, saved.player_dock_bottom),
            (300.0, true)
        );
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn nav_changes_reset_selection_and_search() {
        let (mut core, dir) = started("nav");
        core.state.sel = Some(Sel::Favorites);
        core.search_edited(" bbc ");
        core.apply_search();
        assert_eq!(core.search_applied, "bbc");
        core.select(Sel::Recent);
        assert_eq!(
            (core.search_text.as_str(), core.search_applied.as_str()),
            ("", "")
        );
        core.switch_tab(Tab::Smart);
        assert!(core.state.smart && core.state.sel.is_none());
        core.switch_tab(Tab::Movies);
        assert!(!core.state.smart);
        assert_eq!(core.state.tab, crate::model::MediaKind::Movie);
        core.select_source(5);
        assert_eq!(core.state.source, None);
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }
}

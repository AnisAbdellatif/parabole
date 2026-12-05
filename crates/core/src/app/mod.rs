//! The UI-free half of the app: state, navigation, reloads and worker-event handling.
//! A UI owns the widgets, the timers and the platform services (clipboard, file picker).
pub mod bootstrap;
pub mod browse_state;
pub mod dialogs;
pub mod events;
pub mod nav;
pub mod profiles;
pub mod reload;
#[cfg(test)]
mod send_check;
pub mod state;
pub mod text;
pub mod toasts;
#[cfg(feature = "self-update")]
mod update;

use crate::db::Db;
use crate::db::writer::Writer;
use crate::epg::view::OpenGuide;
use crate::model::{CategoryRow, Profile, ProfileId, Source, SourceId, StreamGroup};
use crate::palette::build::PaletteState;
use crate::smart::Channel;
use crate::sports::view::state::SportsState;
use crate::worker::{self, ScanStatus};
use browse_state::BrowseState;
use dialogs::DialogState;
use state::Persisted;
use std::collections::HashSet;
use std::path::PathBuf;
use toasts::Toasts;

pub struct AppCore {
    pub db: Db,
    /// All UI writes go through this, never `db` (see `db::writer`).
    pub writer: Writer,
    pub worker: worker::Handle,
    pub state: Persisted,
    pub state_path: PathBuf,
    pub profiles: Vec<Profile>,
    pub sources: Vec<Source>,
    pub categories: Vec<CategoryRow>,
    pub groups: Vec<StreamGroup>,
    /// Smart tab channels; empty outside it.
    pub smart: Vec<Channel>,
    pub scan_status: Option<ScanStatus>,
    pub play_req: Option<i64>,
    pub playing_id: Option<i64>,
    pub search_text: String,
    pub search_applied: String,
    pub refreshing: HashSet<SourceId>,
    pub browse: BrowseState,
    pub toasts: Toasts,
    pub sports: SportsState,
    pub palette: PaletteState,
    pub dialogs: DialogState,
    /// The guide panel's open channel.
    pub guide: Option<OpenGuide>,
    /// A newer release found by the update check, waiting for the user to install it.
    #[cfg(feature = "self-update")]
    pub update: Option<crate::update::Offer>,
}

impl AppCore {
    pub fn profile(&self) -> ProfileId {
        self.state.profile.unwrap_or_default()
    }

    pub fn source_name(&self, id: SourceId) -> &str {
        self.sources
            .iter()
            .find(|s| s.id == id)
            .map_or("?", |s| s.name.as_str())
    }
}

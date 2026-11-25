//! What a browse action asks its UI to do: a DB write with a follow-up, or a plain request.
use crate::db::Db;
use crate::model::{SourceId, StreamRow};
use crate::player::PlayerKind;
use crate::worker::Command;

/// What the UI does once a write has finished and its error (if any) was reported.
pub enum Then {
    ReloadCategories,
    ReloadStreams,
    /// Reload the groups, then repaint the sidebar.
    RefreshGroups,
    /// `RefreshGroups`, then reload the streams.
    RefreshGroupsThenStreams,
    PushSidebar,
    PushEdit,
    /// Episode watched mark: on success tell Trakt; then re-read the episode progress.
    SeriesWatched(Option<Box<Command>>),
    /// Toast this text when the write succeeded.
    ToastOnOk(&'static str),
}

pub type WriteFn = Box<dyn FnOnce(&Db) -> anyhow::Result<()> + Send>;

/// A DB write for the writer thread plus what to do after it.
pub struct WriteJob {
    pub run: WriteFn,
    pub then: Then,
}

impl WriteJob {
    pub fn new(then: Then, run: impl FnOnce(&Db) -> anyhow::Result<()> + Send + 'static) -> Self {
        Self {
            run: Box::new(run),
            then,
        }
    }
}

pub enum BrowseEffect {
    Write(WriteJob),
    /// Enter edit mode with the category name filter pre-filled.
    StartEdit(String),
    OpenGroupDialog {
        id: Option<i64>,
        name: String,
        /// Row to put into the group the dialog creates.
        add: Option<(SourceId, String)>,
    },
    OpenSeries(StreamRow),
    OpenGuide(StreamRow),
    OpenDetails(StreamRow),
    /// Remember the request (`play_req`), then play.
    Play {
        id: i64,
        kind: Option<PlayerKind>,
    },
    Send(Command),
}

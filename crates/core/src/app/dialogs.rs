//! Dialog state that is not tied to a widget.
use crate::model::SourceId;
use crate::profiles::dialog::ProfilesDialog;
use crate::smart::scan_picker::ScanPicker;
use crate::trakt::dialog::TraktUi;
use std::collections::HashSet;

#[derive(Default)]
pub struct DialogState {
    /// Source being edited in the sources dialog.
    pub editing: Option<SourceId>,
    /// Sources whose account check is running.
    pub checking: HashSet<SourceId>,
    pub confirm_source: Option<SourceId>,
    pub profiles: ProfilesDialog,
    pub scan: ScanPicker,
    pub trakt: TraktUi,
}

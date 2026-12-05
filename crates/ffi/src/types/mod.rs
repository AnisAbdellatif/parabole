pub mod epg;
pub mod info;
pub mod media;
pub mod play;
pub mod settings;
pub mod source;
pub mod stream;

pub use epg::{GridBlock, GridRow, GridTick, GuidePage, ProgrammeItem};
pub use info::{EpisodeItem, InfoItem, SeasonItem};
pub use media::{CategoryItem, MediaKind, ProfileItem};
pub use play::{
    Directive, Header, PlayRequestItem, PlayerState, ProbeItem, TickReport, TrackItem,
    TrackKindItem, ZapView,
};
pub use settings::SettingsItem;
pub use source::{SourceDraft, SourceItem, SourceKindItem};
pub use stream::{StreamItem, StreamPage};

/// Keeps only `http://` and `https://` URLs; rejects `javascript:`, `file:`, etc.
pub(crate) fn http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).ok()?;
    (matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some())
        .then(|| trimmed.to_string())
}

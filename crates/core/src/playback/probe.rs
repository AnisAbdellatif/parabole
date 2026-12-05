//! What the playback logic reads from the player. An engine (libmpv, ExoPlayer, AVPlayer) fills it in.
use crate::player::TrackInfo;

/// `None` means the engine doesn't know the value (yet).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerProbe {
    /// `track_memory`
    pub tracks: Vec<TrackInfo>,
    /// `quality`: no position yet means nothing is playing.
    pub time_pos: Option<f64>,
    /// `quality`
    pub video_codec: Option<String>,
    /// `quality`
    pub width: Option<i64>,
    /// `quality`, `chrome::tech_line`
    pub height: Option<i64>,
    /// `quality`
    pub fps: Option<f64>,
    /// `quality`
    pub video_bitrate: Option<f64>,
    /// `chrome::tech_line`
    pub channels: Option<i64>,
    /// `chrome::behind_s`: seconds buffered ahead of the playhead.
    pub buffer_s: Option<f64>,
}

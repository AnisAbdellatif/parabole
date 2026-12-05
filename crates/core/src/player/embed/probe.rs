//! Bridge between libmpv and the engine-neutral playback logic.
use super::core::MpvCore;
use super::stats::get;
use crate::playback::probe::PlayerProbe;
use crate::playback::track_memory::TrackChoice;
use crate::player::TrackKind;

/// Reads the properties the playback logic looks at.
pub fn probe(core: &MpvCore) -> PlayerProbe {
    let m = core.mpv();
    PlayerProbe {
        tracks: core.state().tracks.clone(),
        time_pos: core.state().time_pos,
        video_codec: get(m, "video-format"),
        width: get(m, "video-params/w"),
        height: get(m, "video-params/h"),
        fps: get(m, "estimated-vf-fps").or_else(|| get(m, "container-fps")),
        video_bitrate: get(m, "video-bitrate"),
        channels: get(m, "audio-params/channel-count"),
        buffer_s: get(m, "demuxer-cache-duration"),
    }
}

pub fn apply_choice(core: &MpvCore, choice: &TrackChoice) {
    if let Some(id) = choice.audio {
        core.select_track(TrackKind::Audio, id);
    }
    if let Some(id) = choice.sub {
        core.select_track(TrackKind::Sub, id);
    }
}

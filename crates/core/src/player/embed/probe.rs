//! Bridge between libmpv and the engine-neutral playback logic.
use super::core::MpvCore;
use super::stats::get;
use crate::playback::probe::PlayerProbe;
use crate::playback::track_memory::TrackChoice;
use crate::player::TrackKind;

/// Reads the properties the playback logic looks at.
/// Static stream metadata (codec, resolution, channels) comes from observed `PlayerState`
/// so steady-state ticks only issue a single `demuxer-cache-duration` query instead of 8 locks.
pub fn probe(core: &MpvCore) -> PlayerProbe {
    probe_with_metrics(core, true)
}

/// Like `probe`, skipping `fps`/`video-bitrate` queries once stream quality has been recorded.
pub fn probe_with_metrics(core: &MpvCore, include_metrics: bool) -> PlayerProbe {
    let m = core.mpv();
    let st = core.state();
    let (fps, video_bitrate) = if include_metrics {
        (
            get(m, "estimated-vf-fps").or_else(|| get(m, "container-fps")),
            get(m, "video-bitrate"),
        )
    } else {
        (None, None)
    };
    PlayerProbe {
        tracks: st.tracks.clone(),
        time_pos: st.time_pos,
        video_codec: st.video_codec.clone(),
        width: st.width,
        height: st.height,
        fps,
        video_bitrate,
        channels: st.channels,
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

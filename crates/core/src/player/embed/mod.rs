//! In-app player: libmpv with the OpenGL render API, drawn into the host window.
//! libmpv and its GL state live on the UI thread; the worker never touches this.

mod commands;
mod core;
mod events;
mod probe;
mod stats;

pub use self::core::MpvCore;
pub use self::probe::{apply_choice, probe, probe_with_metrics};

use super::live::STREAM_RECONNECT_OPTS;

/// Options set once at init; headers and low-latency options are per file (see `commands`).
const INIT_OPTIONS: [(&str, &str); 12] = [
    ("vo", "libmpv"),
    ("hwdec", "auto-safe"),
    ("vd-lavc-dr", "yes"),
    ("opengl-pbo", "yes"),
    ("video-timing-offset", "0"),
    ("ytdl", "no"),
    ("input-default-bindings", "no"),
    ("osc", "no"),
    ("keep-open", "no"),
    ("framedrop", "vo"),
    ("network-timeout", "10"),
    ("stream-lavf-o", STREAM_RECONNECT_OPTS),
];

/// `--key=value` or `--flag` (= `yes`); other shapes are ignored.
fn split_mpv_arg(arg: &str) -> Option<(&str, &str)> {
    let body = arg.strip_prefix("--")?;
    Some(body.split_once('=').unwrap_or((body, "yes")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpv_arg_splitting() {
        assert_eq!(split_mpv_arg("--volume=50"), Some(("volume", "50")));
        assert_eq!(split_mpv_arg("--mute"), Some(("mute", "yes")));
        assert_eq!(split_mpv_arg("-x"), None);
    }
}

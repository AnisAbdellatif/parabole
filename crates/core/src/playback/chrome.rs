//! Chrome data read straight from mpv: the tech line and the live offset.
use super::probe::PlayerProbe;

fn channels_label(n: i64) -> String {
    match n {
        1 => "Mono".into(),
        2 => "Stereo".into(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        n => format!("{n}ch"),
    }
}

/// e.g. "1080p · 5.1"; parts the player doesn't know yet are left out.
pub fn tech_line(p: &PlayerProbe) -> String {
    [
        p.height.filter(|h| *h > 0).map(|h| format!("{h}p")),
        p.channels.filter(|c| *c > 0).map(channels_label),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Seconds buffered ahead of the playhead: how far a live stream trails its edge.
pub fn behind_s(p: &PlayerProbe) -> f32 {
    p.buffer_s.map_or(0.0, |s| s.max(0.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_labels() {
        assert_eq!(channels_label(2), "Stereo");
        assert_eq!(channels_label(6), "5.1");
        assert_eq!(channels_label(3), "3ch");
    }

    #[test]
    fn tech_line_skips_unknown_parts() {
        let p = PlayerProbe {
            height: Some(1080),
            channels: Some(6),
            ..Default::default()
        };
        assert_eq!(tech_line(&p), "1080p · 5.1");
        let p = PlayerProbe {
            height: Some(0),
            channels: Some(2),
            ..Default::default()
        };
        assert_eq!(tech_line(&p), "Stereo");
        assert_eq!(tech_line(&PlayerProbe::default()), "");
    }

    #[test]
    fn behind_is_never_negative() {
        let at = |s| PlayerProbe {
            buffer_s: s,
            ..Default::default()
        };
        assert_eq!(behind_s(&at(Some(2.5))), 2.5);
        assert_eq!(behind_s(&at(Some(-1.0))), 0.0);
        assert_eq!(behind_s(&at(None)), 0.0);
    }
}

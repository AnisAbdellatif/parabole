//! A live stream that gave up for good: which external player the recovery buttons offer.
use crate::app::events::kind_name;
use crate::player::PlayerKind;

/// VLC when detected, otherwise mpv; `found` says whether a binary for the kind exists.
pub fn external_choice(found: impl Fn(&PlayerKind) -> bool) -> Option<PlayerKind> {
    [PlayerKind::Vlc, PlayerKind::Mpv]
        .into_iter()
        .find(|k| found(k))
}

pub fn external_label(kind: PlayerKind) -> String {
    format!("Play with {}", kind_name(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlc_first_then_mpv_then_nothing() {
        let both = |_: &PlayerKind| true;
        assert_eq!(external_choice(both), Some(PlayerKind::Vlc));
        let mpv_only = |k: &PlayerKind| *k == PlayerKind::Mpv;
        assert_eq!(external_choice(mpv_only), Some(PlayerKind::Mpv));
        assert_eq!(external_choice(|_| false), None);
        assert_eq!(external_label(PlayerKind::Vlc), "Play with VLC");
        assert_eq!(external_label(PlayerKind::Mpv), "Play with mpv");
    }
}

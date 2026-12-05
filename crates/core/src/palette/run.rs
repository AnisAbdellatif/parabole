//! What choosing a palette entry does, as effects the UI applies.
use super::entries::{Action, Entry};
use crate::model::{MediaKind, SourceId, StreamRow};

#[derive(Debug)]
pub enum Effect {
    OpenSeries(StreamRow),
    Play(i64),
    /// Leave sports/smart views and switch to this tab.
    SwitchTab(MediaKind),
    SelectCategory(SourceId, String),
    RefreshAll,
    CycleThemeMode,
    CycleDensity,
    ToggleReduceMotion,
    ToggleDock,
    OpenDialog(&'static str),
    SwitchProfile(usize),
    #[cfg(feature = "self-update")]
    CheckUpdates,
    #[cfg(feature = "self-update")]
    InstallUpdate,
    #[cfg(feature = "self-update")]
    ToggleUpdateChannel,
}

/// `in_other_view`: sports or smart view is showing, so a category pick must leave it.
pub fn run_entry(entry: Entry, tab: MediaKind, in_other_view: bool) -> Vec<Effect> {
    match entry {
        Entry::Stream(row) if row.media == MediaKind::Series => vec![Effect::OpenSeries(row)],
        Entry::Stream(row) => vec![Effect::Play(row.id)],
        Entry::Category(media, source, key) => {
            let mut v = Vec::new();
            if media != tab || in_other_view {
                v.push(Effect::SwitchTab(media));
            }
            v.push(Effect::SelectCategory(source, key));
            v
        }
        Entry::Action(act) => vec![match act {
            Action::RefreshAll => Effect::RefreshAll,
            Action::ThemeMode => Effect::CycleThemeMode,
            Action::Density => Effect::CycleDensity,
            Action::ReduceMotion => Effect::ToggleReduceMotion,
            Action::ToggleDock => Effect::ToggleDock,
            Action::OpenDialog(n) => Effect::OpenDialog(n),
            Action::SwitchProfile(i) => Effect::SwitchProfile(i),
            #[cfg(feature = "self-update")]
            Action::CheckUpdates => Effect::CheckUpdates,
            #[cfg(feature = "self-update")]
            Action::InstallUpdate => Effect::InstallUpdate,
            #[cfg(feature = "self-update")]
            Action::ToggleUpdateChannel => Effect::ToggleUpdateChannel,
        }],
    }
}

/// Next theme mode / density index (three values each).
pub fn cycle3(v: u8) -> u8 {
    (v + 1) % 3
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(media: MediaKind) -> StreamRow {
        StreamRow {
            id: 7,
            source_id: 1,
            media,
            key: "k".into(),
            name: "n".into(),
            num: None,
            logo: None,
            favorite: false,
            hidden: false,
            missing: false,
            progress: None,
            resume_episode: None,
        }
    }

    #[test]
    fn series_opens_others_play() {
        let e = run_entry(
            Entry::Stream(stream(MediaKind::Series)),
            MediaKind::Live,
            false,
        );
        assert!(matches!(e[..], [Effect::OpenSeries(_)]));
        let e = run_entry(
            Entry::Stream(stream(MediaKind::Movie)),
            MediaKind::Live,
            false,
        );
        assert!(matches!(e[..], [Effect::Play(7)]));
    }

    #[test]
    fn category_switches_tab_only_when_needed() {
        let cat = || Entry::Category(MediaKind::Movie, 1, "k".into());
        let e = run_entry(cat(), MediaKind::Movie, false);
        assert!(matches!(e[..], [Effect::SelectCategory(..)]));
        let e = run_entry(cat(), MediaKind::Live, false);
        assert!(matches!(
            e[..],
            [
                Effect::SwitchTab(MediaKind::Movie),
                Effect::SelectCategory(..)
            ]
        ));
        let e = run_entry(cat(), MediaKind::Movie, true);
        assert_eq!(e.len(), 2);
    }

    #[test]
    fn actions_map_and_cycle_wraps() {
        let e = run_entry(Entry::Action(Action::Density), MediaKind::Live, false);
        assert!(matches!(e[..], [Effect::CycleDensity]));
        assert_eq!(cycle3(2), 0);
    }
}

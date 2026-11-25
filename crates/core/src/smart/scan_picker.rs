//! Quality-scan category picker: which live categories the background scanner probes.
use crate::db::Db;
use crate::model::{MediaKind, ProfileId, Source, SourceId};
use anyhow::Result;
use std::collections::{HashMap, HashSet};

pub struct Entry {
    pub source: SourceId,
    pub key: String,
    pub label: String,
    pub count: i64,
    /// Not hidden by the user; the "Default" preset checks exactly these.
    pub visible: bool,
    pub checked: bool,
}

/// What the list shows for one entry; `idx` addresses `ScanPicker::toggle`.
pub struct ScanRowView {
    pub idx: usize,
    pub label: String,
    pub count: i64,
    pub checked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Default,
    All,
    None,
}

impl Preset {
    /// 0 = Default, 1 = All, anything else = None.
    pub fn from_index(i: i32) -> Self {
        match i {
            0 => Self::Default,
            1 => Self::All,
            _ => Self::None,
        }
    }
}

/// All words of `filter` must appear in `label`, case-insensitively.
pub fn matches(label: &str, filter: &str) -> bool {
    let label = label.to_lowercase();
    filter
        .to_lowercase()
        .split_whitespace()
        .all(|w| label.contains(w))
}

#[derive(Default)]
pub struct ScanPicker {
    pub entries: Vec<Entry>,
}

impl ScanPicker {
    /// Loads the live categories with the saved (or default) selection.
    pub fn load(&mut self, db: &Db, profile: ProfileId, sources: &[Source]) -> Result<()> {
        let cats = db.categories(profile, None, MediaKind::Live, true)?;
        let sel: HashSet<(SourceId, String)> =
            db.scan_selection_or_default(profile)?.into_iter().collect();
        let names: HashMap<SourceId, &str> =
            sources.iter().map(|s| (s.id, s.name.as_str())).collect();
        let multi = sources.len() > 1;
        self.entries = cats
            .into_iter()
            .map(|c| Entry {
                checked: sel.contains(&(c.source_id, c.key.clone())),
                label: match names.get(&c.source_id) {
                    Some(src) if multi => format!("{src} · {}", c.name),
                    _ => c.name,
                },
                source: c.source_id,
                key: c.key,
                count: c.count,
                visible: !c.hidden,
            })
            .collect();
        Ok(())
    }

    pub fn rows(&self, filter: &str) -> Vec<ScanRowView> {
        (self.entries.iter().enumerate())
            .filter(|(_, e)| matches(&e.label, filter))
            .map(|(idx, e)| ScanRowView {
                idx,
                label: e.label.clone(),
                count: e.count,
                checked: e.checked,
            })
            .collect()
    }

    pub fn summary(&self) -> String {
        let picked = self.entries.iter().filter(|e| e.checked).count();
        format!("{picked} of {} selected", self.entries.len())
    }

    /// All / None act on the filtered rows only; Default resets every entry.
    pub fn preset(&mut self, preset: Preset, filter: &str) {
        for e in &mut self.entries {
            match preset {
                Preset::Default => e.checked = e.visible,
                p if matches(&e.label, filter) => e.checked = p == Preset::All,
                _ => {}
            }
        }
    }

    pub fn toggle(&mut self, idx: usize) {
        if let Some(e) = self.entries.get_mut(idx) {
            e.checked = !e.checked;
        }
    }

    /// Stores the selection and empties the picker.
    pub fn save(&mut self, db: &mut Db, profile: ProfileId) -> Result<()> {
        let picked: Vec<(SourceId, String)> = (self.entries.iter())
            .filter(|e| e.checked)
            .map(|e| (e.source, e.key.clone()))
            .collect();
        self.entries.clear();
        db.set_scan_categories(profile, &picked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str, visible: bool, checked: bool) -> Entry {
        Entry {
            source: 1,
            key: label.into(),
            label: label.into(),
            count: 1,
            visible,
            checked,
        }
    }

    fn picker() -> ScanPicker {
        ScanPicker {
            entries: vec![
                entry("France · Sports HD", true, false),
                entry("France · News", true, true),
                entry("Adult", false, true),
            ],
        }
    }

    fn checked(p: &ScanPicker) -> Vec<bool> {
        p.entries.iter().map(|e| e.checked).collect()
    }

    #[test]
    fn filter_matches_all_words() {
        assert!(matches("France · Sports HD", "sport fr"));
        assert!(matches("Anything", ""));
        assert!(!matches("France · News", "sport"));
    }

    #[test]
    fn presets() {
        let mut p = picker();
        p.preset(Preset::Default, "sport");
        assert_eq!(checked(&p), [true, true, false]);
        p.preset(Preset::None, "france");
        assert_eq!(checked(&p), [false, false, false]);
        p.preset(Preset::All, "sport");
        assert_eq!(checked(&p), [true, false, false]);
        p.preset(Preset::All, "");
        assert_eq!(checked(&p), [true, true, true]);
        assert_eq!(Preset::from_index(0), Preset::Default);
        assert_eq!(Preset::from_index(1), Preset::All);
        assert_eq!(Preset::from_index(2), Preset::None);
    }

    #[test]
    fn rows_summary_and_toggle() {
        let mut p = picker();
        assert_eq!(p.rows("news").len(), 1);
        assert_eq!(p.rows("news")[0].idx, 1);
        assert_eq!(p.summary(), "2 of 3 selected");
        p.toggle(0);
        p.toggle(99);
        assert_eq!(p.summary(), "3 of 3 selected");
    }
}

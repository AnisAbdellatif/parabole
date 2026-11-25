//! What the profile switcher and the source filter show, and the index math behind them.
use crate::model::{Profile, ProfileId, Source, SourceId};
use crate::text::initials;

pub struct ProfileView {
    pub names: Vec<String>,
    /// Index of the active profile; 0 when it is not in the list.
    pub index: i32,
    pub name: String,
    pub initials: String,
}

pub fn profile_view(profiles: &[Profile], current: Option<ProfileId>) -> ProfileView {
    let names: Vec<String> = profiles.iter().map(|p| p.name.clone()).collect();
    let idx = profiles
        .iter()
        .position(|p| Some(p.id) == current)
        .unwrap_or(0);
    let name = names.get(idx).cloned().unwrap_or_default();
    ProfileView {
        initials: initials(&name),
        index: idx as i32,
        name,
        names,
    }
}

pub struct SourceFilter {
    /// "All sources" first, then one entry per source.
    pub names: Vec<String>,
    pub index: i32,
}

pub fn source_filter(sources: &[Source], current: Option<SourceId>) -> SourceFilter {
    let mut names = vec!["All sources".to_owned()];
    names.extend(sources.iter().map(|s| s.name.clone()));
    let idx = sources.iter().position(|s| Some(s.id) == current);
    SourceFilter {
        names,
        index: idx.map_or(0, |i| i as i32 + 1),
    }
}

/// The source behind a `source_filter` index; 0 ("All sources") and bad indexes give None.
pub fn source_at(sources: &[Source], index: i32) -> Option<SourceId> {
    let at = (index as usize).checked_sub(1);
    at.and_then(|n| sources.get(n)).map(|s| s.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SourceKind;

    fn profile(id: i64, name: &str) -> Profile {
        Profile {
            id,
            name: name.into(),
        }
    }

    #[test]
    fn profile_view_falls_back_to_the_first() {
        let ps = [profile(1, "Anis Abd"), profile(2, "kids")];
        let v = profile_view(&ps, Some(2));
        assert_eq!(
            (v.index, v.name.as_str(), v.initials.as_str()),
            (1, "kids", "K")
        );
        let v = profile_view(&ps, Some(9));
        assert_eq!((v.index, v.initials.as_str()), (0, "AA"));
        let v = profile_view(&[], None);
        assert_eq!((v.index, v.name.as_str(), v.initials.as_str()), (0, "", ""));
    }

    fn source(id: i64, name: &str) -> Source {
        Source {
            id,
            name: name.into(),
            kind: SourceKind::M3uUrl,
            url: String::new(),
            mirrors: vec![],
            username: None,
            password: None,
            user_agent: None,
            output_format: None,
            last_refresh: None,
            last_error: None,
        }
    }

    #[test]
    fn source_filter_index_round_trips() {
        let ss = [source(10, "A"), source(20, "B")];
        let f = source_filter(&ss, Some(20));
        assert_eq!(
            (f.names.as_slice(), f.index),
            (&["All sources".to_owned(), "A".into(), "B".into()][..], 2)
        );
        assert_eq!(source_filter(&ss, None).index, 0);
        assert_eq!(source_filter(&ss, Some(99)).index, 0);
        assert_eq!(source_at(&ss, 2), Some(20));
        assert_eq!(
            (source_at(&ss, 0), source_at(&ss, 3), source_at(&ss, -1)),
            (None, None, None)
        );
    }
}

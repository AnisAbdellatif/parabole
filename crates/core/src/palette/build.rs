//! Palette state: query protocol and the ranked entry list.
use super::entries::{Entry, actions, media_label};
use super::fuzzy;
use crate::model::{CategoryRow, MediaKind, Profile, ProfileId, Source, SourceId, StreamRow};
use crate::worker::Command;
use std::collections::HashMap;

pub const MAX_CATEGORIES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Live,
    Movie,
    Series,
    Category,
    Action,
}

impl RowKind {
    /// Index the view uses to pick an icon.
    pub fn index(self) -> i32 {
        self as i32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteRow {
    pub kind: RowKind,
    pub title: String,
    pub subtitle: String,
}

/// Plain data the UI already holds, needed to rebuild the list.
pub struct PaletteCtx<'a> {
    pub tab: MediaKind,
    pub profiles: &'a [Profile],
    pub sources: &'a [Source],
    /// Category lists per media; only read when the query is non-empty.
    pub categories: &'a [(MediaKind, Vec<CategoryRow>)],
    /// Stream id -> category name, for the streams in `PaletteState::streams`.
    pub names: &'a HashMap<i64, String>,
}

#[derive(Default)]
pub struct PaletteState {
    pub query: String,
    pub seq: u64,
    pub streams: Vec<StreamRow>,
    pub entries: Vec<Entry>,
}

impl PaletteState {
    pub fn open(&mut self) {
        self.query.clear();
        self.streams.clear();
        self.seq += 1;
    }

    /// Records an edit; true when a search should follow after the debounce.
    pub fn on_edit(&mut self, q: &str) -> bool {
        self.query = q.trim().to_owned();
        self.seq += 1;
        self.streams.clear();
        !self.query.is_empty()
    }

    /// Entry index of the visible stream with this stable identity (names may repeat).
    pub fn cursor_for_stream(
        &self,
        source: SourceId,
        media: MediaKind,
        key: &str,
    ) -> Option<usize> {
        self.entries.iter().position(|e| {
            matches!(e, Entry::Stream(r)
                if r.source_id == source && r.media == media && r.key == key && !r.hidden)
        })
    }

    /// The search command for the current query, built when the debounce fires.
    pub fn search_cmd(&self, profile: ProfileId) -> Command {
        Command::Search {
            profile,
            query: self.query.clone(),
            seq: self.seq,
        }
    }

    /// Takes search results; false when they belong to an older query.
    pub fn accept(&mut self, seq: u64, rows: Vec<StreamRow>) -> bool {
        if seq != self.seq {
            return false;
        }
        self.streams = rows;
        true
    }

    /// Streams (DB order), then fuzzy-ranked categories, then fuzzy-ranked actions.
    pub fn rebuild(&mut self, ctx: &PaletteCtx) -> Vec<PaletteRow> {
        let q = self.query.as_str();
        let multi = ctx.sources.len() > 1;
        let mut entries: Vec<Entry> = self.streams.iter().cloned().map(Entry::Stream).collect();
        let mut rows: Vec<PaletteRow> = self
            .streams
            .iter()
            .map(|r| {
                let src = ctx.sources.iter().find(|s| s.id == r.source_id);
                let src = src.filter(|_| multi).map(|s| s.name.as_str());
                let lead = ctx
                    .names
                    .get(&r.id)
                    .map_or(media_label(r.media), String::as_str);
                row(kind_of(r.media), &r.name, &stream_subtitle(lead, src))
            })
            .collect();
        if !q.is_empty() {
            let mut cats = Vec::new();
            let tabs = [ctx.tab]
                .into_iter()
                .chain(MediaKind::ALL.into_iter().filter(|m| *m != ctx.tab));
            for m in tabs {
                for (_, list) in ctx.categories.iter().filter(|(cm, _)| *cm == m) {
                    cats.extend(
                        list.iter()
                            .filter_map(|c| fuzzy::score(q, &c.name).map(|s| (s, m, c))),
                    );
                }
            }
            // stable: equal scores keep current-tab-first order
            cats.sort_by_key(|(s, ..)| std::cmp::Reverse(*s));
            for (_, m, c) in cats.into_iter().take(MAX_CATEGORIES) {
                rows.push(row(
                    RowKind::Category,
                    &c.name,
                    &format!("{} category", media_label(m)),
                ));
                entries.push(Entry::Category(m, c.source_id, c.key.clone()));
            }
        }
        let mut acts: Vec<_> = actions(ctx.profiles)
            .into_iter()
            .filter_map(|(t, act)| fuzzy::score(q, &t).map(|s| (s, t, act)))
            .collect();
        if !q.is_empty() {
            acts.sort_by_key(|(s, ..)| std::cmp::Reverse(*s));
        }
        for (_, t, act) in acts {
            rows.push(row(RowKind::Action, &t, "Action"));
            entries.push(Entry::Action(act));
        }
        self.entries = entries;
        rows
    }
}

fn row(kind: RowKind, title: &str, subtitle: &str) -> PaletteRow {
    PaletteRow {
        kind,
        title: title.into(),
        subtitle: subtitle.into(),
    }
}

fn kind_of(m: MediaKind) -> RowKind {
    match m {
        MediaKind::Live => RowKind::Live,
        MediaKind::Movie => RowKind::Movie,
        MediaKind::Series => RowKind::Series,
    }
}

/// Stream row subtitle: category (or kind), plus " · source" when several sources exist.
fn stream_subtitle(lead: &str, source: Option<&str>) -> String {
    match source {
        Some(s) => format!("{lead} · {s}"),
        None => lead.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SourceKind;

    fn stream(id: i64, name: &str, media: MediaKind) -> StreamRow {
        StreamRow {
            id,
            source_id: 1,
            media,
            key: id.to_string(),
            name: name.into(),
            num: None,
            logo: None,
            favorite: false,
            hidden: false,
            missing: false,
            progress: None,
            resume_episode: None,
        }
    }

    fn cat(name: &str) -> CategoryRow {
        CategoryRow {
            source_id: 1,
            media: MediaKind::Live,
            key: name.into(),
            name: name.into(),
            count: 1,
            hidden: false,
            pinned: false,
        }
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
    fn subtitle_adds_source_only_when_given() {
        assert_eq!(stream_subtitle("Live", None), "Live");
        assert_eq!(stream_subtitle("Movie", Some("Home")), "Movie · Home");
    }

    #[test]
    fn edit_bumps_seq_and_clears_streams() {
        let mut st = PaletteState::default();
        assert!(st.on_edit(" abc "));
        assert_eq!((st.query.as_str(), st.seq), ("abc", 1));
        assert!(st.accept(1, vec![stream(1, "x", MediaKind::Live)]));
        assert!(!st.on_edit("  "));
        assert!(st.streams.is_empty());
        assert!(!st.accept(1, vec![]));
    }

    #[test]
    fn order_is_streams_categories_actions_current_tab_first() {
        let mut st = PaletteState::default();
        st.on_edit("spo");
        st.accept(st.seq, vec![stream(1, "Sport 1", MediaKind::Live)]);
        let cats = vec![
            (MediaKind::Live, vec![cat("Sport")]),
            (MediaKind::Movie, vec![cat("Sport")]),
        ];
        let sources = [source(1, "A"), source(2, "B")];
        let names = HashMap::new();
        let ctx = PaletteCtx {
            tab: MediaKind::Movie,
            profiles: &[],
            sources: &sources,
            categories: &cats,
            names: &names,
        };
        let rows = st.rebuild(&ctx);
        assert_eq!(rows[0].kind, RowKind::Live);
        assert_eq!(rows[0].subtitle, "Live · A");
        assert_eq!(rows[1].subtitle, "Movie category");
        assert_eq!(rows[2].subtitle, "Live category");
        assert!(rows[3..].iter().all(|r| r.kind == RowKind::Action));
        assert_eq!(rows.len(), st.entries.len());
    }

    fn sized(source_id: i64, key: &str, name: &str, media: MediaKind) -> StreamRow {
        StreamRow {
            source_id,
            key: key.into(),
            ..stream(0, name, media)
        }
    }

    fn rebuilt(st: &mut PaletteState) {
        let names = HashMap::new();
        let ctx = PaletteCtx {
            tab: MediaKind::Live,
            profiles: &[],
            sources: &[],
            categories: &[],
            names: &names,
        };
        st.rebuild(&ctx);
    }

    #[test]
    fn cursor_follows_identity_across_sources_and_reorder() {
        let mut st = PaletteState::default();
        st.on_edit("news");
        let a = sized(1, "7", "News", MediaKind::Live);
        let b = sized(2, "7", "News", MediaKind::Live);
        st.accept(st.seq, vec![a.clone(), b.clone()]);
        rebuilt(&mut st);
        assert_eq!(st.cursor_for_stream(2, MediaKind::Live, "7"), Some(1));
        assert_eq!(st.cursor_for_stream(1, MediaKind::Movie, "7"), None);
        st.on_edit("news");
        st.accept(st.seq, vec![b, a]);
        rebuilt(&mut st);
        assert_eq!(st.cursor_for_stream(2, MediaKind::Live, "7"), Some(0));
        st.on_edit("news");
        st.accept(st.seq, vec![sized(1, "7", "News", MediaKind::Live)]);
        rebuilt(&mut st);
        assert_eq!(st.cursor_for_stream(2, MediaKind::Live, "7"), None);
    }

    #[test]
    fn hidden_stream_is_not_resolved() {
        let mut st = PaletteState::default();
        st.on_edit("x");
        let mut r = sized(1, "7", "X", MediaKind::Movie);
        r.hidden = true;
        st.accept(st.seq, vec![r]);
        rebuilt(&mut st);
        assert_eq!(st.cursor_for_stream(1, MediaKind::Movie, "7"), None);
    }

    #[test]
    fn stale_results_after_reedit_are_rejected() {
        let mut st = PaletteState::default();
        st.on_edit("ab");
        let old = st.seq;
        st.on_edit("ab");
        assert!(!st.accept(old, vec![sized(1, "7", "AB", MediaKind::Live)]));
        rebuilt(&mut st);
        assert_eq!(st.cursor_for_stream(1, MediaKind::Live, "7"), None);
    }

    #[test]
    fn categories_are_capped() {
        let mut st = PaletteState::default();
        st.on_edit("c");
        let list: Vec<_> = (0..20).map(|i| cat(&format!("c{i}"))).collect();
        let cats = vec![(MediaKind::Live, list)];
        let names = HashMap::new();
        let ctx = PaletteCtx {
            tab: MediaKind::Live,
            profiles: &[],
            sources: &[],
            categories: &cats,
            names: &names,
        };
        let n = st
            .rebuild(&ctx)
            .iter()
            .filter(|r| r.kind == RowKind::Category)
            .count();
        assert_eq!(n, MAX_CATEGORIES);
    }

    #[test]
    fn empty_query_lists_all_actions_only() {
        let mut st = PaletteState::default();
        let names = HashMap::new();
        let ctx = PaletteCtx {
            tab: MediaKind::Live,
            profiles: &[],
            sources: &[],
            categories: &[],
            names: &names,
        };
        let rows = st.rebuild(&ctx);
        assert_eq!(rows.len(), actions(&[]).len());
        assert!(rows.iter().all(|r| r.kind == RowKind::Action));
    }
}

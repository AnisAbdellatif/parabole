//! Picking a guide channel by hand for the open guide's stream.
use super::view::OpenGuide;
use crate::db::Db;
use crate::model::{GuideId, SourceId};
use crate::worker::Command;
use anyhow::Result;

const MIN_CHARS: usize = 2;
const LIMIT: usize = 50;

/// A manual stream → guide-channel link to store.
pub struct Link {
    pub source: SourceId,
    pub key: String,
    pub guide: GuideId,
    pub channel: String,
}

impl Link {
    pub fn save(&self, db: &Db) -> Result<()> {
        db.set_manual_link(self.source, &self.key, self.guide, &self.channel)
    }

    /// Worker job that loads the newly linked guide.
    pub fn command(&self) -> Command {
        Command::RefreshEpg(self.guide)
    }
}

/// Removes a manual link; the worker then relinks automatically.
pub fn unlink(db: &Db, source: SourceId, key: &str) -> Result<()> {
    db.clear_manual_link(source, key)
}

pub fn unlink_command() -> Command {
    Command::RelinkEpg
}

impl OpenGuide {
    pub fn start_pick(&mut self) {
        self.picking = true;
        self.hits.clear();
    }

    pub fn cancel_pick(&mut self) {
        self.picking = false;
    }

    /// Searches guide channels for `text`; stores the hits and returns their labels.
    pub fn search(&mut self, db: &Db, text: &str) -> Result<Vec<String>> {
        let text = text.trim();
        let rows = if text.chars().count() < MIN_CHARS {
            Vec::new()
        } else {
            db.search_guide_channels(text, LIMIT)?
        };
        let labels = rows.iter().map(hit_label).collect();
        self.hits = rows.into_iter().map(|(id, _, ch, _)| (id, ch)).collect();
        Ok(labels)
    }

    /// The link for hit `i`, if it exists.
    pub fn picked(&self, i: usize) -> Option<Link> {
        let (guide, channel) = self.hits.get(i).cloned()?;
        Some(Link {
            source: self.source,
            key: self.key.clone(),
            guide,
            channel,
        })
    }
}

fn hit_label((_, guide, ch, name): &(GuideId, String, String, String)) -> String {
    format!("{name} — {guide} ({ch})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StreamRow;

    fn open() -> OpenGuide {
        let mut g = OpenGuide::new(&StreamRow {
            id: 1,
            source_id: 7,
            media: crate::model::MediaKind::Live,
            key: "k".into(),
            name: "n".into(),
            num: None,
            logo: None,
            favorite: false,
            hidden: false,
            missing: false,
            progress: None,
            resume_episode: None,
        });
        g.hits = vec![(3, "a.example".into()), (4, "b.example".into())];
        g
    }

    #[test]
    fn short_query_clears_hits_without_db_hit() {
        let db = Db::open_in_memory().unwrap();
        let mut g = open();
        assert!(g.search(&db, " a ").unwrap().is_empty());
        assert!(g.hits.is_empty());
    }

    #[test]
    fn picked_maps_index_to_link() {
        let g = open();
        let l = g.picked(1).unwrap();
        assert_eq!((l.source, l.key.as_str(), l.guide), (7, "k", 4));
        assert_eq!(l.channel, "b.example");
        assert!(g.picked(2).is_none());
    }

    #[test]
    fn start_pick_clears_hits_cancel_keeps_them() {
        let mut g = open();
        g.cancel_pick();
        assert!(!g.picking);
        g.start_pick();
        assert!(g.picking && g.hits.is_empty());
    }

    #[test]
    fn label_format() {
        let l = hit_label(&(1, "Guide".into(), "ch.id".into(), "Name".into()));
        assert_eq!(l, "Name — Guide (ch.id)");
    }
}

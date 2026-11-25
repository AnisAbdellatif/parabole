//! The series page: seasons, episodes, watched marks, and what to show for them.
use super::effect::{Then, WriteJob};
use super::info_store::InfoKey;
use super::row_menu::MenuItem;
use crate::db::Db;
use crate::db::progress::{Watch, classify};
use crate::model::{MediaKind, ProfileId, Season, Source, SourceId, SourceKind, StreamRow};
use crate::worker::{Command, SeriesCtx, episode_key};
use std::collections::HashMap;
use std::sync::Arc;

pub struct SeriesState {
    source: SourceId,
    key: String,
    title: String,
    loading: bool,
    seasons: Vec<Season>,
    season: usize,
    /// Episode to start as soon as the seasons arrive (Continue watching).
    autoplay: Option<String>,
    /// Watched fraction by history key (`ep:<id>`), refreshed periodically.
    progress: HashMap<String, f32>,
}

/// What `SeriesState::loaded` wants done.
#[derive(Debug, PartialEq)]
pub enum Loaded {
    /// The answer is for another series than the open one.
    Stale,
    /// Seasons are in; play `autoplay` first if set.
    Ready { autoplay: Option<String> },
    /// Close the page and show this text.
    Failed(String),
}

pub struct EpisodeRow {
    pub id: String,
    /// "E3", or empty when the provider gave no number.
    pub num: String,
    pub title: String,
    /// Only while partly watched.
    pub progress: f32,
    pub watched: bool,
}

pub struct SeasonView {
    pub label: String,
    /// Entry ids are `season:<index>`.
    pub menu: Vec<MenuItem>,
    pub episodes: Vec<EpisodeRow>,
}

pub struct SeriesView {
    pub title: String,
    pub loading: bool,
    pub empty: bool,
    pub info_key: InfoKey,
    /// None while the seasons are missing or the picked one is out of range.
    pub season: Option<SeasonView>,
}

fn season_name(se: &Season) -> String {
    if se.name.is_empty() {
        format!("Season {}", se.number)
    } else {
        se.name.clone()
    }
}

impl SeriesState {
    /// Err is the text to show: episode lists exist only for Xtream sources.
    pub fn open(sources: &[Source], row: &StreamRow) -> Result<Self, &'static str> {
        let xtream = sources
            .iter()
            .any(|s| s.id == row.source_id && s.kind == SourceKind::Xtream);
        if !xtream {
            return Err("Episode lists need an Xtream source");
        }
        Ok(Self {
            source: row.source_id,
            key: row.key.clone(),
            title: row.name.clone(),
            loading: true,
            seasons: Vec::new(),
            season: 0,
            autoplay: row.resume_episode.as_ref().map(|e| e.id.clone()),
            progress: HashMap::new(),
        })
    }

    pub fn load_command(&self) -> Command {
        Command::LoadSeries {
            source: self.source,
            key: self.key.clone(),
        }
    }

    pub fn info_key(&self) -> InfoKey {
        (self.source, MediaKind::Series, self.key.clone())
    }

    pub fn loaded(
        &mut self,
        source: SourceId,
        key: &str,
        result: Result<Vec<Season>, String>,
    ) -> Loaded {
        if self.source != source || self.key != key {
            return Loaded::Stale;
        }
        self.loading = false;
        match result {
            Ok(seasons) => {
                self.seasons = seasons;
                Loaded::Ready {
                    autoplay: self.autoplay.take(),
                }
            }
            Err(e) => Loaded::Failed(format!("Could not load series: {e}")),
        }
    }

    fn ctx(&self) -> SeriesCtx {
        SeriesCtx {
            key: self.key.clone(),
            title: self.title.clone(),
            seasons: Arc::new(self.seasons.clone()),
        }
    }

    pub fn play_command(&self, profile: ProfileId, episode_id: &str) -> Option<Command> {
        self.ctx().play_command(profile, self.source, episode_id)
    }

    /// Marks an episode (un)watched; on success the Trakt mirror is told too.
    pub fn watched_job(&self, profile: ProfileId, episode_id: &str, watched: bool) -> WriteJob {
        let (source, series_key) = (self.source, self.key.clone());
        let key = episode_key(episode_id);
        let found = crate::episodes::find(&self.seasons, episode_id);
        let label = found.map_or_else(String::new, |(s, e)| crate::episodes::label(s, e));
        let trakt = found.and_then(|(season, ep)| Some((season.number, ep.episode_num?)));
        let command = trakt.map(|(season, number)| {
            Box::new(Command::TraktHistory {
                profile,
                source,
                series_key: series_key.clone(),
                season,
                number,
                watched,
            })
        });
        WriteJob::new(Then::SeriesWatched(command), move |db| {
            if watched {
                db.record_episode_watch(profile, source, &key, &label, &series_key)?;
            }
            db.set_watched(profile, source, MediaKind::Series, &key, watched)
        })
    }

    /// Re-reads the watched fractions; true when they changed.
    pub fn refresh_progress(&mut self, db: &Db, profile: ProfileId) -> bool {
        match db.episode_progress(profile, self.source) {
            Ok(map) if self.progress != map => {
                self.progress = map;
                true
            }
            _ => false,
        }
    }

    /// Picks a season by menu id; true when `id` was one.
    pub fn pick_season(&mut self, id: &str) -> bool {
        let Some(i) = id.strip_prefix("season:").and_then(|n| n.parse().ok()) else {
            return false;
        };
        self.season = i;
        true
    }

    /// Id of the episode at row `i` of the shown season, and whether it counts as watched.
    pub fn episode_at(&self, i: i32) -> Option<(String, bool)> {
        let ep = self
            .seasons
            .get(self.season)?
            .episodes
            .get(usize::try_from(i).ok()?)?;
        let p = self.progress.get(&episode_key(&ep.id)).copied();
        Some((ep.id.clone(), classify(p) == Watch::Watched))
    }

    pub fn view(&self) -> SeriesView {
        let season = self.seasons.get(self.season).map(|season| SeasonView {
            label: season_name(season),
            menu: self
                .seasons
                .iter()
                .enumerate()
                .map(|(i, se)| {
                    let mark = if i == self.season { "✓ " } else { "    " };
                    MenuItem::item(format!("season:{i}"), format!("{mark}{}", season_name(se)))
                })
                .collect(),
            episodes: season
                .episodes
                .iter()
                .map(|ep| {
                    let p = self.progress.get(&episode_key(&ep.id)).copied();
                    EpisodeRow {
                        id: ep.id.clone(),
                        num: ep.episode_num.map(|n| format!("E{n}")).unwrap_or_default(),
                        title: ep.title.clone(),
                        progress: if classify(p) == Watch::Partial {
                            p.unwrap_or(0.0)
                        } else {
                            0.0
                        },
                        watched: classify(p) == Watch::Watched,
                    }
                })
                .collect(),
        });
        SeriesView {
            title: self.title.clone(),
            loading: self.loading,
            empty: !self.loading && self.seasons.is_empty(),
            info_key: self.info_key(),
            season,
        }
    }
}

#[cfg(test)]
#[path = "series_tests.rs"]
mod tests;

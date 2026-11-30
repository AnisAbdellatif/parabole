//! Sports tab state and what it shows. The UI owns timers and widgets, and copies `SportsView`.
use super::filter::{self, Status};
use super::rows::{self, ChannelText, RowText};
use crate::model::{Match, MatchStatus, ProviderStatus};
use crate::sports::registry::{SPORTS, Sport};
use crate::worker::sports_settings::SportsSettings;
use crate::worker::{Command, SportsUpdate};
use chrono::TimeZone;
use std::collections::BTreeSet;
use std::fmt::Display;

const SOON_S: i64 = 60;
const LATE_S: i64 = 3 * 3600;
/// Refresh even when nothing is happening: late scores, new fixtures, day rollover.
const IDLE_S: i64 = 5 * 60;

pub struct SportsState {
    pub settings: SportsSettings,
    sport: String,
    matches: Vec<Match>,
    providers: Vec<ProviderStatus>,
    loading: bool,
    updated_at: Option<i64>,
    selected: Option<String>,
    search: String,
    day: i64,
    status: Status,
    /// Folded competitions, by name; kept across days and refreshes for the session.
    collapsed: BTreeSet<String>,
}

/// What a worker update did to the state.
#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    /// Belonged to another sport; `reload` when it was the last one of its load.
    Ignored {
        reload: bool,
    },
    Applied,
}

/// Everything the Sports tab displays.
pub struct SportsView {
    pub sport_names: Vec<String>,
    pub sport_index: i32,
    pub rows: Vec<RowText>,
    /// Index of the selected row, -1 for none.
    pub cursor: i32,
    pub detail_title: String,
    pub detail_sub: String,
    pub channels: Vec<ChannelText>,
    pub status: String,
    pub filter: i32,
    pub live_count: i32,
    pub day_label: String,
    pub can_prev: bool,
    pub can_next: bool,
    pub day_enabled: bool,
    pub empty_text: String,
}

/// Any live match, or one about to start or that should have started recently.
pub fn wants_tick(matches: &[Match], now: i64) -> bool {
    matches.iter().any(|m| match m.status {
        MatchStatus::Live { .. } => true,
        MatchStatus::Upcoming => m.kickoff_utc <= now + SOON_S && m.kickoff_utc >= now - LATE_S,
        MatchStatus::Finished { .. } => false,
    })
}

impl SportsState {
    pub fn new(settings: SportsSettings) -> Self {
        Self {
            settings,
            sport: "football".into(),
            matches: Vec::new(),
            providers: Vec::new(),
            loading: false,
            updated_at: None,
            selected: None,
            search: String::new(),
            day: 0,
            status: Status::All,
            collapsed: BTreeSet::new(),
        }
    }

    fn query(&self) -> filter::Query<'_> {
        filter::Query {
            search: &self.search,
            day: self.day,
            status: self.status,
        }
    }

    /// Registry sports the user turned on, in registry order.
    pub fn enabled(&self) -> Vec<&'static Sport> {
        SPORTS
            .iter()
            .copied()
            .filter(|s| self.settings.sports.iter().any(|id| id == s.id))
            .collect()
    }

    /// The stored sport if still enabled, else the first enabled one.
    pub fn current(&self) -> String {
        let on = self.enabled();
        on.iter()
            .find(|s| s.id == self.sport)
            .or(on.first())
            .map_or_else(|| self.sport.clone(), |s| s.id.to_string())
    }

    /// Makes `id` the current sport and drops what belonged to the old one; filter and day stay.
    fn switch_to(&mut self, id: String) {
        self.sport = id;
        self.matches.clear();
        self.providers.clear();
        self.selected = None;
        self.updated_at = None;
        self.search.clear();
    }

    /// Visible matches; a folded section keeps only its first match, which carries the header.
    fn shown<Tz: TimeZone>(&self, now: i64, tz: &Tz) -> Vec<&Match> {
        let q = self.query();
        let mut headed = BTreeSet::new();
        filter::visible(&self.matches, &q, now, tz)
            .into_iter()
            .filter(|m| {
                !self.collapsed.contains(&m.competition)
                    || headed.insert(filter::group(m, q.searching(), now, tz))
            })
            .collect()
    }

    /// Folds or unfolds the section of the `i`-th shown row.
    pub fn toggle_section<Tz: TimeZone>(&mut self, i: i32, now: i64, tz: &Tz) {
        let comp = usize::try_from(i)
            .ok()
            .and_then(|i| self.shown(now, tz).get(i).map(|m| m.competition.clone()));
        if let Some(c) = comp
            && !self.collapsed.remove(&c)
        {
            self.collapsed.insert(c);
        }
    }

    pub fn wants_tick(&self, now: i64) -> bool {
        wants_tick(&self.matches, now) || self.updated_at.is_none_or(|t| now - t >= IDLE_S)
    }

    pub fn select_row<Tz: TimeZone>(&mut self, i: i32, now: i64, tz: &Tz) {
        let key = usize::try_from(i)
            .ok()
            .and_then(|i| self.shown(now, tz).get(i).map(|m| m.key.clone()));
        self.selected = key;
    }

    /// Switches to the `i`-th enabled sport; false when there is none.
    pub fn pick_sport(&mut self, i: i32) -> bool {
        let on = self.enabled();
        let Some(s) = usize::try_from(i).ok().and_then(|i| on.get(i)) else {
            return false;
        };
        let id = s.id.to_string();
        self.switch_to(id);
        true
    }

    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
    }

    pub fn set_filter(&mut self, i: i32) {
        self.status = Status::from_index(i);
    }

    pub fn step_day(&mut self, d: i32) {
        self.day = (self.day + i64::from(d)).clamp(filter::FIRST_DAY, filter::LAST_DAY);
    }

    /// Stores new settings; true when the current sport changed (the search box must be cleared).
    pub fn apply_settings(&mut self, s: SportsSettings) -> bool {
        self.settings = s;
        let cur = self.current();
        let switched = cur != self.sport;
        if switched {
            self.switch_to(cur);
        }
        switched
    }

    pub fn on_update(&mut self, u: SportsUpdate, now: i64) -> Update {
        if u.sport != self.current() {
            return Update::Ignored { reload: u.done };
        }
        self.matches = u.matches;
        if !u.providers.is_empty() {
            self.providers = u.providers;
        }
        if u.done {
            self.loading = false;
            self.updated_at = Some(now);
        }
        if let Some(k) = &self.selected
            && !self.matches.iter().any(|m| &m.key == k)
        {
            self.selected = None;
        }
        Update::Applied
    }

    /// Marks the state loading and returns the worker job for the current sport.
    pub fn request(&mut self) -> Command {
        self.loading = true;
        Command::Sports {
            sport: self.current(),
            langs: self.settings.langs.clone(),
        }
    }

    pub fn view<Tz: TimeZone>(&self, now: i64, tz: &Tz) -> SportsView
    where
        Tz::Offset: Display,
    {
        let langs = &self.settings.langs;
        let shown = self.shown(now, tz);
        let q = self.query();
        let pos = self
            .selected
            .as_ref()
            .and_then(|k| shown.iter().position(|m| &m.key == k));
        let folded = |i: &usize| self.collapsed.contains(&shown[*i].competition);
        let (detail_title, detail_sub, channels) = pos
            .filter(|i| !folded(i))
            .map_or_else(Default::default, |i| rows::details(shown[i], langs, tz));
        let on = self.enabled();
        let cur = self.current();
        SportsView {
            sport_names: on.iter().map(|s| s.name.to_string()).collect(),
            sport_index: on.iter().position(|s| s.id == cur).map_or(0, |i| i as i32),
            rows: rows::rows(&shown, langs, &self.collapsed, q.searching(), now, tz),
            cursor: pos.map_or(-1, |i| i as i32),
            detail_title,
            detail_sub,
            channels,
            status: rows::status(&self.providers, self.loading, self.updated_at, tz),
            filter: self.status.index(),
            live_count: self.matches.iter().filter(|m| filter::is_live(m)).count() as i32,
            day_label: rows::day_label(self.day, now, tz),
            can_prev: self.day > filter::FIRST_DAY,
            can_next: self.day < filter::LAST_DAY,
            day_enabled: !q.searching() && self.status != Status::Live,
            empty_text: self.empty_text(q.searching()),
        }
    }

    fn empty_text(&self, searching: bool) -> String {
        if self.matches.is_empty() {
            rows::empty_text(self.loading).to_string()
        } else if searching {
            format!("No match for “{}”.", self.search.trim())
        } else if self.status == Status::Live {
            "No live events right now.".to_string()
        } else {
            rows::empty_text(false).to_string()
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

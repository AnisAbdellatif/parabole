//! Provider and online details of streams: fetched once per key, and what state each key is in.
use super::meta_fields;
use crate::model::{MediaInfo, MediaKind, Meta, Source, SourceId, SourceKind, StreamRow};
use crate::worker::Command;
use std::collections::{HashMap, HashSet};

pub type InfoKey = (SourceId, MediaKind, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoState {
    /// Nothing asked yet (or the source has no details).
    Idle,
    Loading,
    /// Provider or online details are there.
    Ready,
    Failed,
}

impl InfoState {
    /// The series page shows the panel only once it has content.
    pub fn ready_only(self) -> Self {
        if self == Self::Ready {
            self
        } else {
            Self::Idle
        }
    }
}

/// The details window's subject.
pub struct Open {
    pub key: InfoKey,
    pub title: String,
    pub logo: Option<String>,
}

pub struct InfoViewData {
    pub state: InfoState,
    pub fields: Vec<(&'static str, String)>,
    /// Online poster, else the provider's cover, else `fallback_poster`.
    pub poster_url: Option<String>,
}

/// Per-session cache of fetched details plus the currently open window.
#[derive(Default)]
pub struct InfoStore {
    cache: HashMap<InfoKey, MediaInfo>,
    loading: HashSet<InfoKey>,
    failed: HashSet<InfoKey>,
    /// Online details per key; `None` once looked up without a match.
    meta: HashMap<InfoKey, Option<Meta>>,
    meta_loading: HashSet<InfoKey>,
    pub open: Option<Open>,
}

impl InfoStore {
    pub fn cached(&self, key: &InfoKey) -> Option<&MediaInfo> {
        self.cache.get(key)
    }

    /// `LoadInfo` once per key; only Xtream sources have details.
    pub fn request(&mut self, sources: &[Source], key: &InfoKey) -> Option<Command> {
        let xtream = sources
            .iter()
            .any(|s| s.id == key.0 && s.kind == SourceKind::Xtream);
        (xtream && !self.cache.contains_key(key) && self.loading.insert(key.clone())).then(|| {
            Command::LoadInfo {
                source: key.0,
                media: key.1,
                key: key.2.clone(),
            }
        })
    }

    /// `LoadMeta` once per movie/series key, for every source kind.
    pub fn request_meta(&mut self, key: &InfoKey) -> Option<Command> {
        let wanted = matches!(key.1, MediaKind::Movie | MediaKind::Series);
        (wanted && !self.meta.contains_key(key) && self.meta_loading.insert(key.clone())).then(
            || Command::LoadMeta {
                source: key.0,
                media: key.1,
                key: key.2.clone(),
            },
        )
    }

    pub fn meta_loaded(&mut self, key: InfoKey, meta: Option<Meta>) {
        self.meta_loading.remove(&key);
        self.meta.insert(key, meta);
    }

    /// Forgets every online lookup so the next open asks again.
    pub fn forget_meta(&mut self) {
        self.meta.clear();
    }

    /// Opens the details window on `row`.
    pub fn open_row(&mut self, row: &StreamRow) -> InfoKey {
        let key = (row.source_id, row.media, row.key.clone());
        self.open = Some(Open {
            key: key.clone(),
            title: row.name.clone(),
            logo: row.logo.clone(),
        });
        key
    }

    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    /// Stores the answer; an error text to show when the lookup failed.
    pub fn loaded(&mut self, key: InfoKey, result: Result<MediaInfo, String>) -> Option<String> {
        self.loading.remove(&key);
        match result {
            Ok(info) => {
                self.cache.insert(key, info);
                None
            }
            Err(e) => {
                // cache an empty entry so the window stops waiting and no retry loop starts
                self.failed.insert(key.clone());
                self.cache.insert(key, MediaInfo::default());
                Some(format!("Could not load details: {e}"))
            }
        }
    }

    /// A poster finished loading: whether any info view shows it.
    pub fn poster_shown(&self, url: &str) -> bool {
        self.cache.values().any(|i| i.cover.as_deref() == Some(url))
            || self
                .meta
                .values()
                .flatten()
                .any(|m| m.poster.as_deref() == Some(url))
            || self.open.as_ref().and_then(|o| o.logo.as_deref()) == Some(url)
    }

    /// Forgets the open key's failed lookup so it can be requested again.
    pub fn retry(&mut self) -> Option<InfoKey> {
        let key = self.open.as_ref()?.key.clone();
        self.cache.remove(&key);
        self.failed.remove(&key);
        Some(key)
    }

    pub fn state(&self, key: &InfoKey) -> InfoState {
        let provider = self.cache.get(key).filter(|_| !self.failed.contains(key));
        let meta = self.meta.get(key).and_then(Option::as_ref);
        if provider.is_some() || meta.is_some() {
            InfoState::Ready
        } else if self.loading.contains(key) || self.meta_loading.contains(key) {
            InfoState::Loading
        } else if self.failed.contains(key) {
            InfoState::Failed
        } else {
            InfoState::Idle
        }
    }

    /// `fallback_poster` is used when neither the online details nor the provider have a cover.
    pub fn view(&self, key: &InfoKey, fallback_poster: Option<&str>) -> InfoViewData {
        let provider = self.cache.get(key).filter(|_| !self.failed.contains(key));
        let meta = self.meta.get(key).and_then(Option::as_ref);
        let poster_url = meta
            .and_then(|m| m.poster.as_deref())
            .or(provider.and_then(|i| i.cover.as_deref()))
            .or(fallback_poster)
            .map(str::to_owned);
        InfoViewData {
            state: self.state(key),
            fields: meta_fields::fields(provider, meta, key.1),
            poster_url,
        }
    }
}

#[cfg(test)]
#[path = "info_store_tests.rs"]
mod tests;

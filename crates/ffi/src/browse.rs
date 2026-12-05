//! Browse queries and favorite mutations on `ParaboleCore`.
use crate::core::ParaboleCore;
use crate::error::{CoreError, scrub};
use crate::types::{CategoryItem, MediaKind, StreamItem, StreamPage};
use parabole_core::app::state::Sel;
use parabole_core::db::Db;
use parabole_core::epg::format::now_secs;
use parabole_core::epg::view::now_next_for;
use parabole_core::model::{self, StreamRow};
use std::sync::mpsc;
use std::time::Duration;

fn map_streams(db: &Db, rows: Vec<StreamRow>) -> Vec<StreamItem> {
    let epg = now_next_for(db, &rows, now_secs());
    rows.into_iter()
        .map(|r| {
            let (now, next) = epg
                .get(&r.id)
                .map(|n| {
                    (
                        Some(n.now.title.clone()),
                        n.next.as_ref().map(|p| p.title.clone()),
                    )
                })
                .unwrap_or((None, None));
            StreamItem::from_row(r, now, next)
        })
        .collect()
}

fn interleave<T>(a: Vec<T>, b: Vec<T>, limit: usize) -> Vec<T> {
    let mut a = a.into_iter();
    let mut b = b.into_iter();
    let mut out = Vec::with_capacity(limit);
    while out.len() < limit {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) => {
                out.push(x);
                if out.len() < limit {
                    out.push(y);
                }
            }
            (Some(x), None) => out.push(x),
            (None, Some(y)) => out.push(y),
            (None, None) => break,
        }
    }
    out
}

#[uniffi::export]
impl ParaboleCore {
    pub fn categories(
        &self,
        source: i64,
        media: MediaKind,
    ) -> Result<Vec<CategoryItem>, CoreError> {
        self.with_core(|c| {
            let rows =
                c.db.categories(c.profile(), Some(source), media.into(), false)?;
            Ok(rows.into_iter().map(CategoryItem::from).collect())
        })
    }

    /// Makes this category the list that `PlaySession::channel_step` and numeric zap walk.
    pub fn select_category(
        &self,
        source: i64,
        media: MediaKind,
        category_key: String,
    ) -> Result<(), CoreError> {
        self.with_core(|c| {
            c.state.tab = media.into();
            c.state.source = None;
            c.state.sel = Some(Sel::Category(source, category_key));
            Ok(())
        })
    }

    pub fn streams(
        &self,
        source: i64,
        media: MediaKind,
        category_key: String,
        offset: i64,
        limit: i64,
    ) -> Result<StreamPage, CoreError> {
        let offset_i64 = offset.max(0);
        let offset_u = usize::try_from(offset_i64).unwrap_or(usize::MAX);
        let limit_u = limit.clamp(1, 500) as usize;
        self.with_core(|c| {
            let (rows, total) = c.db.streams_in_category_page(
                c.profile(),
                source,
                media.into(),
                &category_key,
                false,
                offset_u,
                limit_u,
            )?;
            Ok(StreamPage {
                rows: map_streams(&c.db, rows),
                total: total as i64,
                offset: offset_i64,
            })
        })
    }

    pub fn favorites(
        &self,
        media: MediaKind,
        offset: i64,
        limit: i64,
    ) -> Result<StreamPage, CoreError> {
        let offset_i64 = offset.max(0);
        let offset_u = usize::try_from(offset_i64).unwrap_or(usize::MAX);
        let limit_u = limit.clamp(1, 500) as usize;
        self.with_core(|c| {
            let all = c.db.favorites(c.profile(), media.into())?;
            let total = all.len() as i64;
            let page: Vec<_> = all.into_iter().skip(offset_u).take(limit_u).collect();
            Ok(StreamPage {
                rows: map_streams(&c.db, page),
                total,
                offset: offset_i64,
            })
        })
    }

    pub fn recent(&self, media: MediaKind, limit: i64) -> Result<Vec<StreamItem>, CoreError> {
        let limit_u = limit.clamp(1, 500) as usize;
        self.with_core(|c| {
            let rows = c.db.recent(c.profile(), media.into(), limit_u)?;
            Ok(map_streams(&c.db, rows))
        })
    }

    pub fn continue_watching(&self, limit: i64) -> Result<Vec<StreamItem>, CoreError> {
        let limit_u = limit.clamp(1, 500) as usize;
        self.with_core(|c| {
            let profile = c.profile();
            let movies =
                c.db.continue_watching(profile, model::MediaKind::Movie, limit_u)?;
            let series =
                c.db.continue_watching(profile, model::MediaKind::Series, limit_u)?;
            let rows = interleave(movies, series, limit_u);
            Ok(rows.into_iter().map(StreamItem::from).collect())
        })
    }

    pub fn set_favorite(&self, stream_id: i64, on: bool) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.with_core(|c| {
            let info = c.db.play_info(stream_id).map_err(|_| CoreError::NotFound)?;
            let profile = c.profile();
            c.writer.run(move |db| {
                let _ = tx.send(
                    db.set_favorite(profile, info.source_id, info.media, &info.key, on)
                        .map_err(|e| format!("{e:#}")),
                );
            });
            Ok(())
        })?;
        rx.recv_timeout(Duration::from_secs(30))
            .map_err(|_| CoreError::Storage {
                detail: "database busy, favorite change may still apply".into(),
            })?
            .map_err(|e| CoreError::Storage { detail: scrub(&e) })
    }
}

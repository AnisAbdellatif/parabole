//! Which rows the zap carousel and the docked channel pane list.
use crate::model::{MediaKind, StreamRow};
use std::ops::Range;

/// Carousel rows shown on each side of the current one.
const SPAN: isize = 2;
/// Rows the docked pane lists on each side of the playing one.
const PANE_SPAN: usize = 25;

/// Position of the row with this stream id.
pub fn position_of(
    id: i64,
    count: usize,
    row: impl Fn(usize) -> Option<StreamRow>,
) -> Option<usize> {
    (0..count).find(|&i| row(i).is_some_and(|r| r.id == id))
}

/// List indices the carousel shows around `center` (wrapping), and whether each is the centre.
/// A side is dropped when the list is too short to show it without repeating a row.
pub fn indices(center: usize, n: usize) -> Vec<(usize, bool)> {
    let n = n as isize;
    (-SPAN..=SPAN)
        .filter(|d| n > 2 * d.abs())
        .map(|d| ((center as isize + d).rem_euclid(n) as usize, d == 0))
        .collect()
}

/// List rows around `center` for the pane: up to `PANE_SPAN` each side, no wrap.
fn pane_window(center: usize, n: usize) -> Range<usize> {
    center.saturating_sub(PANE_SPAN)..(center + PANE_SPAN + 1).min(n)
}

pub struct Pane {
    pub rows: Vec<StreamRow>,
    /// Index of the playing row in `rows`, -1 for none.
    pub current: i32,
}

/// The pane's channels around the playing one (no series rows); empty when nothing live plays.
pub fn pane_rows(playing: Option<i64>, n: usize, row: impl Fn(usize) -> Option<StreamRow>) -> Pane {
    let rows: Vec<StreamRow> = playing
        .and_then(|id| position_of(id, n, &row))
        .map(|c| {
            pane_window(c, n)
                .filter_map(&row)
                .filter(|r| r.media != MediaKind::Series)
                .collect()
        })
        .unwrap_or_default();
    let current = rows
        .iter()
        .position(|r| Some(r.id) == playing)
        .map_or(-1, |p| p as i32);
    Pane { rows, current }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, media: MediaKind) -> StreamRow {
        StreamRow {
            id,
            source_id: 1,
            media,
            key: id.to_string(),
            name: format!("c{id}"),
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
    fn pane_window_caps_each_side() {
        assert_eq!(pane_window(100, 500), 75..126);
        assert_eq!(pane_window(3, 500), 0..29);
        assert_eq!(pane_window(98, 100), 73..100);
        assert_eq!(pane_window(0, 1), 0..1);
    }

    #[test]
    fn indices_wrap_and_shrink_on_short_lists() {
        let at = |c, n| {
            indices(c, n)
                .into_iter()
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        };
        assert_eq!(at(0, 10), [8, 9, 0, 1, 2]);
        assert_eq!(at(9, 10), [7, 8, 9, 0, 1]);
        assert_eq!(at(1, 4), [0, 1, 2]);
        assert_eq!(at(0, 2), [0]);
        assert!(at(0, 0).is_empty());
        assert_eq!(indices(4, 10).iter().filter(|(_, c)| *c).count(), 1);
    }

    #[test]
    fn pane_skips_series_and_marks_the_playing_row() {
        let rows = [
            row(1, MediaKind::Live),
            row(2, MediaKind::Series),
            row(3, MediaKind::Live),
        ];
        let get = |i: usize| rows.get(i).cloned();
        let p = pane_rows(Some(3), 3, get);
        assert_eq!(p.rows.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(p.current, 1);
        let none = pane_rows(None, 3, get);
        assert!(none.rows.is_empty());
        assert_eq!(none.current, -1);
        assert!(pane_rows(Some(99), 3, get).rows.is_empty());
    }
}

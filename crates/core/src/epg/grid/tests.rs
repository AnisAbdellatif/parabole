use super::*;

fn prog(start: i64, stop: i64, title: &str) -> Programme {
    Programme {
        channel: "c".into(),
        start,
        stop,
        title: title.into(),
        descr: None,
    }
}

const W: Window = Window {
    from: 1000,
    to: 1000 + SPAN,
};

fn row(id: i64, missing: bool) -> StreamRow {
    StreamRow {
        id,
        source_id: 1,
        media: crate::model::MediaKind::Live,
        key: format!("k{id}"),
        name: format!("Ch {id}"),
        num: None,
        logo: None,
        favorite: false,
        hidden: false,
        missing,
        progress: None,
        resume_episode: None,
    }
}

#[test]
fn clips_to_window_edges() {
    let b = blocks(
        &[
            prog(0, 1000 + 1800, "a"),
            prog(W.to - 900, W.to + 5000, "b"),
        ],
        W,
        0,
    );
    assert_eq!((b[0].start, b[0].width), (0.0, 1800.0 / SPAN as f32));
    assert_eq!(
        (b[1].start, b[1].width),
        (9900.0 / SPAN as f32, 900.0 / SPAN as f32)
    );
}

#[test]
fn exact_boundaries_are_excluded() {
    let b = blocks(
        &[prog(0, W.from, "before"), prog(W.to, W.to + 60, "after")],
        W,
        0,
    );
    assert!(b.is_empty());
}

#[test]
fn gaps_stay_empty_and_overlaps_are_trimmed() {
    let b = blocks(
        &[
            prog(W.from + 3600, W.from + 5400, "late"),
            prog(W.from, W.from + 1800, "first"),
            prog(W.from + 900, W.from + 2700, "overlap"),
        ],
        W,
        0,
    );
    let titles: Vec<_> = b.iter().map(|x| x.title.as_str()).collect();
    assert_eq!(titles, ["first", "overlap", "late"]);
    assert_eq!(b[1].start, b[0].start + b[0].width);
    assert!(b[1].start + b[1].width <= b[2].start);
    assert!(b[2].start > 0.3);
}

#[test]
fn invalid_programmes_and_blank_titles() {
    let b = blocks(
        &[
            prog(5000, 5000, "zero"),
            prog(6000, 5000, "neg"),
            prog(2000, 3000, " "),
        ],
        W,
        0,
    );
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].title, "Untitled");
    assert!(b[0].label.starts_with("Untitled, "));
}

#[test]
fn airing_block_is_marked() {
    let b = blocks(&[prog(1000, 2000, "a"), prog(2000, 3000, "b")], W, 2000);
    assert_eq!((b[0].now, b[1].now), (false, true));
    assert!(b[1].label.ends_with(", on now"));
}

#[test]
fn now_marker_only_inside_window() {
    assert_eq!(now_marker(W, W.from), Some(0.0));
    assert_eq!(now_marker(W, W.from + SPAN / 2), Some(0.5));
    assert_eq!(now_marker(W, W.to), None);
    assert_eq!(now_marker(W, W.from - 1), None);
}

#[test]
fn windows_start_on_a_local_half_hour_and_chain() {
    for now in [0, 1_700_000_123, 1_711_846_800, 1_730_000_000] {
        let (cur, later) = (window(now, false), window(now, true));
        assert!(cur.from <= now && now - cur.from < HALF_HOUR);
        assert_eq!((cur.to - cur.from, later.from), (SPAN, cur.to));
        let min = hm(cur.from).split_off(3);
        assert!(min == "00" || min == "30", "{min}");
    }
}

#[test]
fn ticks_cover_the_window() {
    let t = ticks(window(1_700_000_000, false));
    assert_eq!(t.len(), 6);
    assert_eq!(t[0].pos, 0.0);
    assert!(t.windows(2).all(|p| p[1].pos > p[0].pos && p[1].pos < 1.0));
    assert!(t.iter().filter(|x| x.major).count() >= 2);
}

#[test]
fn missing_rows_are_unavailable_and_uncovered_rows_say_so() {
    let sched = vec![prog(1000, 2000, "x")];
    let gone = grid_row(&row(1, true), Some(&sched), W, 0);
    assert!(!gone.available && gone.blocks.is_empty() && gone.note.starts_with("Unavailable"));
    let none = grid_row(&row(2, false), None, W, 0);
    assert!(none.available && none.note == "No guide data for this time");
    let ok = grid_row(&row(3, false), Some(&sched), W, 0);
    assert!(ok.note.is_empty() && ok.blocks.len() == 1);
}

#[test]
fn pages_clamp_and_caption() {
    assert_eq!(
        page_span(0, 5),
        Span {
            page: 0,
            pages: 1,
            start: 0,
            end: 0
        }
    );
    let s = page_span(85, 9);
    assert_eq!((s.page, s.pages, s.start, s.end), (2, 3, 80, 85));
    assert_eq!(range_caption(s, 85), "81–85 of 85");
    assert_eq!(range_caption(page_span(0, 0), 0), "No channels");
    assert_eq!(page_span(40, 0).pages, 1);
    assert_eq!(page_span(41, 1).end, 41);
}

#[test]
fn load_page_batches_one_query() {
    let db = Db::open_in_memory().unwrap();
    let out = load_page(&db, &[row(1, false), row(2, true)], W, 0).unwrap();
    assert_eq!(out.len(), 2);
    assert!(out[0].blocks.is_empty() && !out[1].available);
}

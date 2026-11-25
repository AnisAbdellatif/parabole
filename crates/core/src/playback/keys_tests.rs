use super::KeyAction as A;
use super::PlayerKey as K;
use super::*;

fn ctx() -> KeyCtx {
    KeyCtx {
        focused: true,
        ..Default::default()
    }
}

fn row(id: i64, num: Option<i64>, media: MediaKind) -> StreamRow {
    StreamRow {
        id,
        source_id: 1,
        media,
        key: id.to_string(),
        name: format!("c{id}"),
        num,
        logo: None,
        favorite: false,
        hidden: false,
        missing: false,
        progress: None,
        resume_episode: None,
    }
}

#[test]
fn cmd_keys_zap_and_go_live_and_swallow_the_rest() {
    let cmd = KeyCtx { cmd: true, ..ctx() };
    assert_eq!(map_key(&cmd, K::Up), Some(A::Zap(-1)));
    assert_eq!(map_key(&cmd, K::Down), Some(A::Zap(1)));
    assert_eq!(map_key(&cmd, K::Char('L')), Some(A::GoLive));
    assert_eq!(map_key(&cmd, K::Char('m')), None);
    assert_eq!(map_key(&cmd, K::Char('5')), None);
}

#[test]
fn page_keys_need_focus() {
    assert_eq!(map_key(&ctx(), K::PageUp), Some(A::Zap(-1)));
    assert_eq!(map_key(&ctx(), K::PageDown), Some(A::Zap(1)));
    assert_eq!(map_key(&KeyCtx::default(), K::PageUp), None);
}

#[test]
fn digits_and_the_number_buffer() {
    assert_eq!(map_key(&ctx(), K::Char('7')), Some(A::ZapDigit('7')));
    assert_eq!(map_key(&KeyCtx::default(), K::Char('7')), None);
    let typing = KeyCtx {
        typing_number: true,
        ..KeyCtx::default()
    };
    assert_eq!(map_key(&typing, K::Escape), Some(A::ZapCancel));
    assert_eq!(map_key(&typing, K::Return), Some(A::ZapCommit));
    assert_eq!(map_key(&KeyCtx::default(), K::Return), None);
}

#[test]
fn previous_channel_works_unfocused_and_blocks_later_keys() {
    let prev = KeyCtx {
        has_prev_channel: true,
        ..KeyCtx::default()
    };
    assert_eq!(map_key(&prev, K::Backspace), Some(A::PrevChannel));
    assert_eq!(map_key(&prev, K::Char('l')), Some(A::PrevChannel));
    assert_eq!(map_key(&ctx(), K::Char('l')), None);
}

#[test]
fn escape_leaves_fullscreen_before_mini() {
    let both = KeyCtx {
        fullscreen: true,
        mini: true,
        ..KeyCtx::default()
    };
    assert_eq!(map_key(&both, K::Escape), Some(A::LeaveFullscreen));
    let mini = KeyCtx {
        mini: true,
        ..KeyCtx::default()
    };
    assert_eq!(map_key(&mini, K::Escape), Some(A::LeaveMini));
    assert_eq!(map_key(&ctx(), K::Escape), None);
}

#[test]
fn focused_player_keys() {
    let c = ctx();
    assert_eq!(map_key(&c, K::Char(' ')), Some(A::TogglePause));
    assert_eq!(map_key(&c, K::Char('M')), Some(A::ToggleMute));
    assert_eq!(map_key(&c, K::Char('p')), Some(A::ToggleMini));
    assert_eq!(map_key(&c, K::Char('i')), Some(A::ToggleStats));
    assert_eq!(map_key(&c, K::Char('f')), Some(A::ToggleFullscreen));
    assert_eq!(map_key(&c, K::Left), Some(A::Seek(-SEEK_S)));
    assert_eq!(map_key(&c, K::Right), Some(A::Seek(SEEK_S)));
    assert_eq!(map_key(&c, K::Up), Some(A::Volume(VOL_STEP)));
    assert_eq!(map_key(&c, K::Down), Some(A::Volume(-VOL_STEP)));
    assert_eq!(map_key(&c, K::Char('x')), None);
    let mini = KeyCtx { mini: true, ..c };
    assert_eq!(map_key(&mini, K::Char('f')), None);
    assert_eq!(map_key(&KeyCtx::default(), K::Char(' ')), None);
}

#[test]
fn clamps() {
    assert_eq!(seek_target(5.0, 100.0, -10.0), 0.0);
    assert_eq!(seek_target(95.0, 100.0, 10.0), 100.0);
    assert_eq!(volume_target(128.0, 5.0), VOL_MAX);
    assert_eq!(volume_target(2.0, -5.0), 0.0);
    assert_eq!(seek_from_frac(2.0, 50.0), 50.0);
    assert_eq!(volume_from_frac(-1.0), 0.0);
    assert_eq!(volume_from_frac(1.0), VOL_MAX);
}

#[test]
fn help_differs_for_live_and_vod() {
    let live = help(true, "⌘");
    assert!(live.iter().any(|r| r.keys == "⌘L" && r.action == "Go live"));
    assert!(live.iter().all(|r| r.keys != "← →"));
    let vod = help(false, "Ctrl+");
    assert_eq!(vod[1].keys, "← →");
    assert_eq!(vod[1].action, "Seek ±10 s");
    assert!(vod.iter().all(|r| r.action != "Go live"));
}

#[test]
fn neighbor_wraps_and_skips_series() {
    let rows = [
        row(1, None, MediaKind::Live),
        row(2, None, MediaKind::Series),
        row(3, None, MediaKind::Live),
    ];
    let get = |i: usize| rows.get(i).cloned();
    let id = |r: Option<(usize, StreamRow)>| r.map(|(i, r)| (i, r.id));
    assert_eq!(id(neighbor_row(1, 1, 3, get)), Some((2, 3)));
    assert_eq!(id(neighbor_row(3, 1, 3, get)), Some((0, 1)));
    assert_eq!(id(neighbor_row(1, -1, 3, get)), Some((2, 3)));
    assert_eq!(id(neighbor_row(9, 1, 3, get)), None);
    let single = |i: usize| (i == 0).then(|| row(1, None, MediaKind::Live));
    assert_eq!(id(neighbor_row(1, 1, 1, single)), Some((0, 1)));
}

#[test]
fn number_lookup_by_num_or_position() {
    let numbered = [
        row(1, Some(10), MediaKind::Live),
        row(2, Some(20), MediaKind::Movie),
        row(3, None, MediaKind::Live),
    ];
    let get = |i: usize| numbered.get(i).cloned();
    assert_eq!(row_for_number(10, 3, get).map(|(i, _)| i), Some(0));
    assert!(row_for_number(20, 3, get).is_none());
    assert!(row_for_number(2, 3, get).is_none());
    let plain = [row(1, None, MediaKind::Live), row(2, None, MediaKind::Live)];
    let get = |i: usize| plain.get(i).cloned();
    assert_eq!(
        row_for_number(2, 2, get).map(|(i, r)| (i, r.id)),
        Some((1, 2))
    );
    assert!(row_for_number(0, 2, get).is_none());
    assert!(row_for_number(3, 2, get).is_none());
}

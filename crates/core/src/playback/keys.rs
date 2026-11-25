//! Player keyboard shortcuts: key → action, seek/volume maths, help rows and channel-zap row lookups.
use crate::model::{MediaKind, StreamRow};

pub const SEEK_S: f64 = 10.0;
pub const VOL_STEP: f64 = 5.0;
/// Volume slider range.
pub const VOL_MAX: f64 = 130.0;

/// A key as the UI parsed it: named keys, or the single character it typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerKey {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Escape,
    Return,
    Backspace,
    Char(char),
}

/// State the mapping depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyCtx {
    /// Control or Cmd held.
    pub cmd: bool,
    /// Fullscreen, mini player or pointer over the video: plain keys are for the player.
    pub focused: bool,
    pub fullscreen: bool,
    pub mini: bool,
    /// Digits of a channel number are being typed.
    pub typing_number: bool,
    pub has_prev_channel: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyAction {
    /// Channel up (-1) or down (+1).
    Zap(isize),
    GoLive,
    ZapDigit(char),
    ZapCancel,
    ZapCommit,
    PrevChannel,
    LeaveFullscreen,
    LeaveMini,
    TogglePause,
    ToggleMute,
    ToggleMini,
    ToggleStats,
    ToggleFullscreen,
    Seek(f64),
    Volume(f64),
}

/// None: the key is not for the player.
pub fn map_key(ctx: &KeyCtx, key: PlayerKey) -> Option<KeyAction> {
    use KeyAction as A;
    use PlayerKey as K;
    let is_l = matches!(key, K::Char('l' | 'L'));
    if ctx.cmd && key == K::Up || ctx.focused && key == K::PageUp {
        return Some(A::Zap(-1));
    }
    if ctx.cmd && key == K::Down || ctx.focused && key == K::PageDown {
        return Some(A::Zap(1));
    }
    if ctx.cmd && is_l {
        return Some(A::GoLive);
    }
    if ctx.cmd {
        return None;
    }
    if ctx.focused
        && let K::Char(c) = key
        && c.is_ascii_digit()
    {
        return Some(A::ZapDigit(c));
    }
    if ctx.typing_number {
        match key {
            K::Escape => return Some(A::ZapCancel),
            K::Return => return Some(A::ZapCommit),
            _ => {}
        }
    }
    if key == K::Backspace || is_l {
        return ctx.has_prev_channel.then_some(A::PrevChannel);
    }
    if key == K::Escape && (ctx.fullscreen || ctx.mini) {
        return Some(if ctx.fullscreen {
            A::LeaveFullscreen
        } else {
            A::LeaveMini
        });
    }
    if !ctx.focused {
        return None;
    }
    match key {
        K::Char(' ') => Some(A::TogglePause),
        K::Char('m' | 'M') => Some(A::ToggleMute),
        K::Char('p' | 'P') => Some(A::ToggleMini),
        K::Char('i' | 'I') => Some(A::ToggleStats),
        K::Char('f' | 'F') if !ctx.mini => Some(A::ToggleFullscreen),
        K::Left => Some(A::Seek(-SEEK_S)),
        K::Right => Some(A::Seek(SEEK_S)),
        K::Up => Some(A::Volume(VOL_STEP)),
        K::Down => Some(A::Volume(-VOL_STEP)),
        _ => None,
    }
}

/// Seek target `delta` seconds from `pos`, kept inside the file.
pub fn seek_target(pos: f64, duration: f64, delta: f64) -> f64 {
    (pos + delta).clamp(0.0, duration)
}

pub fn volume_target(current: f64, delta: f64) -> f64 {
    (current + delta).clamp(0.0, VOL_MAX)
}

/// Seek bar fraction (0..1) to seconds.
pub fn seek_from_frac(frac: f32, duration: f64) -> f64 {
    f64::from(frac.clamp(0.0, 1.0)) * duration
}

/// Volume slider fraction (0..1) to mpv volume.
pub fn volume_from_frac(frac: f32) -> f64 {
    f64::from(frac.clamp(0.0, 1.0)) * VOL_MAX
}

pub struct HelpRow {
    pub keys: String,
    pub action: String,
}

/// Shortcut help rows; keep in step with `map_key`. `mod_label` is "⌘" or "Ctrl+".
pub fn help(live: bool, mod_label: &str) -> Vec<HelpRow> {
    let m = mod_label;
    let mut rows = vec![
        ("Space".to_string(), "Play / pause".to_string()),
        ("↑ ↓".into(), format!("Volume ±{VOL_STEP}")),
        ("M".into(), "Mute".into()),
        ("F".into(), "Fullscreen".into()),
        ("P".into(), "Mini player".into()),
        ("I".into(), "Stats".into()),
        ("Esc".into(), "Leave fullscreen / mini".into()),
    ];
    if live {
        rows.extend([
            ("PgUp PgDn".into(), "Channel up / down".into()),
            (format!("{m}↑ {m}↓"), "Channel up / down".into()),
            ("0–9 Enter".into(), "Channel by number".into()),
            ("L".into(), "Previous channel".into()),
            (format!("{m}L"), "Go live".into()),
        ]);
    } else {
        rows.insert(1, ("← →".into(), format!("Seek ±{SEEK_S} s")));
    }
    rows.into_iter()
        .map(|(keys, action)| HelpRow { keys, action })
        .collect()
}

/// Next row `step` away from the playing one in a list of `n` rows (wraps, skips series rows).
pub fn neighbor_row(
    playing: i64,
    step: isize,
    n: usize,
    row: impl Fn(usize) -> Option<StreamRow>,
) -> Option<(usize, StreamRow)> {
    let n = n as isize;
    let at = (0..n as usize).position(|i| row(i).is_some_and(|r| r.id == playing))? as isize;
    (1..=n)
        .map(|d| (at + step * d).rem_euclid(n) as usize)
        .filter_map(|i| row(i).map(|r| (i, r)))
        .find(|(_, r)| r.media != MediaKind::Series)
}

/// Live row for channel number `num`: by its number, or by 1-based position when no row has one.
pub fn row_for_number(
    num: i64,
    count: usize,
    row: impl Fn(usize) -> Option<StreamRow>,
) -> Option<(usize, StreamRow)> {
    let numbered = (0..count).any(|i| row(i).is_some_and(|r| r.num.is_some()));
    let at = if numbered {
        (0..count).find(|&i| row(i).is_some_and(|r| r.num == Some(num)))?
    } else {
        usize::try_from(num.checked_sub(1)?).ok()?
    };
    row(at)
        .filter(|r| r.media == MediaKind::Live)
        .map(|r| (at, r))
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;

//! `PlayerApi` control callbacks and fullscreen/mini window modes.
use super::super::state::{SlintApp, with_app};
use super::super::{AppWindow, PlayerApi};
use super::{pip, playback, sync};
use parabole_core::playback::keys::{seek_from_frac, volume_from_frac};
use parabole_core::player::TrackKind;
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;
use std::rc::Rc;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(50);
const PIP_EXIT_WAIT: Duration = Duration::from_millis(120);
const FULLSCREEN_EXIT_CAP: Duration = Duration::from_millis(1500);

pub fn connect(win: &AppWindow) {
    let api = win.global::<PlayerApi>();
    api.on_toggle_pause(|| {
        with_app(|a| {
            if let Some(c) = a.player.core.as_mut() {
                let paused = c.state().paused;
                c.set_paused(!paused);
            }
            sync::push(a);
        });
    });
    api.on_seek(|frac| {
        with_app(|a| {
            if let Some(c) = a.player.core.as_ref()
                && let Some(d) = c.state().duration
            {
                c.seek_to(seek_from_frac(frac, d));
            }
        });
    });
    api.on_set_volume(|frac| {
        with_app(|a| {
            if let Some(c) = a.player.core.as_mut() {
                c.set_volume(volume_from_frac(frac));
            }
            sync::push(a);
        });
    });
    api.on_toggle_mute(|| with_app(toggle_mute).unwrap_or_default());
    api.on_select_audio(|id| select(TrackKind::Audio, id));
    api.on_select_sub(|id| select(TrackKind::Sub, id));
    api.on_stop(|| with_app(playback::stop_embedded).unwrap_or_default());
    api.on_toggle_fullscreen(|| with_app(toggle_fullscreen).unwrap_or_default());
    api.on_toggle_mini(|| with_app(toggle_mini).unwrap_or_default());
    api.on_toggle_stats(|| with_app(toggle_stats).unwrap_or_default());
    api.on_toggle_dock(|| {
        if let Some(w) = with_app(|a| a.win.upgrade()).flatten() {
            let api = w.global::<PlayerApi>();
            api.set_dock_bottom(!api.get_dock_bottom());
        }
    });
    api.on_go_live(|| {
        with_app(playback::go_live);
    });
    api.on_next_cancel(|| {
        with_app(|a| playback::autonext_choice(a, false));
    });
    api.on_next_now(|| {
        with_app(|a| playback::autonext_choice(a, true));
    });
}

pub fn toggle_mute(a: &mut SlintApp) {
    if let Some(c) = a.player.core.as_mut() {
        let muted = c.state().muted;
        c.set_muted(!muted);
    }
    sync::push(a);
}

pub fn toggle_stats(a: &mut SlintApp) {
    if let Some(w) = a.win.upgrade() {
        let api = w.global::<PlayerApi>();
        api.set_show_stats(!api.get_show_stats());
    }
    sync::push(a);
}

fn select(kind: TrackKind, id: i32) {
    with_app(|a| {
        if let Some(c) = a.player.core.as_ref() {
            c.select_track(kind, (id >= 0).then_some(i64::from(id)));
        }
    });
}

pub fn toggle_fullscreen(a: &mut SlintApp) {
    set_fullscreen(a, !a.player.fullscreen);
}

pub fn toggle_mini(a: &mut SlintApp) {
    set_mini(a, !a.player.mini);
}

/// macOS: borderless cover-the-screen window (no space-switch animation, so no stale surface size).
fn apply_fullscreen(w: &AppWindow, on: bool) {
    #[cfg(target_os = "macos")]
    {
        use slint::winit_030::winit::platform::macos::WindowExtMacOS;
        let r = w
            .window()
            .with_winit_window(|ww| ww.set_simple_fullscreen(on));
        if r == Some(true) {
            return;
        }
    }
    w.window().set_fullscreen(on);
}

pub fn set_fullscreen(a: &mut SlintApp, on: bool) {
    let from_pip = on && a.player.mini;
    if on && a.player.mini {
        // PiP restores the geometry saved before it; keep it for the next PiP
        let keep = a.player.windowed.clone();
        set_mini(a, false);
        a.player.windowed = keep;
    } else if on && let Some(w) = a.win.upgrade() {
        a.player.windowed = Some(pip::save(&w));
    }
    a.player.fullscreen = on;
    if let Some(w) = a.win.upgrade() {
        // the window system may re-enter callbacks, so apply after this borrow ends
        let weak = w.as_weak();
        // shortcut: fixed wait lets the frameless-to-framed restore finish before the window is saved and
        // covered (else it keeps a stale size); upgrade to a size-settled check like `apply_when_windowed`
        let delay = if from_pip {
            PIP_EXIT_WAIT
        } else {
            Duration::ZERO
        };
        slint::Timer::single_shot(delay, move || {
            if let Some(w) = weak.upgrade() {
                apply_fullscreen(&w, on);
            }
        });
    }
    sync::push(a);
}

pub fn set_mini(a: &mut SlintApp, on: bool) {
    if on == a.player.mini {
        return;
    }
    let from_fullscreen = on && a.player.fullscreen;
    if from_fullscreen {
        set_fullscreen(a, false);
    }
    a.player.mini = on;
    if let Some(w) = a.win.upgrade() {
        if on && !from_fullscreen {
            a.player.windowed = Some(pip::save(&w));
        }
        let restore = if on { None } else { a.player.windowed.take() };
        a.player.mini_timer = None;
        if from_fullscreen {
            a.player.mini_timer = Some(apply_when_windowed(&w, on, restore));
        } else {
            apply_mini(&w, on, restore);
        }
    }
    sync::push(a);
}

fn apply_mini(w: &AppWindow, on: bool, restore: Option<pip::Geometry>) {
    match (on, restore) {
        (true, _) => pip::enter(w),
        (false, Some(geometry)) => pip::restore(w, &geometry),
        (false, None) => {}
    }
}

/// Waits for the fullscreen-exit animation: runs `apply_mini` once the window is out of
/// fullscreen and its size left the fullscreen size and stopped changing, or after `FULLSCREEN_EXIT_CAP`.
fn apply_when_windowed(
    w: &AppWindow,
    on: bool,
    restore: Option<pip::Geometry>,
) -> Rc<slint::Timer> {
    let timer = Rc::new(slint::Timer::default());
    let (weak, handle) = (w.as_weak(), Rc::downgrade(&timer));
    let (mut restore, mut last, mut waited) = (restore, None, Duration::ZERO);
    // macOS may drop the fullscreen flag before the shrink animation starts
    let full = w.window().size();
    timer.start(slint::TimerMode::Repeated, POLL, move || {
        let Some(w) = weak.upgrade() else {
            return;
        };
        let size = w.window().size();
        waited += POLL;
        let settled = !w.window().is_fullscreen() && size != full && last == Some(size);
        last = Some(size);
        if settled || waited >= FULLSCREEN_EXIT_CAP {
            if let Some(t) = handle.upgrade() {
                t.stop();
            }
            apply_mini(&w, on, restore.take());
        }
    });
    timer
}

/// Called when the session ends: back to the normal window.
pub fn leave_special_modes(a: &mut SlintApp) {
    if a.player.fullscreen {
        set_fullscreen(a, false);
    }
    set_mini(a, false);
}

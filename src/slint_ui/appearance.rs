//! Pushes the stored `Appearance` into the Slint `Theme` global.
use super::{AppWindow, Theme};
use parabole_core::settings::appearance::DENSITIES;
pub use parabole_core::settings::appearance::{ACCENTS, Appearance};
use slint::{Color, ComponentHandle};

pub fn apply(ap: &Appearance, win: &AppWindow) {
    let a = ap.clamped();
    let (c1, c2) = ACCENTS[a.accent as usize];
    let t = win.global::<Theme>();
    #[cfg(target_os = "macos")]
    t.set_font(".SF NS".into());
    t.set_accent(rgb(c1));
    t.set_accent_2(rgb(c2));
    t.set_mode(a.mode as i32);
    t.set_density(DENSITIES[a.density as usize]);
    t.set_radius_scale(a.radius_scale);
    t.set_font_scale(a.font_scale);
    t.set_reduce_motion(a.reduce_motion);
}

pub fn rgb(v: u32) -> Color {
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

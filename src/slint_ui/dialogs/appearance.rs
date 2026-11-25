//! Appearance settings tab: edits apply live to `Theme` and are saved to the UI state file.
use super::AppWindow;
use crate::slint_ui::AppearanceApi;
use crate::slint_ui::appearance::{ACCENTS, Appearance, rgb};
use crate::slint_ui::state::{SlintApp, with_app};
use slint::{Color, ComponentHandle, ModelRc, VecModel};

/// Applies `f` to the stored appearance, then applies it live and saves it.
pub fn commit(a: &mut SlintApp, f: impl FnOnce(&mut Appearance)) {
    update(a, f, true);
}

fn update(a: &mut SlintApp, f: impl FnOnce(&mut Appearance), save: bool) {
    let mut ap = a.core.state.appearance.clone();
    f(&mut ap);
    a.core.state.appearance = ap.clamped();
    if let Some(w) = a.win.upgrade() {
        crate::slint_ui::appearance::apply(&a.core.state.appearance, &w);
    }
    if save {
        let res = a.core.state.save(&a.core.state_path);
        a.report(res);
    }
}

fn from_api(a: &mut SlintApp, save: bool) {
    let Some(w) = a.win.upgrade() else { return };
    let api = w.global::<AppearanceApi>();
    update(
        a,
        |s| {
            s.accent = api.get_accent().clamp(0, 255) as u8;
            s.mode = api.get_mode().clamp(0, 255) as u8;
            s.density = api.get_density().clamp(0, 255) as u8;
            s.radius_scale = api.get_radius();
            s.font_scale = api.get_font();
            s.reduce_motion = api.get_reduce_motion();
        },
        save,
    );
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<AppearanceApi>();
    api.on_changed(|| {
        with_app(|a| from_api(a, true));
    });
    api.on_live(|| {
        with_app(|a| from_api(a, false));
    });
}

impl SlintApp {
    pub(super) fn load_appearance_dialog(&mut self) {
        let Some(w) = self.win.upgrade() else { return };
        let ap = self.core.state.appearance.clamped();
        let api = w.global::<AppearanceApi>();
        let swatches: Vec<Color> = ACCENTS.iter().map(|(c, _)| rgb(*c)).collect();
        api.set_swatches(ModelRc::new(VecModel::from(swatches)));
        api.set_accent(ap.accent.into());
        api.set_mode(ap.mode.into());
        api.set_density(ap.density.into());
        api.set_radius(ap.radius_scale);
        api.set_font(ap.font_scale);
        api.set_reduce_motion(ap.reduce_motion);
    }
}

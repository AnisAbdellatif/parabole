//! App state held on the UI thread: the UI-free `AppCore` plus what only this window needs.
use super::images::Images;
use super::stream_model::StreamModel;
use super::{AppWindow, ToastItem};
use parabole_core::app::AppCore;
use std::cell::RefCell;
use std::rc::Rc;

pub struct SlintApp {
    pub core: AppCore,
    pub win: slint::Weak<AppWindow>,
    pub streams: Rc<StreamModel>,
    pub search_timer: slint::Timer,
    pub toasts: Rc<slint::VecModel<ToastItem>>,
    pub toast_timer: slint::Timer,
    pub images: Rc<Images>,
    pub player: super::player::PlayerArea,
    pub browse: super::browse::BrowseArea,
    pub palette: super::palette::PaletteArea,
    pub sports: super::sports::SportsArea,
    pub epg: super::epg::EpgArea,
}

thread_local! {
    pub static APP: RefCell<Option<SlintApp>> = const { RefCell::new(None) };
}

/// Runs `f` on the app state; None before init (or when re-entered).
pub fn with_app<R>(f: impl FnOnce(&mut SlintApp) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

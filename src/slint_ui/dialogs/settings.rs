//! Settings dialog (mirrors `ui/settings_view.rs`).
use super::{AppWindow, DialogApi};
use crate::slint_ui::CheckItem;
use crate::slint_ui::state::{SlintApp, with_app};
use parabole_core::player::PlayerKind;
use parabole_core::settings::form::{
    self, Choice, SettingsForm, detect_text, kind_at, kind_index, kind_index_opt, kind_names,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

fn check_items(list: &[Choice]) -> ModelRc<CheckItem> {
    let items: Vec<CheckItem> = list
        .iter()
        .map(|c| CheckItem {
            code: c.code.as_str().into(),
            name: c.name.as_str().into(),
            checked: c.checked,
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn choices(model: ModelRc<CheckItem>) -> Vec<Choice> {
    model
        .iter()
        .map(|c| Choice {
            code: c.code.to_string(),
            name: c.name.to_string(),
            checked: c.checked,
        })
        .collect()
}

fn read_form(api: &DialogApi<'_>) -> SettingsForm {
    SettingsForm {
        default: kind_at(i64::from(api.get_set_default())).unwrap_or(PlayerKind::Mpv),
        live_player: kind_at(i64::from(api.get_set_live()) - 1),
        movie_player: kind_at(i64::from(api.get_set_movie()) - 1),
        episode_player: kind_at(i64::from(api.get_set_episode()) - 1),
        low_latency: api.get_set_low_latency(),
        catchup: api.get_set_catchup(),
        live_ok: api.get_set_live_ok().into(),
        mpv_path: api.get_set_mpv_path().into(),
        vlc_path: api.get_set_vlc_path().into(),
        template: api.get_set_template().into(),
        mpv_args: api.get_set_mpv_args().into(),
        sports_enabled: api.get_set_sports(),
        langs: choices(api.get_sports_langs()),
        sports: choices(api.get_sports_list()),
        imdb: api.get_set_imdb(),
        trakt_scrobble: api.get_set_trakt_scrobble(),
    }
}

impl SlintApp {
    pub(super) fn load_settings_dialog(&mut self, tab: i32) {
        self.load_appearance_dialog();
        let Some(w) = self.win.upgrade() else { return };
        let f = SettingsForm::load(&self.core.db, self.profile());
        let api = w.global::<DialogApi>();
        api.set_settings_tab(tab);
        api.set_set_sports(f.sports_enabled);
        api.set_set_imdb(f.imdb);
        api.set_set_trakt_scrobble(f.trakt_scrobble);
        api.set_sports_langs(check_items(&f.langs));
        api.set_sports_list(check_items(&f.sports));
        let names: Vec<SharedString> = kind_names().into_iter().map(Into::into).collect();
        let mut opt = vec![SharedString::from("Default")];
        opt.extend(names.iter().cloned());
        api.set_player_kinds(ModelRc::new(VecModel::from(names)));
        api.set_player_kinds_opt(ModelRc::new(VecModel::from(opt)));
        api.set_set_default(kind_index(&f.default) as i32);
        api.set_set_live(kind_index_opt(&f.live_player) as i32);
        api.set_set_movie(kind_index_opt(&f.movie_player) as i32);
        api.set_set_episode(kind_index_opt(&f.episode_player) as i32);
        api.set_set_low_latency(f.low_latency);
        api.set_set_catchup(f.catchup);
        api.set_set_live_ok(f.live_ok.into());
        api.set_set_mpv_path(f.mpv_path.into());
        api.set_set_vlc_path(f.vlc_path.into());
        api.set_set_template(f.template.into());
        api.set_set_mpv_args(f.mpv_args.into());
        api.set_set_detected("".into());
        self.push_guides();
        super::trakt::load(self);
        super::updates::load(self);
    }

    fn save_settings_dialog(&mut self) -> Result<(), String> {
        let w = self.win.upgrade().ok_or("window gone")?;
        let f = read_form(&w.global::<DialogApi>());
        let (player, sports) = form::validate(&f)?;
        let imdb_changed = form::apply(&self.core.db, self.profile(), &f, &player, &sports)?;
        crate::slint_ui::sports::apply_settings(self, sports);
        if imdb_changed {
            // forget lookups made under the old setting so the next open asks again
            self.core.browse.info.forget_meta();
        }
        Ok(())
    }
}

fn toggle(model: ModelRc<CheckItem>, i: i32) {
    let Ok(i) = usize::try_from(i) else { return };
    if let Some(mut l) = model.row_data(i) {
        l.checked = !l.checked;
        model.set_row_data(i, l);
    }
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<DialogApi>();
    api.on_settings_detect(|| {
        with_app(|a| {
            if let Some(w) = a.win.upgrade() {
                w.global::<DialogApi>()
                    .set_set_detected(detect_text().into());
            }
        });
    });
    api.on_sport_toggled(|i| {
        with_app(|a| {
            if let Some(w) = a.win.upgrade() {
                toggle(w.global::<DialogApi>().get_sports_list(), i);
            }
        });
    });
    api.on_sports_lang_toggled(|i| {
        with_app(|a| {
            if let Some(w) = a.win.upgrade() {
                toggle(w.global::<DialogApi>().get_sports_langs(), i);
            }
        });
    });
    api.on_settings_save(|| {
        with_app(|a| match a.save_settings_dialog() {
            Ok(()) => a.close_dialog(),
            Err(e) => a.toast(e),
        });
    });
}

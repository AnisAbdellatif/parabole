//! Settings dialog form: load from storage, validate, save.
use crate::db::Db;
use crate::model::ProfileId;
use crate::player::{PlayerKind, PlayerSettings, find_binary};
use crate::sports::lang::LANGUAGES;
use crate::sports::registry::SPORTS;
use crate::worker::sports_settings::{self, SportsSettings};
use crate::worker::trakt::store;
use crate::worker::{meta, player_settings};
use std::path::PathBuf;

/// One checkbox row (language or sport).
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub code: String,
    pub name: String,
    pub checked: bool,
}

#[derive(Clone, Debug)]
pub struct SettingsForm {
    pub default: PlayerKind,
    pub live_player: Option<PlayerKind>,
    pub movie_player: Option<PlayerKind>,
    pub episode_player: Option<PlayerKind>,
    pub low_latency: bool,
    pub catchup: bool,
    pub live_ok: String,
    pub mpv_path: String,
    pub vlc_path: String,
    pub template: String,
    pub mpv_args: String,
    pub sports_enabled: bool,
    pub langs: Vec<Choice>,
    pub sports: Vec<Choice>,
    pub imdb: bool,
    pub trakt_scrobble: bool,
}

pub fn kind_label(kind: &PlayerKind) -> &'static str {
    match kind {
        PlayerKind::Embedded => "Built-in player",
        PlayerKind::Mpv => "mpv",
        PlayerKind::Vlc => "VLC",
        PlayerKind::Custom => "Custom command",
    }
}

pub fn kind_names() -> Vec<&'static str> {
    PlayerKind::selectable().iter().map(kind_label).collect()
}

/// Position of `kind` among the selectable players.
pub fn kind_index(kind: &PlayerKind) -> usize {
    PlayerKind::selectable()
        .iter()
        .position(|k| k == kind)
        .unwrap_or(0)
}

/// 0 is "Default" (None), otherwise the selectable kind at `i - 1`.
pub fn kind_index_opt(kind: &Option<PlayerKind>) -> usize {
    kind.as_ref().map_or(0, |k| kind_index(k) + 1)
}

pub fn kind_at(i: i64) -> Option<PlayerKind> {
    PlayerKind::selectable()
        .into_iter()
        .nth(usize::try_from(i).ok()?)
}

/// Whole seconds without a trailing ".0".
pub fn live_ok_text(secs: f64) -> String {
    format!("{secs}")
}

/// Accepts "3", "2.5" and "2,5".
pub fn parse_live_ok(text: &str) -> Result<f64, String> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .map_err(|_| "Live delay must be a number of seconds".to_string())
}

/// Where mpv and VLC were found, as one line.
pub fn detect_text() -> String {
    let defaults = PlayerSettings::default();
    let found = |kind| {
        find_binary(&kind, &defaults).map_or("not found".to_string(), |p| p.display().to_string())
    };
    format!(
        "mpv: {} · VLC: {}",
        found(PlayerKind::Mpv),
        found(PlayerKind::Vlc)
    )
}

fn path_text(p: &Option<PathBuf>) -> String {
    p.as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn opt_path(s: &str) -> Option<PathBuf> {
    let s = s.trim();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

impl SettingsForm {
    pub fn load(db: &Db, profile: ProfileId) -> Self {
        let s = player_settings::load(db);
        let f = sports_settings::load(db);
        let langs = LANGUAGES.iter().map(|l| Choice {
            code: l.code.into(),
            name: l.name.into(),
            checked: f.langs.iter().any(|c| c == l.code),
        });
        let sports = SPORTS.iter().map(|s| Choice {
            code: s.id.into(),
            name: s.name.into(),
            checked: f.sports.iter().any(|c| c == s.id),
        });
        Self {
            default: s.default.clone(),
            live_player: s.live_player.clone(),
            movie_player: s.movie_player.clone(),
            episode_player: s.episode_player.clone(),
            low_latency: s.live_low_latency,
            catchup: s.live_catchup,
            live_ok: live_ok_text(s.live_ok()),
            mpv_path: path_text(&s.mpv_path),
            vlc_path: path_text(&s.vlc_path),
            template: s.custom_template.clone(),
            mpv_args: shlex::try_join(s.mpv_args.iter().map(String::as_str)).unwrap_or_default(),
            sports_enabled: f.enabled,
            langs: langs.collect(),
            sports: sports.collect(),
            imdb: meta::enabled(db),
            trakt_scrobble: store::scrobble_enabled(db, profile),
        }
    }
}

fn checked(list: &[Choice]) -> Vec<String> {
    (list.iter())
        .filter(|c| c.checked)
        .map(|c| c.code.clone())
        .collect()
}

/// Turns the form into settings, or the message to show the user.
pub fn validate(form: &SettingsForm) -> Result<(PlayerSettings, SportsSettings), String> {
    let mpv_args = shlex::split(&form.mpv_args).ok_or("Unbalanced quotes in mpv args")?;
    let live_ok_s = parse_live_ok(&form.live_ok)?;
    let player = PlayerSettings {
        default: form.default.clone(),
        live_player: form.live_player.clone(),
        movie_player: form.movie_player.clone(),
        episode_player: form.episode_player.clone(),
        live_low_latency: form.low_latency,
        live_catchup: form.catchup,
        live_ok_s,
        mpv_path: opt_path(&form.mpv_path),
        vlc_path: opt_path(&form.vlc_path),
        custom_template: form.template.trim().to_string(),
        mpv_args,
    };
    let sports = SportsSettings {
        enabled: form.sports_enabled,
        langs: checked(&form.langs),
        sports: checked(&form.sports),
    };
    if sports.enabled && sports.sports.is_empty() {
        return Err("Pick at least one sport".into());
    }
    if sports.enabled && sports.langs.is_empty() {
        return Err("Pick at least one language for the Sports tab".into());
    }
    Ok((player, sports))
}

/// Saves validated settings; true when the IMDb switch changed (callers drop cached lookups).
pub fn apply(
    db: &Db,
    profile: ProfileId,
    form: &SettingsForm,
    player: &PlayerSettings,
    sports: &SportsSettings,
) -> Result<bool, String> {
    let err = |e: anyhow::Error| format!("{e:#}");
    player_settings::save(db, player).map_err(err)?;
    sports_settings::save(db, sports).map_err(err)?;
    let imdb_changed = form.imdb != meta::enabled(db);
    if imdb_changed {
        meta::set_enabled(db, form.imdb).map_err(err)?;
    }
    store::set_scrobble_enabled(db, profile, form.trakt_scrobble).map_err(err)?;
    Ok(imdb_changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> SettingsForm {
        let db = Db::open_in_memory().unwrap();
        SettingsForm::load(&db, 1)
    }

    fn pick(list: &mut [Choice], code: &str) {
        for c in list {
            c.checked = c.code == code;
        }
    }

    #[test]
    fn live_ok_text_round_trips() {
        assert_eq!(live_ok_text(3.0), "3");
        assert_eq!(live_ok_text(2.5), "2.5");
        assert_eq!(parse_live_ok("3"), Ok(3.0));
        assert_eq!(parse_live_ok(" 2,5 "), Ok(2.5));
        assert!(parse_live_ok("x").is_err());
    }

    #[test]
    fn defaults_validate() {
        let (p, s) = validate(&form()).unwrap();
        assert_eq!(p, PlayerSettings::default());
        assert!(!s.enabled);
    }

    #[test]
    fn sports_need_a_sport_and_a_language_when_enabled() {
        let mut f = form();
        f.sports_enabled = true;
        f.sports.iter_mut().for_each(|c| c.checked = false);
        assert_eq!(validate(&f).unwrap_err(), "Pick at least one sport");
        pick(&mut f.sports, "football");
        f.langs.iter_mut().for_each(|c| c.checked = false);
        assert!(validate(&f).unwrap_err().contains("language"));
        pick(&mut f.langs, "en");
        assert!(validate(&f).is_ok());
        f.sports_enabled = false;
        f.langs.iter_mut().for_each(|c| c.checked = false);
        assert!(validate(&f).is_ok());
    }

    #[test]
    fn mpv_args_quotes_and_delay_are_checked() {
        let mut f = form();
        f.mpv_args = "--title='a b' --mute".into();
        assert_eq!(
            validate(&f).unwrap().0.mpv_args,
            vec!["--title=a b", "--mute"]
        );
        f.mpv_args = "--title='a".into();
        assert_eq!(validate(&f).unwrap_err(), "Unbalanced quotes in mpv args");
        f.mpv_args.clear();
        f.live_ok = "soon".into();
        assert!(validate(&f).unwrap_err().contains("Live delay"));
    }

    #[test]
    fn apply_reports_imdb_change() {
        let db = Db::open_in_memory().unwrap();
        let mut f = SettingsForm::load(&db, 1);
        let (p, s) = validate(&f).unwrap();
        assert_eq!(apply(&db, 1, &f, &p, &s), Ok(false));
        f.imdb = !f.imdb;
        f.trakt_scrobble = !f.trakt_scrobble;
        assert_eq!(apply(&db, 1, &f, &p, &s), Ok(true));
        assert_eq!(SettingsForm::load(&db, 1).imdb, f.imdb);
        assert_eq!(SettingsForm::load(&db, 1).trakt_scrobble, f.trakt_scrobble);
    }
}

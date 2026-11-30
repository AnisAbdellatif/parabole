use super::*;
use chrono::Utc;

fn m(key: &str, status: MatchStatus, kickoff_utc: i64) -> Match {
    Match {
        key: key.into(),
        competition: "c".into(),
        home: "h".into(),
        away: "a".into(),
        kickoff_utc,
        status,
        broadcasts: vec![],
        home_logo: String::new(),
        away_logo: String::new(),
    }
}

fn live() -> MatchStatus {
    MatchStatus::Live {
        clock: "1'".into(),
        home: "0".into(),
        away: "0".into(),
    }
}

fn settings(sports: &[&str]) -> SportsSettings {
    SportsSettings {
        enabled: true,
        langs: vec!["en".into()],
        sports: sports.iter().map(|s| s.to_string()).collect(),
    }
}

fn update(sport: &str, matches: Vec<Match>, done: bool) -> SportsUpdate {
    SportsUpdate {
        sport: sport.into(),
        matches,
        providers: vec![],
        done,
    }
}

#[test]
fn tick_only_when_something_is_happening() {
    let now = 100_000;
    let up = MatchStatus::Upcoming;
    assert!(!wants_tick(&[], now));
    assert!(!wants_tick(&[m("k", up.clone(), now + 3600)], now));
    assert!(wants_tick(&[m("k", up.clone(), now + 30)], now));
    assert!(wants_tick(&[m("k", up.clone(), now - 3600)], now));
    assert!(!wants_tick(&[m("k", up, now - 4 * 3600)], now));
    assert!(!wants_tick(
        &[m(
            "k",
            MatchStatus::Finished {
                home: "1".into(),
                away: "0".into()
            },
            now - 60
        )],
        now
    ));
    assert!(wants_tick(&[m("k", live(), now - 9999)], now));
}

#[test]
fn step_day_clamps() {
    let mut s = SportsState::new(settings(&["football"]));
    s.step_day(-100);
    assert_eq!(s.day, filter::FIRST_DAY);
    s.step_day(100);
    assert_eq!(s.day, filter::LAST_DAY);
    s.step_day(-1);
    assert_eq!(s.day, filter::LAST_DAY - 1);
}

#[test]
fn current_falls_back_to_first_enabled() {
    let mut s = SportsState::new(settings(&["basketball", "football"]));
    assert_eq!(s.current(), "football");
    s.sport = "tennis".into();
    assert_eq!(
        s.current(),
        SPORTS
            .iter()
            .find(|x| ["basketball", "football"].contains(&x.id))
            .unwrap()
            .id
    );
}

#[test]
fn apply_settings_reports_a_switch_and_clears() {
    let mut s = SportsState::new(settings(&["football", "basketball"]));
    s.matches = vec![m("k", live(), 0)];
    s.search = "x".into();
    assert!(!s.apply_settings(settings(&["football"])));
    assert_eq!(s.matches.len(), 1);
    assert!(s.apply_settings(settings(&["basketball"])));
    assert_eq!(s.sport, "basketball");
    assert!(s.matches.is_empty() && s.search.is_empty());
}

#[test]
fn pick_sport_out_of_range_is_ignored() {
    let mut s = SportsState::new(settings(&["football", "basketball"]));
    assert!(!s.pick_sport(9));
    assert!(!s.pick_sport(-1));
    assert!(s.pick_sport(1));
    assert_eq!(s.sport, s.enabled()[1].id);
}

#[test]
fn update_for_other_sport_is_ignored() {
    let mut s = SportsState::new(settings(&["football", "basketball"]));
    let got = s.on_update(update("basketball", vec![m("k", live(), 0)], true), 5);
    assert_eq!(got, Update::Ignored { reload: true });
    assert!(s.matches.is_empty());
    let got = s.on_update(update("basketball", vec![], false), 5);
    assert_eq!(got, Update::Ignored { reload: false });
}

#[test]
fn update_merges_and_prunes_selection() {
    let mut s = SportsState::new(settings(&["football"]));
    s.loading = true;
    s.selected = Some("gone".into());
    s.providers = vec![ProviderStatus {
        name: "p".into(),
        ok: false,
        error: None,
    }];
    assert_eq!(
        s.on_update(update("football", vec![m("k", live(), 0)], false), 5),
        Update::Applied
    );
    assert!(s.loading && s.updated_at.is_none());
    assert_eq!(
        s.providers.len(),
        1,
        "empty provider list keeps the old one"
    );
    assert!(s.selected.is_none());
    s.selected = Some("k".into());
    s.on_update(update("football", vec![m("k", live(), 0)], true), 9);
    assert!(!s.loading);
    assert_eq!(s.updated_at, Some(9));
    assert_eq!(s.selected.as_deref(), Some("k"));
}

#[test]
fn quiet_list_still_refreshes_every_few_minutes() {
    let mut s = SportsState::new(settings(&["football"]));
    assert!(s.wants_tick(0), "never loaded");
    s.on_update(update("football", vec![], true), 1000);
    assert!(!s.wants_tick(1000 + IDLE_S - 1));
    assert!(s.wants_tick(1000 + IDLE_S));
}

#[test]
fn request_sets_loading() {
    let mut s = SportsState::new(settings(&["football"]));
    let Command::Sports { sport, langs } = s.request() else {
        panic!("wrong command");
    };
    assert_eq!(
        (sport.as_str(), langs),
        ("football", vec!["en".to_string()])
    );
    assert!(s.loading);
}

#[test]
fn empty_text_table() {
    let mut s = SportsState::new(settings(&["football"]));
    assert_eq!(s.empty_text(false), rows::empty_text(false));
    s.loading = true;
    assert_eq!(s.empty_text(false), "Loading…");
    s.loading = false;
    s.matches = vec![m(
        "k",
        MatchStatus::Finished {
            home: "1".into(),
            away: "0".into(),
        },
        0,
    )];
    s.status = Status::Live;
    assert_eq!(s.empty_text(false), "No live events right now.");
    s.search = " zz ".into();
    assert_eq!(s.empty_text(true), "No match for “zz”.");
    s.status = Status::All;
    assert_eq!(s.empty_text(false), rows::empty_text(false));
}

#[test]
fn view_selection_and_flags() {
    let now = 1_700_000_000;
    let mut s = SportsState::new(settings(&["football"]));
    s.matches = vec![m("a", live(), now), m("b", MatchStatus::Upcoming, now + 60)];
    s.select_row(0, now, &Utc);
    let v = s.view(now, &Utc);
    assert_eq!((v.cursor, v.live_count), (0, 1));
    assert_eq!(v.sport_names.len(), 1);
    assert!(v.can_prev && v.can_next && v.day_enabled);
    s.select_row(99, now, &Utc);
    assert_eq!(s.view(now, &Utc).cursor, -1);
    s.set_filter(1);
    assert!(!s.view(now, &Utc).day_enabled);
}

#[test]
fn folded_section_keeps_only_its_header_row() {
    let now = 100_000;
    let mut s = SportsState::new(settings(&["football"]));
    let mut b = m("b", MatchStatus::Upcoming, now + 120);
    b.competition = "other".into();
    s.matches = vec![
        m("a1", MatchStatus::Upcoming, now + 60),
        m("a2", MatchStatus::Upcoming, now + 90),
        b,
    ];
    s.select_row(0, now, &Utc);
    s.toggle_section(0, now, &Utc);
    let v = s.view(now, &Utc);
    let keys: Vec<_> = v
        .rows
        .iter()
        .map(|r| (r.key.as_str(), r.collapsed))
        .collect();
    assert_eq!(keys, [("a1", true), ("b", false)]);
    assert_eq!(v.detail_title, "", "a folded row shows no details");
    s.toggle_section(0, now, &Utc);
    assert_eq!(s.view(now, &Utc).rows.len(), 3);
}

//! Sources dialog logic: list rows, account line, form submit/test, user-agent presets.
use super::form::Fields;
use super::xtream::{AccountInfo, Expiry, format_date};
use crate::db::Db;
use crate::model::{ProfileId, Source, SourceId, SourceKind};
use crate::player::ua_preset::{PRESETS, is_custom};
use crate::text::refreshed_ago;
use crate::worker::Command;
use std::collections::HashSet;

/// Preset-list index of "Custom" (0 = default, 1..=4 = `PRESETS`).
pub const CUSTOM_UA: i32 = 5;

/// Longest auto-refresh interval the field accepts.
pub const MAX_AUTO_HOURS: u32 = 720;

/// What the list shows for one source.
pub struct SourceRowView {
    pub id: SourceId,
    pub name: String,
    pub kind: &'static str,
    pub refreshed: String,
    pub refreshing: bool,
    pub error: String,
    pub account: String,
    /// 0 normal, 1 warning, 2 expired.
    pub account_level: i32,
    pub xtream: bool,
    pub checking: bool,
    pub confirm: bool,
}

/// One-line account summary and its level (0 normal, 1 warning, 2 expired).
pub fn account_text(a: &AccountInfo, now: i64) -> (String, i32) {
    let expiry = a.expiry_text();
    let (exp, mut level) = match a.expiry(now) {
        Expiry::Expired => (format!("{expiry} (expired)"), 2),
        Expiry::Soon => {
            let days = (a.exp_date.unwrap_or(now) - now) / 86_400;
            (format!("{expiry} (in {days} d)"), 1)
        }
        _ => (expiry, 0),
    };
    if a.connections_full() {
        level = level.max(1);
    }
    let mut t = format!(
        "Status {} · Expires {exp} · Connections {}",
        a.status,
        a.connections_text()
    );
    if a.is_trial {
        t.push_str(" · Trial");
    }
    if let Some(c) = a.created_at {
        t.push_str(&format!(" · Created {}", format_date(c)));
    }
    (t, level)
}

pub fn source_rows(
    db: &Db,
    sources: &[Source],
    refreshing: &HashSet<SourceId>,
    checking: &HashSet<SourceId>,
    confirm: Option<SourceId>,
    now: i64,
) -> Vec<SourceRowView> {
    sources
        .iter()
        .map(|s| {
            let xtream = s.kind == SourceKind::Xtream;
            let info = xtream
                .then(|| db.account_json(s.id).ok().flatten())
                .flatten()
                .and_then(|j| AccountInfo::parse(&j));
            let (account, account_level) =
                info.map_or((String::new(), 0), |i| account_text(&i, now));
            SourceRowView {
                id: s.id,
                name: s.name.clone(),
                kind: match s.kind {
                    SourceKind::Xtream => "Xtream",
                    SourceKind::M3uUrl => "M3U link",
                    SourceKind::M3uFile => "M3U file",
                },
                refreshed: s
                    .last_refresh
                    .map(|t| refreshed_ago(t, now))
                    .unwrap_or_default(),
                refreshing: refreshing.contains(&s.id),
                error: s.last_error.clone().unwrap_or_default(),
                account,
                account_level,
                xtream,
                checking: checking.contains(&s.id),
                confirm: confirm == Some(s.id),
            }
        })
        .collect()
}

/// Preset-list index for a stored user agent.
pub fn preset_index(ua: &str) -> i32 {
    if is_custom(ua) {
        return CUSTOM_UA;
    }
    PRESETS
        .iter()
        .position(|(_, v)| *v == ua.trim())
        .map_or(0, |i| i as i32 + 1)
}

/// User agent to put in the field after picking preset `i`; None keeps the typed text (Custom).
pub fn ua_for_preset(i: i32) -> Option<&'static str> {
    match i {
        1..=4 => Some(PRESETS[i as usize - 1].1),
        CUSTOM_UA => None,
        _ => Some(""),
    }
}

/// Form contents for editing `s`.
pub fn fields_of(s: &Source) -> Fields {
    Fields {
        id: Some(s.id),
        name: s.name.clone(),
        url: s.url.clone(),
        user: s.username.clone().unwrap_or_default(),
        pass: s.password.clone().unwrap_or_default(),
        mirrors: s.mirrors.join("\n"),
        ua: s.user_agent.clone().unwrap_or_default(),
    }
}

/// Commands that save the form (update + refresh when editing, add otherwise), or the message to show.
pub fn submit(fields: Fields, profile: ProfileId) -> Result<Vec<Command>, String> {
    let src = fields.build()?;
    Ok(match fields.id {
        Some(id) => vec![Command::UpdateSource(src), Command::Refresh(id)],
        None => vec![Command::AddSource(profile, src)],
    })
}

/// Command that checks the form's connection, or the message to show.
pub fn test(fields: Fields) -> Result<Command, String> {
    fields.build().map(Command::TestSource)
}

/// Auto-refresh interval typed by the user; junk is 0 (off), the maximum is `MAX_AUTO_HOURS`.
pub fn parse_hours(text: &str) -> u32 {
    text.trim().parse::<u32>().unwrap_or(0).min(MAX_AUTO_HOURS)
}

/// The field is committed on every edit: Some(text) when it must be rewritten, None while the user retypes.
pub fn hours_rewrite(text: &str, hours: u32) -> Option<String> {
    let shown = hours.to_string();
    (!text.trim().is_empty() && text.trim() != shown).then_some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_700_000_000;

    fn info(exp: Option<i64>) -> AccountInfo {
        AccountInfo {
            status: "Active".into(),
            exp_date: exp,
            active_cons: Some(0),
            max_connections: Some(2),
            is_trial: false,
            created_at: None,
        }
    }

    #[test]
    fn account_levels() {
        let (t, l) = account_text(&info(None), NOW);
        assert_eq!(l, 0);
        assert!(
            t.contains("Expires unlimited") && t.contains("Connections 0/2"),
            "{t}"
        );
        let (t, l) = account_text(&info(Some(NOW - 10)), NOW);
        assert_eq!(l, 2);
        assert!(t.contains("(expired)"), "{t}");
        let (t, l) = account_text(&info(Some(NOW + 3 * 86_400 + 5)), NOW);
        assert_eq!(l, 1);
        assert!(t.contains("(in 3 d)"), "{t}");
        let (_, l) = account_text(&info(Some(NOW + 400 * 86_400)), NOW);
        assert_eq!(l, 0);
    }

    #[test]
    fn full_connections_warn_and_trial_shows() {
        let mut a = info(None);
        a.active_cons = Some(2);
        a.is_trial = true;
        a.created_at = Some(0);
        let (t, l) = account_text(&a, NOW);
        assert_eq!(l, 1);
        assert!(t.ends_with(" · Trial · Created 1970-01-01"), "{t}");
    }

    #[test]
    fn expired_beats_full_connections() {
        let mut a = info(Some(NOW - 1));
        a.active_cons = Some(2);
        assert_eq!(account_text(&a, NOW).1, 2);
    }

    #[test]
    fn hours_are_clamped_and_junk_is_off() {
        assert_eq!(parse_hours(" 24 "), 24);
        assert_eq!(parse_hours("99999"), 720);
        assert_eq!(parse_hours("abc"), 0);
        assert_eq!(parse_hours(""), 0);
        assert_eq!(hours_rewrite("99999", 720).as_deref(), Some("720"));
        assert_eq!(hours_rewrite("", 0), None);
        assert_eq!(hours_rewrite(" 24", 24), None);
    }

    #[test]
    fn ua_presets_round_trip() {
        assert_eq!(preset_index(""), 0);
        assert_eq!(preset_index(PRESETS[2].1), 3);
        assert_eq!(preset_index("my-agent"), CUSTOM_UA);
        assert_eq!(ua_for_preset(2), Some(PRESETS[1].1));
        assert_eq!(ua_for_preset(CUSTOM_UA), None);
        assert_eq!(ua_for_preset(0), Some(""));
    }

    #[test]
    fn submit_adds_or_updates_and_surfaces_errors() {
        let fields = |id| Fields {
            id,
            name: "x".into(),
            url: "http://h.example/get.php?username=u&password=p".into(),
            ..Default::default()
        };
        let add = submit(fields(None), 7).unwrap();
        assert!(matches!(add.as_slice(), [Command::AddSource(7, _)]));
        let edit = submit(fields(Some(3)), 7).unwrap();
        assert!(matches!(
            edit.as_slice(),
            [Command::UpdateSource(_), Command::Refresh(3)]
        ));
        assert!(submit(Fields::default(), 7).is_err());
        assert!(test(Fields::default()).is_err());
    }
}

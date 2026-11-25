//! Small text helpers shared by UIs.

/// Shortcut modifier prefix shown in labels: `MOD_LABEL` + "F".
pub const MOD_LABEL: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl+"
};

/// "1 item", "3 items".
pub fn count<T: std::fmt::Display + PartialEq + From<u8>>(n: T, one: &str, many: &str) -> String {
    let word = if n == T::from(1) { one } else { many };
    format!("{n} {word}")
}

/// Elapsed time since a source refresh, e.g. "refreshed 3 h ago".
pub fn refreshed_ago(ts: i64, now: i64) -> String {
    match now - ts {
        s if s < 90 => "refreshed just now".into(),
        s if s < 5400 => format!("refreshed {} min ago", s / 60),
        s if s < 129_600 => format!("refreshed {} h ago", s / 3600),
        s => format!("refreshed {} d ago", s / 86_400),
    }
}

/// Elapsed seconds as "just now", "5 min ago", "3 h ago", "2 d ago"; negative counts as 0.
pub fn ago_secs(secs: i64) -> String {
    match secs.max(0) {
        s if s < 60 => "just now".into(),
        s if s < 3600 => format!("{} min ago", s / 60),
        s if s < 86400 => format!("{} h ago", s / 3600),
        s => format!("{} d ago", s / 86400),
    }
}

/// Playback clock: "1:05", or "1:02:05" from one hour; negative counts as 0.
pub fn fmt_time(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

/// Up to two capitalised initials of the first two words, for logo-less channels.
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_picks_singular_only_for_one() {
        assert_eq!(count(1, "item", "items"), "1 item");
        assert_eq!(count(0, "item", "items"), "0 items");
        assert_eq!(count(2, "category", "categories"), "2 categories");
    }

    #[test]
    fn fmt_time_minutes_and_hours() {
        assert_eq!(fmt_time(65.4), "1:05");
        assert_eq!(fmt_time(3725.0), "1:02:05");
        assert_eq!(fmt_time(-3.0), "0:00");
    }

    #[test]
    fn initials_take_two_words() {
        assert_eq!(initials("bbc one hd"), "BO");
        assert_eq!(initials("CNN"), "C");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn refreshed_ago_steps() {
        assert_eq!(refreshed_ago(0, 89), "refreshed just now");
        assert_eq!(refreshed_ago(0, 120), "refreshed 2 min ago");
        assert_eq!(refreshed_ago(0, 3 * 3600), "refreshed 3 h ago");
        assert_eq!(refreshed_ago(0, 3 * 86_400), "refreshed 3 d ago");
    }

    #[test]
    fn ago_secs_steps_and_negative() {
        assert_eq!(ago_secs(-5), "just now");
        assert_eq!(ago_secs(120), "2 min ago");
        assert_eq!(ago_secs(3 * 3600), "3 h ago");
        assert_eq!(ago_secs(2 * 86400), "2 d ago");
    }
}

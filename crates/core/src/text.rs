//! Small text helpers shared by UIs.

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

#[cfg(test)]
mod tests {
    use super::*;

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

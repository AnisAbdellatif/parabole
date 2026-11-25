//! Trakt row of the Services tab: sign-in by code, connected user, disconnect.
use crate::db::Db;
use crate::model::ProfileId;
use crate::worker::TraktUpdate;
use crate::worker::trakt::store;
use std::process::Command as Process;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TraktUi {
    #[default]
    NotConnected,
    /// The user must enter `code` at `url`.
    Waiting {
        code: String,
        url: String,
    },
    Connected {
        user: String,
    },
}

/// New dialog state after a worker update, plus the error line and an optional toast.
#[derive(Debug, PartialEq)]
pub struct Reduced {
    pub ui: TraktUi,
    pub error: String,
    pub toast: Option<String>,
}

/// Stored sign-in of `profile`; keeps a code the user is still entering.
pub fn load(db: &Db, profile: ProfileId, current: &TraktUi) -> TraktUi {
    match store::tokens(db, profile) {
        Some(t) => TraktUi::Connected {
            user: t.username.unwrap_or_default(),
        },
        None if matches!(current, TraktUi::Waiting { .. }) => current.clone(),
        None => TraktUi::NotConnected,
    }
}

/// None when the update belongs to another profile.
pub fn reduce(profile: ProfileId, update: &TraktUpdate) -> Option<Reduced> {
    let (ui, error, toast) = match update {
        TraktUpdate::Code {
            profile: p,
            user_code,
            url,
        } if *p == profile => (
            TraktUi::Waiting {
                code: user_code.clone(),
                url: url.clone(),
            },
            String::new(),
            None,
        ),
        TraktUpdate::Connected {
            profile: p,
            username,
        } if *p == profile => (
            TraktUi::Connected {
                user: username.clone(),
            },
            String::new(),
            Some(connected_toast(username)),
        ),
        TraktUpdate::Disconnected { profile: p } if *p == profile => {
            (TraktUi::NotConnected, String::new(), None)
        }
        TraktUpdate::Failed { profile: p, error } if *p == profile => {
            (TraktUi::NotConnected, error.clone(), None)
        }
        _ => return None,
    };
    Some(Reduced { ui, error, toast })
}

fn connected_toast(username: &str) -> String {
    if username.is_empty() {
        "Trakt connected".to_string()
    } else {
        format!("Trakt connected as @{username}")
    }
}

/// Only web pages are opened; anything else (file:, custom schemes) is ignored.
fn is_openable(url: &str) -> bool {
    url.starts_with("https://")
}

/// Opens an https address in the default browser; no shell is involved.
pub fn open_url_safe(url: &str) {
    if !is_openable(url) {
        return;
    }
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = Process::new(program).arg(url).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(p: ProfileId) -> TraktUpdate {
        TraktUpdate::Code {
            profile: p,
            user_code: "ABCD".into(),
            url: "https://trakt.tv/activate".into(),
        }
    }

    #[test]
    fn other_profiles_are_ignored() {
        assert_eq!(reduce(1, &code(2)), None);
    }

    #[test]
    fn sign_in_flow() {
        let r = reduce(1, &code(1)).unwrap();
        assert!(matches!(r.ui, TraktUi::Waiting { ref code, .. } if code == "ABCD"));
        let r = reduce(
            1,
            &TraktUpdate::Connected {
                profile: 1,
                username: "ann".into(),
            },
        )
        .unwrap();
        assert_eq!(r.ui, TraktUi::Connected { user: "ann".into() });
        assert_eq!(r.toast.as_deref(), Some("Trakt connected as @ann"));
        let r = reduce(
            1,
            &TraktUpdate::Failed {
                profile: 1,
                error: "nope".into(),
            },
        )
        .unwrap();
        assert_eq!((r.ui, r.error.as_str()), (TraktUi::NotConnected, "nope"));
        let r = reduce(1, &TraktUpdate::Disconnected { profile: 1 }).unwrap();
        assert_eq!(
            (r.ui, r.error.as_str(), r.toast),
            (TraktUi::NotConnected, "", None)
        );
    }

    #[test]
    fn anonymous_connect_toast() {
        assert_eq!(connected_toast(""), "Trakt connected");
    }

    #[test]
    fn load_keeps_waiting_code_only_while_signed_out() {
        let db = Db::open_in_memory().unwrap();
        let waiting = TraktUi::Waiting {
            code: "X".into(),
            url: "https://t".into(),
        };
        assert_eq!(load(&db, 1, &waiting), waiting);
        assert_eq!(load(&db, 1, &TraktUi::default()), TraktUi::NotConnected);
    }

    #[test]
    fn only_https_opens() {
        assert!(is_openable("https://trakt.tv/activate"));
        assert!(!is_openable("http://trakt.tv"));
        assert!(!is_openable("file:///etc/passwd"));
        assert!(!is_openable("-a evil"));
    }
}

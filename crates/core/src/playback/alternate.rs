//! When a live stream gives up for good, try the same channel from another source once.
use crate::model::{Alternate, ProfileId};
use crate::worker::Command;

/// What the UI does after a give-up.
#[derive(Debug)]
pub enum Switch {
    /// Send the command and say the source is being tried; the switch is only real once mpv loads it.
    Play {
        command: Box<Command>,
        stream_id: i64,
        source: String,
    },
    Failed(String),
}

/// `switched_to` is the stream picked by the last automatic switch; it never switches again.
/// `smart_next` is the next variant of the smart channel (stream id, source name); `alternates`
/// is only consulted when there is none.
pub fn pick_alternate(
    failed: i64,
    profile: ProfileId,
    switched_to: &mut Option<i64>,
    smart_next: Option<(i64, String)>,
    alternates: impl FnOnce() -> anyhow::Result<Vec<Alternate>>,
) -> Option<Switch> {
    if *switched_to == Some(failed) {
        *switched_to = None;
        return None;
    }
    let (id, source) = match smart_next {
        Some(next) => next,
        None => match alternates() {
            Ok(alts) => alts
                .into_iter()
                .next()
                .map(|a| (a.stream_id, a.source_name))?,
            Err(e) => return Some(Switch::Failed(format!("{e:#}"))),
        },
    };
    *switched_to = Some(id);
    let command = Box::new(Command::Play {
        profile,
        stream_id: id,
        kind: None,
    });
    Some(Switch::Play {
        command,
        stream_id: id,
        source,
    })
}

pub fn trying_text(source: &str) -> String {
    format!("Trying {source}…")
}

pub fn switched_text(source: &str) -> String {
    format!("Switched to {source}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alt(id: i64) -> Alternate {
        Alternate {
            stream_id: id,
            source_name: format!("src{id}"),
        }
    }

    #[test]
    fn switches_once_per_channel() {
        let mut switched = None;
        let r = pick_alternate(1, 5, &mut switched, None, || Ok(vec![alt(2), alt(3)]));
        let Some(Switch::Play {
            command, source, ..
        }) = r
        else {
            panic!("{r:?}");
        };
        assert!(matches!(*command, Command::Play { stream_id: 2, .. }));
        assert_eq!(trying_text(&source), "Trying src2…");
        assert_eq!(switched_text(&source), "Switched to src2");
        assert_eq!(switched, Some(2));
        // the alternate failed too: no second switch, and the guard resets
        assert!(pick_alternate(2, 5, &mut switched, None, || Ok(vec![alt(1)])).is_none());
        assert_eq!(switched, None);
    }

    #[test]
    fn smart_variant_wins_and_skips_the_query() {
        let mut switched = None;
        let smart = Some((7, "B".to_string()));
        let r = pick_alternate(1, 5, &mut switched, smart, || panic!("queried"));
        let Some(Switch::Play { command, .. }) = r else {
            panic!("{r:?}");
        };
        assert!(matches!(*command, Command::Play { stream_id: 7, .. }));
        assert_eq!(switched, Some(7));
    }

    #[test]
    fn no_alternate_or_query_error() {
        let mut switched = None;
        assert!(pick_alternate(1, 5, &mut switched, None, || Ok(vec![])).is_none());
        assert_eq!(switched, None);
        let r = pick_alternate(1, 5, &mut switched, None, || Err(anyhow::anyhow!("db")));
        assert!(matches!(r, Some(Switch::Failed(m)) if m == "db"));
    }
}

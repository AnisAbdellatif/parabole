//! What a row action does: the effects the UI applies, in order.
use super::effect::{BrowseEffect, Then, WriteJob};
use super::groups;
use crate::app::state::Sel;
use crate::model::{MediaKind, ProfileId, StreamRow};
use crate::player::PlayerKind;
use crate::worker::Command;

pub enum RowAction {
    Activate,
    Play(PlayerKind),
    Info,
    CopyUrl,
    ToggleFavorite,
    ToggleHidden,
    AddToGroup(i64),
    NewGroup,
    RemoveFromGroup,
    PlayFrom(i64),
}

pub struct RowEnv<'a> {
    pub profile: ProfileId,
    pub sel: Option<&'a Sel>,
}

/// A missing row (gone from the provider) only allows un-favoriting and leaving a group.
pub fn run(row: &StreamRow, action: RowAction, env: &RowEnv) -> Vec<BrowseEffect> {
    let allowed_missing = matches!(
        action,
        RowAction::ToggleFavorite | RowAction::RemoveFromGroup
    );
    if row.missing && !allowed_missing {
        return Vec::new();
    }
    let profile = env.profile;
    let (source, media, key) = (row.source_id, row.media, row.key.clone());
    vec![match action {
        RowAction::Activate if row.media == MediaKind::Series => {
            BrowseEffect::OpenSeries(row.clone())
        }
        RowAction::Activate => BrowseEffect::Play {
            id: row.id,
            kind: None,
        },
        RowAction::Play(kind) => BrowseEffect::Play {
            id: row.id,
            kind: Some(kind),
        },
        RowAction::Info if row.media == MediaKind::Live => BrowseEffect::OpenGuide(row.clone()),
        RowAction::Info => BrowseEffect::OpenDetails(row.clone()),
        RowAction::CopyUrl => BrowseEffect::Send(Command::CopyUrl { stream_id: row.id }),
        RowAction::ToggleFavorite => {
            let on = !row.favorite;
            BrowseEffect::Write(WriteJob::new(Then::ReloadStreams, move |db| {
                db.set_favorite(profile, source, media, &key, on)
            }))
        }
        RowAction::ToggleHidden => {
            let on = !row.hidden;
            BrowseEffect::Write(WriteJob::new(Then::ReloadStreams, move |db| {
                db.set_stream_hidden(profile, source, media, &key, on)
            }))
        }
        RowAction::AddToGroup(g) => BrowseEffect::Write(groups::add_to_group(g, row)),
        RowAction::NewGroup => BrowseEffect::OpenGroupDialog {
            id: None,
            name: String::new(),
            add: Some((source, key)),
        },
        RowAction::RemoveFromGroup => {
            return groups::remove_from_group(env.sel, row)
                .map(BrowseEffect::Write)
                .into_iter()
                .collect();
        }
        RowAction::PlayFrom(id) => BrowseEffect::Play { id, kind: None },
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(media: MediaKind, missing: bool) -> StreamRow {
        StreamRow {
            id: 7,
            source_id: 1,
            media,
            key: "k".into(),
            name: "n".into(),
            num: None,
            logo: None,
            favorite: false,
            hidden: false,
            missing,
            progress: None,
            resume_episode: None,
        }
    }

    fn env(sel: Option<&Sel>) -> RowEnv<'_> {
        RowEnv { profile: 1, sel }
    }

    #[test]
    fn activate_opens_series_and_plays_the_rest() {
        let fx = run(
            &row(MediaKind::Series, false),
            RowAction::Activate,
            &env(None),
        );
        assert!(matches!(fx[..], [BrowseEffect::OpenSeries(_)]));
        let fx = run(
            &row(MediaKind::Movie, false),
            RowAction::Activate,
            &env(None),
        );
        assert!(matches!(fx[..], [BrowseEffect::Play { id: 7, kind: None }]));
    }

    #[test]
    fn info_is_guide_for_live_details_otherwise() {
        let live = run(&row(MediaKind::Live, false), RowAction::Info, &env(None));
        assert!(matches!(live[..], [BrowseEffect::OpenGuide(_)]));
        let movie = run(&row(MediaKind::Movie, false), RowAction::Info, &env(None));
        assert!(matches!(movie[..], [BrowseEffect::OpenDetails(_)]));
    }

    #[test]
    fn missing_row_allows_only_favorite_and_group_removal() {
        let gone = row(MediaKind::Movie, true);
        assert!(run(&gone, RowAction::Activate, &env(None)).is_empty());
        assert!(run(&gone, RowAction::CopyUrl, &env(None)).is_empty());
        assert_eq!(run(&gone, RowAction::ToggleFavorite, &env(None)).len(), 1);
        assert_eq!(
            run(
                &gone,
                RowAction::RemoveFromGroup,
                &env(Some(&Sel::Group(2)))
            )
            .len(),
            1
        );
    }

    #[test]
    fn group_removal_needs_a_group_selected() {
        let r = row(MediaKind::Movie, false);
        assert!(run(&r, RowAction::RemoveFromGroup, &env(None)).is_empty());
        assert!(run(&r, RowAction::RemoveFromGroup, &env(Some(&Sel::Recent))).is_empty());
    }

    #[test]
    fn new_group_carries_the_row() {
        let fx = run(
            &row(MediaKind::Movie, false),
            RowAction::NewGroup,
            &env(None),
        );
        let [BrowseEffect::OpenGroupDialog { id, add, .. }] = &fx[..] else {
            panic!("expected the group dialog");
        };
        assert_eq!((*id, add.clone()), (None, Some((1, "k".to_string()))));
    }
}

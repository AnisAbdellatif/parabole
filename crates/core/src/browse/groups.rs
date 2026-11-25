//! Groups: the create/rename dialog's write, and the jobs that fill, empty and delete a group.
use super::effect::{Then, WriteJob};
use crate::app::state::Sel;
use crate::db::Db;
use crate::model::{MediaKind, ProfileId, SourceId, StreamRow};
use anyhow::Result;

/// Renames group `id`, or creates a group on `tab` (optionally adding one category to it).
/// None when the name is blank.
pub fn save(
    db: &Db,
    profile: ProfileId,
    tab: MediaKind,
    id: Option<i64>,
    name: &str,
    add: Option<(SourceId, String)>,
) -> Option<Result<()>> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some(match id {
        Some(id) => db.rename_group(id, name),
        None => db.create_group(profile, tab, name).and_then(|g| match add {
            Some((source, key)) => db.add_to_group(g, source, &key),
            None => Ok(()),
        }),
    })
}

pub fn add_to_group(group: i64, row: &StreamRow) -> WriteJob {
    let (source, key) = (row.source_id, row.key.clone());
    WriteJob::new(Then::RefreshGroups, move |db| {
        db.add_to_group(group, source, &key)
    })
}

/// Only inside a group's own list; None for any other selection.
pub fn remove_from_group(sel: Option<&Sel>, row: &StreamRow) -> Option<WriteJob> {
    let Some(Sel::Group(g)) = sel else {
        return None;
    };
    let (g, source, key) = (*g, row.source_id, row.key.clone());
    Some(WriteJob::new(Then::RefreshGroupsThenStreams, move |db| {
        db.remove_from_group(g, source, &key)
    }))
}

pub fn delete_group(id: i64) -> WriteJob {
    WriteJob::new(Then::ReloadCategories, move |db| db.delete_group(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_name_is_ignored_and_rename_wins_over_create() {
        let db = Db::open_in_memory().unwrap();
        let p = db.create_profile("P").unwrap();
        assert!(save(&db, p, MediaKind::Live, None, "  ", None).is_none());
        assert!(
            save(&db, p, MediaKind::Live, None, " News ", None)
                .unwrap()
                .is_ok()
        );
        let groups = db.groups(p, MediaKind::Live).unwrap();
        assert_eq!(groups.len(), 1);
        let id = groups[0].id;
        assert!(
            save(&db, p, MediaKind::Live, Some(id), "World", None)
                .unwrap()
                .is_ok()
        );
        let groups = db.groups(p, MediaKind::Live).unwrap();
        assert_eq!((groups.len(), groups[0].name.as_str()), (1, "World"));
    }

    #[test]
    fn group_jobs_write_and_pick_their_follow_up() {
        let db = Db::open_in_memory().unwrap();
        let p = db.create_profile("P").unwrap();
        db.create_group(p, MediaKind::Live, "News").unwrap();
        let g = db.groups(p, MediaKind::Live).unwrap()[0].id;
        let row = StreamRow {
            id: 1,
            source_id: 1,
            media: MediaKind::Live,
            key: "k".into(),
            name: "n".into(),
            num: None,
            logo: None,
            favorite: false,
            hidden: false,
            missing: false,
            progress: None,
            resume_episode: None,
        };
        assert!(remove_from_group(None, &row).is_none());
        assert!(remove_from_group(Some(&Sel::Favorites), &row).is_none());
        let job = remove_from_group(Some(&Sel::Group(g)), &row).unwrap();
        assert!(matches!(job.then, Then::RefreshGroupsThenStreams));
        assert!(matches!(add_to_group(g, &row).then, Then::RefreshGroups));
        let del = delete_group(g);
        assert!(matches!(del.then, Then::ReloadCategories));
        (del.run)(&db).unwrap();
        assert!(db.groups(p, MediaKind::Live).unwrap().is_empty());
    }
}

//! Group dialog: create or rename a category group.
use crate::db::Db;
use crate::model::{MediaKind, ProfileId, SourceId};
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
}

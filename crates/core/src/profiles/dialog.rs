//! Profiles dialog: rows and the create / rename / duplicate / delete / copy-favorites flows.
use crate::db::Db;
use crate::model::{Profile, ProfileId};
use anyhow::Result;

/// What the list shows for one profile.
pub struct ProfileRowView {
    pub id: ProfileId,
    pub name: String,
    pub active: bool,
    pub renaming: bool,
    pub confirm: bool,
    pub can_delete: bool,
    /// Names of the other profiles (favorites can be copied from them), in list order.
    pub others: Vec<String>,
}

/// Which row is being renamed or awaits delete confirmation.
#[derive(Default)]
pub struct ProfilesDialog {
    pub renaming: Option<ProfileId>,
    pub confirm: Option<ProfileId>,
}

pub fn copy_name(profiles: &[Profile], base: &str) -> String {
    let taken = |n: &str| profiles.iter().any(|p| p.name == n);
    let mut name = format!("{base} copy");
    let mut i = 2;
    while taken(&name) {
        name = format!("{base} copy {i}");
        i += 1;
    }
    name
}

impl ProfilesDialog {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// No stored profile means the first one.
    pub fn rows(&self, profiles: &[Profile], active: Option<ProfileId>) -> Vec<ProfileRowView> {
        let active = profiles
            .iter()
            .position(|p| Some(p.id) == active)
            .unwrap_or(0);
        profiles
            .iter()
            .enumerate()
            .map(|(i, p)| ProfileRowView {
                id: p.id,
                name: p.name.clone(),
                active: i == active,
                renaming: self.renaming == Some(p.id),
                confirm: self.confirm == Some(p.id),
                can_delete: profiles.len() > 1,
                others: (profiles.iter())
                    .filter(|o| o.id != p.id)
                    .map(|o| o.name.clone())
                    .collect(),
            })
            .collect()
    }

    /// Starts renaming `id`; returns its current name for the edit field.
    pub fn start_rename(&mut self, profiles: &[Profile], id: ProfileId) -> Option<String> {
        let p = profiles.iter().find(|p| p.id == id)?;
        self.renaming = Some(p.id);
        Some(p.name.clone())
    }

    pub fn save_rename(&mut self, db: &Db, id: ProfileId, name: &str) -> Result<()> {
        self.renaming = None;
        db.rename_profile(id, name.trim())
    }

    /// First call arms the confirmation (None); the second deletes. A deleted active profile
    /// is cleared from `active` so the caller falls back to the first remaining one.
    pub fn delete(
        &mut self,
        db: &Db,
        id: ProfileId,
        active: &mut Option<ProfileId>,
    ) -> Option<Result<()>> {
        if self.confirm != Some(id) {
            self.confirm = Some(id);
            return None;
        }
        self.confirm = None;
        if *active == Some(id) {
            *active = None;
        }
        Some(db.delete_profile(id))
    }
}

/// None when the name is blank.
pub fn create(db: &Db, name: &str) -> Option<Result<()>> {
    let name = name.trim();
    (!name.is_empty()).then(|| db.create_profile(name).map(|_| ()))
}

pub fn duplicate(db: &Db, profiles: &[Profile], id: ProfileId) -> Option<Result<()>> {
    let p = profiles.iter().find(|p| p.id == id)?;
    Some(
        db.duplicate_profile(p.id, &copy_name(profiles, &p.name))
            .map(|_| ()),
    )
}

/// Copies favorites into `to` from the `idx`-th other profile; Ok carries the toast text.
pub fn copy_favorites(
    db: &Db,
    profiles: &[Profile],
    to: ProfileId,
    idx: usize,
) -> Option<Result<String>> {
    let from = profiles.iter().filter(|o| o.id != to).nth(idx)?.id;
    Some(
        db.copy_favorites(from, to)
            .map(|n| format!("Copied {n} favorite{}", if n == 1 { "" } else { "s" })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profiles(names: &[&str]) -> Vec<Profile> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| Profile {
                id: i as i64 + 1,
                name: (*n).into(),
            })
            .collect()
    }

    #[test]
    fn copy_name_skips_taken() {
        let p = profiles(&["A", "A copy", "A copy 2"]);
        assert_eq!(copy_name(&p, "A"), "A copy 3");
        assert_eq!(copy_name(&p, "B"), "B copy");
    }

    #[test]
    fn rows_fall_back_to_first_and_hide_delete_for_last() {
        let d = ProfilesDialog::default();
        let r = d.rows(&profiles(&["A", "B"]), Some(99));
        assert!(r[0].active && !r[1].active && r[0].can_delete);
        assert_eq!(r[0].others, vec!["B"]);
        assert!(!d.rows(&profiles(&["A"]), None)[0].can_delete);
    }

    #[test]
    fn delete_needs_confirmation_and_clears_active() {
        let db = Db::open_in_memory().unwrap();
        let a = db.create_profile("A").unwrap();
        let b = db.create_profile("B").unwrap();
        let mut d = ProfilesDialog::default();
        let mut active = Some(b);
        assert!(d.delete(&db, b, &mut active).is_none());
        assert_eq!((d.confirm, active), (Some(b), Some(b)));
        assert!(d.delete(&db, b, &mut active).unwrap().is_ok());
        assert_eq!((d.confirm, active), (None, None));
        assert!(db.profiles().unwrap().iter().all(|p| p.id != b));
        // a different row arms its own confirmation
        let mut active = Some(b);
        assert!(d.delete(&db, a, &mut active).is_none());
        assert_eq!(active, Some(b));
    }

    #[test]
    fn create_ignores_blank_and_copy_favorites_picks_nth_other() {
        let db = Db::open_in_memory().unwrap();
        db.create_profile("Main").unwrap();
        assert!(create(&db, "  ").is_none());
        assert!(create(&db, " Kid ").unwrap().is_ok());
        let p = db.profiles().unwrap();
        assert_eq!(p.last().unwrap().name, "Kid");
        let to = p.last().unwrap().id;
        assert!(copy_favorites(&db, &p, to, 99).is_none());
        assert_eq!(
            copy_favorites(&db, &p, to, 0).unwrap().unwrap(),
            "Copied 0 favorites"
        );
    }
}

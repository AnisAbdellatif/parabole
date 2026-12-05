use parabole_core::model;

#[derive(uniffi::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Live,
    Movie,
    Series,
}

impl From<model::MediaKind> for MediaKind {
    fn from(k: model::MediaKind) -> Self {
        match k {
            model::MediaKind::Live => Self::Live,
            model::MediaKind::Movie => Self::Movie,
            model::MediaKind::Series => Self::Series,
        }
    }
}

impl From<MediaKind> for model::MediaKind {
    fn from(k: MediaKind) -> Self {
        match k {
            MediaKind::Live => Self::Live,
            MediaKind::Movie => Self::Movie,
            MediaKind::Series => Self::Series,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct ProfileItem {
    pub id: i64,
    pub name: String,
}

impl From<model::Profile> for ProfileItem {
    fn from(p: model::Profile) -> Self {
        Self {
            id: p.id,
            name: p.name,
        }
    }
}

impl From<&model::Profile> for ProfileItem {
    fn from(p: &model::Profile) -> Self {
        Self {
            id: p.id,
            name: p.name.clone(),
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct CategoryItem {
    pub key: String,
    pub name: String,
    pub count: i64,
}

impl From<model::CategoryRow> for CategoryItem {
    fn from(c: model::CategoryRow) -> Self {
        Self {
            key: c.key,
            name: c.name,
            count: c.count,
        }
    }
}

impl From<&model::CategoryRow> for CategoryItem {
    fn from(c: &model::CategoryRow) -> Self {
        Self {
            key: c.key.clone(),
            name: c.name.clone(),
            count: c.count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_kind_round_trips() {
        for k in [MediaKind::Live, MediaKind::Movie, MediaKind::Series] {
            let core: model::MediaKind = k.into();
            assert_eq!(MediaKind::from(core), k);
        }
    }

    #[test]
    fn profile_and_category_convert() {
        let p = model::Profile {
            id: 7,
            name: "Main".into(),
        };
        assert_eq!(
            ProfileItem::from(p),
            ProfileItem {
                id: 7,
                name: "Main".into()
            }
        );

        let c = model::CategoryRow {
            source_id: 2,
            media: model::MediaKind::Live,
            key: "sports".into(),
            name: "Sports".into(),
            count: 42,
            hidden: true,
            pinned: true,
        };
        assert_eq!(
            CategoryItem::from(c),
            CategoryItem {
                key: "sports".into(),
                name: "Sports".into(),
                count: 42
            }
        );
    }
}

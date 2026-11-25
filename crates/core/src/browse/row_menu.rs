//! Row context menu: its entries by media kind, and what a picked entry id means.
use super::row_action::RowAction;
use crate::app::state::Sel;
use crate::db::Db;
use crate::model::{MediaKind, ProfileId, StreamGroup, StreamRow};
use crate::player::PlayerKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    Item,
    Header,
    Separator,
}

/// One menu line; `id` is empty for headers and separators.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub kind: MenuKind,
}

impl MenuItem {
    pub fn item(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: MenuKind::Item,
        }
    }

    pub fn header(label: &str) -> Self {
        Self {
            id: String::new(),
            label: label.into(),
            kind: MenuKind::Header,
        }
    }

    pub fn separator() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            kind: MenuKind::Separator,
        }
    }
}

pub struct RowMenuCtx<'a> {
    pub profile: ProfileId,
    pub tab: MediaKind,
    pub groups: &'a [StreamGroup],
    /// A group's own list is showing, not a search.
    pub in_group: bool,
}

fn item(id: impl Into<String>, label: impl Into<String>) -> MenuItem {
    MenuItem::item(id, label)
}

/// The menu for `row`, and an error text when the alternate-source lookup failed.
pub fn row_menu(db: &Db, row: &StreamRow, ctx: &RowMenuCtx) -> (Vec<MenuItem>, Option<String>) {
    if row.missing {
        let only = if ctx.in_group {
            item("rmgroup", "Remove from group")
        } else {
            item("fav", "Remove from favorites")
        };
        return (vec![only], None);
    }
    let mut v = vec![
        item(
            "fav",
            if row.favorite {
                "Unfavorite"
            } else {
                "Favorite"
            },
        ),
        item("hide", if row.hidden { "Unhide" } else { "Hide" }),
    ];
    if row.media == ctx.tab {
        v.push(MenuItem::separator());
        v.push(MenuItem::header("ADD TO GROUP"));
        v.extend(
            ctx.groups
                .iter()
                .map(|g| item(format!("grp:{}", g.id), &g.name)),
        );
        v.push(item("newgroup", "New group…"));
        if ctx.in_group {
            v.push(item("rmgroup", "Remove from group"));
        }
    }
    v.push(if row.media == MediaKind::Live {
        item("info", "TV guide")
    } else {
        item("info", "Info…")
    });
    if row.media == MediaKind::Series {
        return (v, None);
    }
    v.push(MenuItem::separator());
    v.push(MenuItem::header("PLAY WITH"));
    v.extend([
        item("play:mpv", "mpv"),
        item("play:vlc", "VLC"),
        item("play:custom", "Custom"),
    ]);
    let mut error = None;
    if row.media == MediaKind::Live {
        match db.alternates(ctx.profile, row.id) {
            Ok(alts) if !alts.is_empty() => {
                v.push(MenuItem::header("PLAY FROM"));
                v.extend(
                    alts.iter()
                        .map(|x| item(format!("alt:{}", x.stream_id), &x.source_name)),
                );
            }
            Ok(_) => {}
            Err(e) => error = Some(format!("{e:#}")),
        }
    }
    v.push(MenuItem::separator());
    v.push(item("copy", "Copy stream URL"));
    (v, error)
}

/// A group menu applies only to a group's own list, not to search results.
pub fn in_group(sel: Option<&Sel>, search: &str) -> bool {
    matches!(sel, Some(Sel::Group(_))) && search.is_empty()
}

pub fn parse_action(id: &str) -> Option<RowAction> {
    Some(match id {
        "fav" => RowAction::ToggleFavorite,
        "hide" => RowAction::ToggleHidden,
        "info" => RowAction::Info,
        "copy" => RowAction::CopyUrl,
        "newgroup" => RowAction::NewGroup,
        "rmgroup" => RowAction::RemoveFromGroup,
        "play:mpv" => RowAction::Play(PlayerKind::Mpv),
        "play:vlc" => RowAction::Play(PlayerKind::Vlc),
        "play:custom" => RowAction::Play(PlayerKind::Custom),
        _ => {
            if let Some(g) = id.strip_prefix("grp:") {
                RowAction::AddToGroup(g.parse().ok()?)
            } else {
                RowAction::PlayFrom(id.strip_prefix("alt:")?.parse().ok()?)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(media: MediaKind) -> StreamRow {
        StreamRow {
            id: 1,
            source_id: 1,
            media,
            key: "k".into(),
            name: "n".into(),
            num: None,
            logo: None,
            favorite: false,
            hidden: false,
            missing: false,
            progress: None,
            resume_episode: None,
        }
    }

    fn ids(v: &[MenuItem]) -> Vec<&str> {
        v.iter().map(|m| m.id.as_str()).collect()
    }

    fn menu(row: &StreamRow, tab: MediaKind, in_group: bool) -> Vec<MenuItem> {
        let db = Db::open_in_memory().unwrap();
        let groups = [StreamGroup {
            id: 5,
            name: "News".into(),
            count: 0,
        }];
        let ctx = RowMenuCtx {
            profile: 1,
            tab,
            groups: &groups,
            in_group,
        };
        let (v, err) = row_menu(&db, row, &ctx);
        assert!(err.is_none());
        v
    }

    #[test]
    fn missing_row_only_offers_removal() {
        let mut r = row(MediaKind::Live);
        r.missing = true;
        assert_eq!(ids(&menu(&r, MediaKind::Live, false)), ["fav"]);
        assert_eq!(ids(&menu(&r, MediaKind::Live, true)), ["rmgroup"]);
    }

    #[test]
    fn series_menu_has_no_player_entries() {
        let v = menu(&row(MediaKind::Series), MediaKind::Series, false);
        assert_eq!(
            ids(&v),
            ["fav", "hide", "", "", "grp:5", "newgroup", "info"]
        );
    }

    #[test]
    fn movie_in_group_offers_removal_and_players() {
        let v = menu(&row(MediaKind::Movie), MediaKind::Movie, true);
        let ids = ids(&v);
        assert!(ids.contains(&"rmgroup") && ids.contains(&"play:vlc") && ids.contains(&"copy"));
        assert!(!ids.iter().any(|i| i.starts_with("alt:")));
    }

    #[test]
    fn other_tab_row_skips_group_section() {
        let v = menu(&row(MediaKind::Movie), MediaKind::Live, false);
        assert!(!ids(&v).contains(&"newgroup"));
        assert_eq!(v.last().map(|m| m.id.as_str()), Some("copy"));
    }

    #[test]
    fn parse_action_maps_ids() {
        assert!(matches!(
            parse_action("fav"),
            Some(RowAction::ToggleFavorite)
        ));
        assert!(matches!(
            parse_action("play:vlc"),
            Some(RowAction::Play(PlayerKind::Vlc))
        ));
        assert!(matches!(
            parse_action("grp:4"),
            Some(RowAction::AddToGroup(4))
        ));
        assert!(matches!(
            parse_action("alt:9"),
            Some(RowAction::PlayFrom(9))
        ));
        assert!(parse_action("grp:x").is_none());
        assert!(parse_action("alt:").is_none());
        assert!(parse_action("nope").is_none());
    }

    #[test]
    fn group_menu_only_for_group_lists() {
        assert!(in_group(Some(&Sel::Group(1)), ""));
        assert!(!in_group(Some(&Sel::Group(1)), "x"));
        assert!(!in_group(Some(&Sel::Favorites), ""));
    }
}

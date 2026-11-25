//! Sidebar rows of a Browse tab (shortcuts, groups, categories) and keyboard stepping through them.
use crate::app::state::Sel;
use crate::model::{CategoryRow, MediaKind, Source, SourceId, StreamGroup};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideIcon {
    Favorites,
    Recent,
    Continue,
}

/// One sidebar line; ids are `Sel::to_id` for selectable rows.
#[derive(Clone, Debug, PartialEq)]
pub enum SideRowView {
    Header(String),
    /// "MY GROUPS": a header with a "new group" button.
    GroupsHeader,
    /// A shortcut, quality bucket or scanner action.
    Item {
        id: String,
        label: String,
        count: Option<i64>,
        icon: Option<SideIcon>,
    },
    Group {
        id: String,
        label: String,
        count: i64,
    },
    Category {
        id: String,
        label: String,
        count: i64,
        pinned: bool,
    },
}

impl SideRowView {
    /// Empty for headers.
    pub fn id(&self) -> &str {
        match self {
            Self::Header(_) | Self::GroupsHeader => "",
            Self::Item { id, .. } | Self::Group { id, .. } | Self::Category { id, .. } => id,
        }
    }

    /// A group or category: what Enter in the filter box can pick.
    pub fn is_list_row(&self) -> bool {
        matches!(self, Self::Group { .. } | Self::Category { .. })
    }
}

pub struct SidebarCtx<'a> {
    pub tab: MediaKind,
    pub source: Option<SourceId>,
    pub sources: &'a [Source],
    pub groups: &'a [StreamGroup],
    pub categories: &'a [CategoryRow],
    /// Substring typed above the list; empty shows everything.
    pub filter: &'a str,
}

/// Category names carry their source's name when several sources are mixed.
pub fn show_source_prefix(source: Option<SourceId>, sources: &[Source]) -> bool {
    source.is_none() && sources.len() > 1
}

pub fn source_name(sources: &[Source], id: SourceId) -> &str {
    sources
        .iter()
        .find(|s| s.id == id)
        .map_or("?", |s| s.name.as_str())
}

pub fn cat_label(c: &CategoryRow, source: Option<SourceId>, sources: &[Source]) -> String {
    if show_source_prefix(source, sources) {
        format!("{} · {}", source_name(sources, c.source_id), c.name)
    } else {
        c.name.clone()
    }
}

/// Case-insensitive substring match; an empty filter keeps everything.
fn contains_ci(label: &str, filter: &str) -> bool {
    filter.is_empty() || label.to_lowercase().contains(&filter.to_lowercase())
}

fn shortcut(sel: Sel, label: &str, icon: SideIcon) -> SideRowView {
    SideRowView::Item {
        id: sel.to_id(),
        label: label.into(),
        count: None,
        icon: Some(icon),
    }
}

pub fn sidebar_rows(ctx: &SidebarCtx) -> Vec<SideRowView> {
    let filter = ctx.filter;
    let mut v = vec![
        shortcut(Sel::Favorites, "Favorites", SideIcon::Favorites),
        shortcut(Sel::Recent, "Recent", SideIcon::Recent),
    ];
    if ctx.tab != MediaKind::Live {
        v.push(shortcut(
            Sel::Continue,
            "Continue watching",
            SideIcon::Continue,
        ));
    }
    let groups: Vec<_> = ctx
        .groups
        .iter()
        .filter(|g| contains_ci(&g.name, filter))
        .collect();
    if filter.is_empty() || !groups.is_empty() {
        v.push(SideRowView::GroupsHeader);
    }
    for g in &groups {
        v.push(SideRowView::Group {
            id: Sel::Group(g.id).to_id(),
            label: g.name.clone(),
            count: g.count,
        });
    }
    let cats: Vec<_> = ctx
        .categories
        .iter()
        .filter(|c| !c.hidden)
        .map(|c| (c, cat_label(c, ctx.source, ctx.sources)))
        .filter(|(_, label)| contains_ci(label, filter))
        .collect();
    let pinned = cats.iter().filter(|(c, _)| c.pinned).count();
    for (title, want) in [("PINNED", true), ("", false)] {
        let mut part = cats.iter().filter(|(c, _)| c.pinned == want).peekable();
        if part.peek().is_none() {
            continue;
        }
        let title = match (want, pinned) {
            (false, 0) => "CATEGORIES",
            (false, _) => "ALL CATEGORIES",
            _ => title,
        };
        v.push(SideRowView::Header(title.into()));
        for (c, label) in part {
            v.push(SideRowView::Category {
                id: Sel::Category(c.source_id, c.key.clone()).to_id(),
                label: label.clone(),
                count: c.count,
                pinned: c.pinned,
            });
        }
    }
    if groups.is_empty() && cats.is_empty() && !filter.is_empty() {
        v.push(SideRowView::Header("No categories match".into()));
    }
    v
}

/// Where the selection sits in `rows`.
pub fn selected_index(rows: &[SideRowView], sel: Option<&Sel>) -> Option<usize> {
    let id = sel?.to_id();
    rows.iter().position(|r| r.id() == id)
}

/// Selectable rows top to bottom, as currently shown (filter applied).
pub fn sidebar_order(rows: &[SideRowView]) -> Vec<Sel> {
    rows.iter().filter_map(|r| Sel::from_id(r.id())).collect()
}

/// What Enter in the filter box picks: the first group or category shown.
pub fn first_list_row(rows: &[SideRowView]) -> Option<Sel> {
    let row = rows.iter().find(|r| r.is_list_row())?;
    Sel::from_id(row.id())
}

/// The selection `step` rows away (clamped); None when it would not move.
pub fn step_sel(order: &[Sel], cur: Option<&Sel>, step: i32) -> Option<Sel> {
    if step == 0 || order.is_empty() {
        return None;
    }
    let at = order.iter().position(|s| Some(s) == cur);
    let next = at.map_or(0, |i| {
        i.saturating_add_signed(step as isize).min(order.len() - 1)
    });
    (at != Some(next)).then(|| order[next].clone())
}

#[cfg(test)]
#[path = "sidebar_tests.rs"]
mod tests;

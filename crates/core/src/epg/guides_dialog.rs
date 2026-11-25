//! Settings → TV guides tab: rows and the add / toggle / move / remove actions.
//! Actions change the DB and return the worker commands the UI must send.
use super::catalog;
use crate::db::Db;
use crate::model::{Guide, GuideId};
use crate::text::ago_secs;
use crate::worker::Command;
use anyhow::Result;
use std::collections::HashSet;

/// What the list shows for one guide.
pub struct GuideRowView {
    pub id: GuideId,
    pub name: String,
    pub detail: String,
    pub enabled: bool,
    pub removable: bool,
    pub error: bool,
}

/// Host of a guide URL; the full URL may carry tokens and is never shown.
pub fn host(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()?
        .host_str()
        .map(|h| h.trim_start_matches("www.").to_string())
}

/// Network errors can quote the guide URL; hide anything that looks like one.
pub fn scrub(err: &str) -> String {
    let words: Vec<&str> = err
        .split_whitespace()
        .map(|w| if w.contains("://") { "<url>" } else { w })
        .collect();
    words.join(" ").chars().take(80).collect()
}

pub fn detail(g: &Guide, covered: usize, now: i64) -> String {
    let base = match (&g.source_id, &g.url) {
        (Some(_), _) | (None, None) => "From your provider".to_string(),
        (None, Some(u)) => host(u).unwrap_or_else(|| "custom guide".into()),
    };
    let channels = if covered == 1 { "channel" } else { "channels" };
    let status = match (&g.last_error, g.refreshed_at) {
        (Some(e), _) => format!("failed: {}", scrub(e)),
        (None, Some(t)) => format!("updated {}", ago_secs(now - t)),
        (None, None) => "never updated".into(),
    };
    format!("{base} · covers {covered} {channels} · {status}")
}

pub fn rows(db: &Db, now: i64) -> Vec<GuideRowView> {
    let guides = db.epg_guides().unwrap_or_default();
    let cover = db.epg_coverage().unwrap_or_default();
    guides
        .iter()
        .map(|g| GuideRowView {
            id: g.id,
            name: g.name.clone(),
            detail: detail(g, cover.get(&g.id).copied().unwrap_or(0), now),
            enabled: g.enabled,
            removable: g.source_id.is_none(),
            error: g.last_error.is_some(),
        })
        .collect()
}

/// Catalog guides for the playlist's countries that are not guides yet, as (url, name).
pub fn suggested(db: &Db) -> Result<Vec<(&'static str, &'static str)>> {
    let have: HashSet<String> = db.epg_guides()?.into_iter().filter_map(|g| g.url).collect();
    let list = catalog::suggested(&db.epg_stream_keys()?);
    Ok(list
        .into_iter()
        .filter(|g| !have.contains(g.url))
        .map(|g| (g.url, g.name))
        .collect())
}

/// Adds every suggested guide; returns the refresh commands and the toast text.
pub fn add_suggested(db: &Db) -> Result<(Vec<Command>, String)> {
    let list = suggested(db)?;
    let mut cmds = Vec::new();
    for (url, name) in &list {
        cmds.push(Command::RefreshEpg(db.add_epg_guide(url, name)?));
    }
    Ok((cmds, format!("Added {} TV guides", list.len())))
}

pub fn add(db: &Db, url: &str) -> Result<Vec<Command>> {
    let url = url.trim();
    let name = host(url).unwrap_or_else(|| "Guide".into());
    Ok(vec![Command::RefreshEpg(db.add_epg_guide(url, &name)?)])
}

pub fn toggle(db: &Db, id: GuideId) -> Result<Vec<Command>> {
    let Some(g) = db.epg_guides()?.into_iter().find(|g| g.id == id) else {
        return Ok(vec![]);
    };
    db.set_epg_guide_enabled(id, !g.enabled)?;
    let mut cmds = vec![Command::RelinkEpg];
    if !g.enabled {
        cmds.push(Command::RefreshEpg(id));
    }
    Ok(cmds)
}

pub fn move_by(db: &Db, id: GuideId, delta: i64) -> Result<Vec<Command>> {
    db.move_epg_guide(id, delta)?;
    Ok(vec![Command::RelinkEpg])
}

pub fn remove(db: &Db, id: GuideId) -> Result<Vec<Command>> {
    db.delete_epg_guide(id)?;
    Ok(vec![Command::RelinkEpg])
}

pub fn remove_added(db: &Db) -> Result<Vec<Command>> {
    db.delete_added_epg_guides()?;
    Ok(vec![Command::RelinkEpg])
}

pub fn refresh_all(db: &Db) -> Result<Vec<Command>> {
    Ok(db
        .epg_guides()?
        .into_iter()
        .filter(|g| g.enabled)
        .map(|g| Command::RefreshEpg(g.id))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guide(source: Option<i64>, url: Option<&str>) -> Guide {
        Guide {
            id: 1,
            source_id: source,
            url: url.map(Into::into),
            name: "g".into(),
            enabled: true,
            position: 0,
            refreshed_at: None,
            last_error: None,
        }
    }

    #[test]
    fn host_only() {
        assert_eq!(
            host("https://www.x.org/a/b?token=1").as_deref(),
            Some("x.org")
        );
        assert_eq!(host("nonsense"), None);
    }

    #[test]
    fn provider_detail() {
        let mut g = guide(Some(1), None);
        g.refreshed_at = Some(1000);
        assert_eq!(
            detail(&g, 5, 1000 + 3 * 3600),
            "From your provider · covers 5 channels · updated 3 h ago"
        );
    }

    #[test]
    fn user_detail_hides_url() {
        let mut g = guide(None, Some("https://h.com/g.xml?k=secret"));
        assert_eq!(detail(&g, 1, 0), "h.com · covers 1 channel · never updated");
        g.last_error = Some("error for url (https://h.com/g.xml?k=secret): 404".into());
        let d = detail(&g, 0, 0);
        assert!(d.contains("failed:") && !d.contains("secret"), "{d}");
    }

    #[test]
    fn scrub_hides_every_url_and_truncates() {
        let s = scrub("GET http://u:pw@h.com/x failed, retry ftp://h2/y now");
        assert_eq!(s, "GET <url> failed, retry <url> now");
        assert!(!s.contains("pw"));
        assert_eq!(scrub(&"word ".repeat(40)).chars().count(), 80);
    }
}

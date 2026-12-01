use super::*;
use crate::db::epg_status::GuideChannelStatus;

fn status(linked: bool, refresh_failed: bool) -> GuideChannelStatus {
    GuideChannelStatus {
        linked,
        refresh_failed,
    }
}

/// One live stream "k" and its id.
fn channel(db: &mut Db, s: SourceId) -> i64 {
    db.replace_source_data(s, &playlist(&["c"], &[("k", "c", "One")]))
        .unwrap();
    db.conn
        .query_row("SELECT id FROM streams WHERE ext_key = 'k'", [], |r| {
            r.get(0)
        })
        .unwrap()
}

fn link(db: &mut Db, s: SourceId, g: GuideId) {
    let l = EpgLink {
        source_id: s,
        stream_key: "k".into(),
        guide_id: g,
        channel: "a".into(),
    };
    db.replace_auto_links(&[l]).unwrap();
}

#[test]
fn unlinked_channel_has_no_failure_without_a_guide_error() {
    let (mut db, _, s) = setup();
    let id = channel(&mut db, s);
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(false, false));
}

#[test]
fn linked_status_follows_the_linked_guide_only() {
    let (mut db, _, s) = setup();
    let id = channel(&mut db, s);
    let prov = db.provider_guide(s).unwrap().unwrap();
    let ext = db.add_epg_guide("http://x/a.xml", "ext").unwrap();
    link(&mut db, s, ext);
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(true, false));
    // an unrelated guide failing is not this channel's problem
    db.set_epg_guide_error(prov, "boom", 5).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(true, false));
    db.set_epg_guide_error(ext, "boom", 5).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(true, true));
    db.replace_guide(ext, &[], &[], 9).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(true, false));
}

#[test]
fn disabled_linked_guide_counts_as_unlinked() {
    let (mut db, _, s) = setup();
    let id = channel(&mut db, s);
    let ext = db.add_epg_guide("http://x/a.xml", "ext").unwrap();
    link(&mut db, s, ext);
    db.set_epg_guide_error(ext, "boom", 5).unwrap();
    db.set_epg_guide_enabled(ext, false).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(false, false));
}

#[test]
fn unlinked_channel_blames_its_own_source_guide_only() {
    let (mut db, p, s) = setup();
    let id = channel(&mut db, s);
    let other = db.add_source(p, &source("B")).unwrap();
    let ext = db.add_epg_guide("http://x/a.xml", "ext").unwrap();
    db.set_epg_guide_error(ext, "boom", 5).unwrap();
    let other_guide = db.provider_guide(other).unwrap().unwrap();
    db.set_epg_guide_error(other_guide, "boom", 5).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(false, false));
    let prov = db.provider_guide(s).unwrap().unwrap();
    db.set_epg_guide_error(prov, "boom", 5).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(false, true));
    db.set_epg_guide_enabled(prov, false).unwrap();
    assert_eq!(db.epg_channel_status(id, s).unwrap(), status(false, false));
}

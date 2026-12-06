mod common;

use parabole_core::db::Db;
use parabole_core::model::Programme;
use parabole_ffi::{EpgSlotItem, ProgrammeItem};

#[test]
fn slots_batch_overlaps_gaps_boundaries_and_negative_entries() {
    let rig = common::rig();
    let core = &rig.core;
    let (one, two, three, film) = (
        rig.id_of("One"),
        rig.id_of("Twelve"),
        rig.id_of("Three"),
        rig.id_of("Film"),
    );
    let mut db = Db::open(&rig.db_path()).unwrap();
    let guide = db
        .add_epg_guide("https://example.test/guide.xml", "Test")
        .unwrap();
    let prog = |channel: &str, start, stop, title: &str, descr: Option<&str>| Programme {
        channel: channel.into(),
        start,
        stop,
        title: title.into(),
        descr: descr.map(str::to_owned),
    };
    let far = 100 + 12 * 3600;
    db.replace_guide(
        guide,
        &[],
        &[
            prog("a", 20, 120, "Overlapping early", None),
            prog("a", 90, 150, "Airing", Some("Details")),
            prog("a", 130, 180, "Overlapping late", None),
            prog("a", 150, 190, "Boundary", None),
            prog("b", 50, 100, "Ended", None),
            prog("b", 105, 200, "After a gap", None),
            prog("c", 100, 150, "Live", None),
            prog("c", far, far + 10, "Far", None),
        ],
        100,
    )
    .unwrap();
    for (stream, channel) in [(one, "a"), (two, "b"), (three, "c")] {
        let info = db.play_info(stream).unwrap();
        db.set_manual_link(info.source_id, &info.key, guide, channel)
            .unwrap();
    }

    let empty = |stream| EpgSlotItem {
        stream,
        current: None,
        next_title: None,
        next_start: None,
    };
    let slots = core
        .epg_slots(vec![two, one, three, film, -1, one], 100)
        .unwrap();
    assert_eq!(
        slots.iter().map(|s| s.stream).collect::<Vec<_>>(),
        [two, one, three, film, -1, one]
    );
    assert_eq!(
        slots[0],
        EpgSlotItem {
            next_title: Some("After a gap".into()),
            next_start: Some(105),
            ..empty(two)
        }
    );
    assert_eq!(
        slots[1],
        EpgSlotItem {
            stream: one,
            current: Some(ProgrammeItem {
                title: "Airing".into(),
                start: 90,
                end: 150,
                description: Some("Details".into())
            }),
            next_title: Some("Boundary".into()),
            next_start: Some(150),
        }
    );
    assert_eq!(slots[2].current.as_ref().unwrap().start, 100);
    assert_eq!(slots[2].next_title.as_deref(), Some("Far"));
    assert_eq!(slots[2].next_start, None);
    assert_eq!(slots[3..], [empty(film), empty(-1), slots[1].clone()]);
    assert_eq!(
        core.epg_slots(vec![one], 150).unwrap()[0]
            .current
            .as_ref()
            .unwrap()
            .title,
        "Boundary"
    );
    assert_eq!(
        core.epg_slots(vec![three], 150).unwrap()[0].next_start,
        Some(far)
    );
    assert_eq!(
        core.epg_slots(vec![three], 99).unwrap()[0].next_start,
        Some(100)
    );

    assert!(core.epg_slots(vec![], 100).unwrap().is_empty());
    let mut batch = vec![-1; 500];
    batch.push(one);
    assert_eq!(core.epg_slots(batch, 100).unwrap().last(), Some(&slots[1]));

    db.set_epg_guide_enabled(guide, false).unwrap();
    assert_eq!(
        core.epg_slots(vec![one, two, three], 100).unwrap(),
        [empty(one), empty(two), empty(three)]
    );
}

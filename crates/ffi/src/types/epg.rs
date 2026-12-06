use parabole_core::epg::grid;
use parabole_core::model::Programme;

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct GridBlock {
    pub title: String,
    pub time: String,
    pub label: String,
    pub x: f32,
    pub w: f32,
    pub now: bool,
}

impl From<grid::Block> for GridBlock {
    fn from(b: grid::Block) -> Self {
        Self {
            title: b.title,
            time: b.time,
            label: b.label,
            x: b.start,
            w: b.width,
            now: b.now,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct GridRow {
    pub id: i64,
    pub name: String,
    pub available: bool,
    pub blocks: Vec<GridBlock>,
    pub note: String,
}

impl From<grid::GridRow> for GridRow {
    fn from(r: grid::GridRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            available: r.available,
            blocks: r.blocks.into_iter().map(Into::into).collect(),
            note: r.note,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct GridTick {
    pub pos: f32,
    pub label: String,
    pub major: bool,
}

impl From<grid::Tick> for GridTick {
    fn from(t: grid::Tick) -> Self {
        Self {
            pos: t.pos,
            label: t.label,
            major: t.major,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct NowNextItem {
    pub stream: i64,
    pub now: Option<String>,
    pub next: Option<String>,
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct EpgSlotItem {
    pub stream: i64,
    pub current: Option<ProgrammeItem>,
    pub next_title: Option<String>,
    pub next_start: Option<i64>,
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct GuidePage {
    pub rows: Vec<GridRow>,
    pub window_label: String,
    pub ticks: Vec<GridTick>,
    pub now_marker: Option<f32>,
    pub total: i64,
    pub page: i64,
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct ProgrammeItem {
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub description: Option<String>,
}

impl From<Programme> for ProgrammeItem {
    fn from(p: Programme) -> Self {
        Self {
            title: p.title,
            start: p.start,
            end: p.stop,
            description: p.descr,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_and_programme_convert() {
        let block = grid::Block {
            start: 0.25,
            width: 0.5,
            title: "News".into(),
            time: "14:00 – 15:30".into(),
            label: "News, 14:00 – 15:30, on now".into(),
            now: true,
        };
        let row = grid::GridRow {
            id: 5,
            name: "BBC One".into(),
            available: true,
            blocks: vec![block],
            note: String::new(),
        };
        let ffi_row = GridRow::from(row);
        assert_eq!(ffi_row.id, 5);
        assert_eq!(ffi_row.blocks.len(), 1);
        assert_eq!(ffi_row.blocks[0].x, 0.25);
        assert_eq!(ffi_row.blocks[0].w, 0.5);
        assert!(ffi_row.blocks[0].now);

        let tick = GridTick::from(grid::Tick {
            pos: 0.5,
            label: "15:00".into(),
            major: true,
        });
        assert_eq!(tick.label, "15:00");
        assert!(tick.major);

        let prog = ProgrammeItem::from(Programme {
            channel: "bbc1".into(),
            start: 100,
            stop: 200,
            title: "News".into(),
            descr: Some("Evening".into()),
        });
        assert_eq!(
            prog,
            ProgrammeItem {
                title: "News".into(),
                start: 100,
                end: 200,
                description: Some("Evening".into()),
            }
        );
    }
}

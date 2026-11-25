//! Applies the effects core's browse logic returns, and runs row actions through it.
use super::{details, groups, series};
use crate::slint_ui::epg;
use crate::slint_ui::state::SlintApp;
use parabole_core::browse::effect::{BrowseEffect, Then, WriteJob};
use parabole_core::browse::row_action::{self, RowEnv};
use parabole_core::worker::Command;

pub use parabole_core::browse::row_action::RowAction;

/// Runs `action` on list row `idx`.
pub fn run(a: &mut SlintApp, idx: usize, action: RowAction) {
    let Some(row) = a.streams.row(idx) else {
        return;
    };
    let env = RowEnv {
        profile: a.profile(),
        sel: a.core.state.sel.as_ref(),
    };
    let effects = row_action::run(&row, action, &env);
    apply_all(a, effects);
}

pub fn apply_all(a: &mut SlintApp, effects: Vec<BrowseEffect>) {
    for fx in effects {
        apply(a, fx);
    }
}

pub fn apply(a: &mut SlintApp, fx: BrowseEffect) {
    match fx {
        BrowseEffect::Write(job) => write(a, job),
        BrowseEffect::StartEdit(filter) => super::edit::start_with_filter(a, filter),
        BrowseEffect::OpenGroupDialog { id, name, add } => {
            groups::open_group_dialog(a, id, name, add);
        }
        BrowseEffect::OpenSeries(row) => series::open(a, &row),
        BrowseEffect::OpenGuide(row) => epg::guide::open(a, &row),
        BrowseEffect::OpenDetails(row) => details::open(a, &row),
        BrowseEffect::Play { id, kind } => {
            a.core.play_req = Some(id);
            a.core.worker.send(Command::Play {
                profile: a.profile(),
                stream_id: id,
                kind,
            });
        }
        BrowseEffect::Send(cmd) => a.core.worker.send(cmd),
    }
}

/// Runs the job on the writer thread; then reports its error and does `job.then`.
pub fn write(a: &SlintApp, job: WriteJob) {
    let then = job.then;
    a.write_with(job.run, move |a, ok| after(a, then, ok));
}

fn after(a: &mut SlintApp, then: Then, ok: bool) {
    match then {
        Then::ReloadCategories => a.reload_categories(),
        Then::ReloadStreams => a.reload_streams(),
        Then::RefreshGroups => groups::refresh_groups(a),
        Then::RefreshGroupsThenStreams => {
            groups::refresh_groups(a);
            a.reload_streams();
        }
        Then::PushSidebar => a.push_sidebar(),
        Then::PushEdit => a.push_edit(),
        Then::SeriesWatched(trakt) => {
            if let (true, Some(cmd)) = (ok, trakt) {
                a.core.worker.send(*cmd);
            }
            series::refresh_progress(a);
        }
        Then::ToastOnOk(text) => {
            if ok {
                a.toast(text);
            }
        }
    }
}

//! Picking a guide channel by hand for the open guide's stream.
use super::guide;
use crate::slint_ui::state::{SlintApp, with_app};
use crate::slint_ui::{AppWindow, BrowseApi};
use parabole_core::epg::pick;
use slint::{ComponentHandle, ModelRc, VecModel};

fn set_hits(a: &mut SlintApp, labels: Vec<slint::SharedString>) {
    if let Some(w) = a.win.upgrade() {
        w.global::<BrowseApi>()
            .set_guide_hits(ModelRc::new(VecModel::from(labels)));
    }
}

fn start(a: &mut SlintApp) {
    if let Some(g) = a.core.guide.as_mut() {
        g.start_pick();
    }
    if let Some(w) = a.win.upgrade() {
        w.global::<BrowseApi>().set_guide_query("".into());
    }
    set_hits(a, Vec::new());
    guide::push(a);
}

fn cancel(a: &mut SlintApp) {
    if let Some(g) = a.core.guide.as_mut() {
        g.cancel_pick();
    }
    guide::push(a);
}

fn query(a: &mut SlintApp, text: &str) {
    let Some(g) = a.core.guide.as_mut() else {
        return;
    };
    match g.search(&a.core.db, text) {
        Ok(labels) => set_hits(a, labels.into_iter().map(Into::into).collect()),
        Err(e) => a.toast(format!("Guide search failed: {e:#}")),
    }
}

fn pick(a: &mut SlintApp, i: usize) {
    let Some(link) = a.core.guide.as_ref().and_then(|g| g.picked(i)) else {
        return;
    };
    let cmd = link.command();
    a.write_with(
        move |db| link.save(db),
        move |a, ok| {
            if ok {
                a.core.worker.send(cmd);
            }
        },
    );
    cancel(a);
}

fn automatic(a: &mut SlintApp) {
    let Some(g) = &a.core.guide else { return };
    let (source, key) = (g.source, g.key.clone());
    a.write_with(
        move |db| pick::unlink(db, source, &key),
        |a, ok| {
            if ok {
                a.core.worker.send(pick::unlink_command());
            }
            guide::push(a);
        },
    );
}

pub fn connect(win: &AppWindow) {
    let api = win.global::<BrowseApi>();
    api.on_guide_pick_start(|| {
        with_app(start);
    });
    api.on_guide_pick_cancel(|| {
        with_app(cancel);
    });
    api.on_guide_auto(|| {
        with_app(automatic);
    });
    api.on_guide_query_edited(|t| {
        with_app(|a| query(a, &t));
    });
    api.on_guide_hit_picked(|i| {
        with_app(|a| pick(a, usize::try_from(i).unwrap_or(usize::MAX)));
    });
}

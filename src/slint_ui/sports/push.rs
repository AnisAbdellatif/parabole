//! Pushes the area's state into `SportsApi`.
use super::{local_tz, now};
use crate::slint_ui::images::Size;
use crate::slint_ui::state::SlintApp;
use crate::slint_ui::{SportsApi, SportsChannel, SportsRow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

pub(super) fn push(a: &SlintApp) {
    let Some(w) = a.win.upgrade() else { return };
    let v = a.core.sports.view(now(), &local_tz());
    let rows: Vec<SportsRow> = v
        .rows
        .into_iter()
        .map(|r| SportsRow {
            key: r.key.into(),
            section: r.section.into(),
            collapsed: r.collapsed,
            time: r.time.into(),
            live: r.live,
            home: r.home.into(),
            away: r.away.into(),
            home_logo: a.images.get(&r.home_logo, Size::Logo).unwrap_or_default(),
            away_logo: a.images.get(&r.away_logo, Size::Logo).unwrap_or_default(),
            home_score: r.home_score.into(),
            away_score: r.away_score.into(),
            langs: r.langs.into(),
        })
        .collect();
    let channels: Vec<SportsChannel> = v
        .channels
        .into_iter()
        .map(|c| SportsChannel {
            header: c.header,
            text: c.text.into(),
            channel: c.channel.into(),
        })
        .collect();
    let names: Vec<SharedString> = v.sport_names.into_iter().map(Into::into).collect();
    let api = w.global::<SportsApi>();
    api.set_sport(v.sport_index);
    api.set_sport_names(ModelRc::new(VecModel::from(names)));
    api.set_rows(ModelRc::new(VecModel::from(rows)));
    api.set_cursor(v.cursor);
    api.set_detail_title(v.detail_title.into());
    api.set_detail_sub(v.detail_sub.into());
    api.set_channels(ModelRc::new(VecModel::from(channels)));
    api.set_status(v.status.into());
    api.set_filter(v.filter);
    api.set_live_count(v.live_count);
    api.set_day_label(v.day_label.into());
    api.set_can_prev(v.can_prev);
    api.set_can_next(v.can_next);
    api.set_day_enabled(v.day_enabled);
    api.set_empty_text(v.empty_text.into());
}

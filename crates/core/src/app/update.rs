use super::AppCore;
use super::events::UiEffect;
use crate::update::InstallOutcome;
use crate::worker::UpdateEvent;

pub(super) fn reduce(core: &mut AppCore, ev: UpdateEvent) -> Vec<UiEffect> {
    let toast = |s: String| vec![UiEffect::Toast(s)];
    match ev {
        UpdateEvent::Available(offer) => {
            let msg = format!(
                "Parabole {} is available. Command palette: Install update.",
                offer.version
            );
            core.update = Some(offer);
            toast(msg)
        }
        UpdateEvent::UpToDate { manual } => {
            core.update = None;
            if manual {
                toast("Parabole is up to date.".into())
            } else {
                Vec::new()
            }
        }
        UpdateEvent::Failed { manual, message } => {
            if manual {
                toast(format!("Update failed: {message}"))
            } else {
                Vec::new()
            }
        }
        UpdateEvent::Channel(c) => toast(format!("Update channel: {}", c.id())),
        UpdateEvent::Installed(InstallOutcome::Restart) => vec![UiEffect::Quit],
        UpdateEvent::Installed(InstallOutcome::Saved(path)) => toast(format!(
            "Update saved to {}. Install it by hand.",
            path.display()
        )),
    }
}

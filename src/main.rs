#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    let result = parabole::slint_ui::run();
    // launched from Finder/Explorer there is no terminal: show why it couldn't start
    if let Err(e) = &result {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Parabole")
            .set_description(format!("Parabole could not start:\n\n{e:#}"))
            .show();
    }
    result
}

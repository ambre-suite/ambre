//! What the rows of the shell in the palette act on: the theme, the
//! settings, the home and the sign-out.

use super::*;

/// Switch the theme of the page and of the account, and say which one holds
/// (`CHROME-311`, `CHROME-467`). The theme follows the account (`SETTINGS-023`).
pub(super) fn toggle_theme(
    theme_ctl: &ambre_canvas::ThemeControl,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    outbox: &crate::outbox::ShellOutbox,
    toasts: Toasts,
) {
    let next = switch_theme(theme_ctl);
    theme_sig.set(next);
    outbox.send(LogicCommand::ChangeSetting {
        change: ambre_client_core::SettingChange::Theme(crate::settings_view::chosen(next)),
    });
    let label = if next == ambre_canvas::Theme::Dark {
        ambre_chrome::commands::tr!("Dark theme")
    } else {
        ambre_chrome::commands::tr!("Light theme")
    };
    toasts.info(label);
}

/// Ask the threads to end the session (`CHROME-312`, `CHROME-469`). The page
/// boots home afresh once the Sync worker confirms, and a refused request
/// leaves the control to press again (`BUS-018`).
pub(super) fn sign_out(outbox: &crate::outbox::ShellOutbox) {
    let _ = outbox.send(LogicCommand::Rest {
        id: ambre_bus::next_request(),
        cmd: RestCommand::Logout,
    });
}

/// What the rows of the shell in the palette act on.
pub(super) struct ShellReach {
    pub(super) theme_ctl: ambre_canvas::ThemeControl,
    pub(super) theme_sig: RwSignal<ambre_canvas::Theme>,
    pub(super) to_logic: crate::outbox::ShellOutbox,
    pub(super) toasts: Toasts,
    pub(super) settings_open: RwSignal<ambre_chrome::Openness>,
    /// Opens the home, as All documents of the Ambre menu does.
    pub(super) home: Callback<()>,
    /// Opens the version history, as the entry of the Ambre menu does.
    pub(super) versions: Callback<()>,
}

/// The sink of the rows of the shell in the palette: each row acts as the
/// control it repeats (`CHROME-465` to `CHROME-469`).
pub(super) fn shell_row_sink(reach: ShellReach) -> Callback<ambre_chrome::ShellRow> {
    use ambre_chrome::ShellRow;
    let ShellReach {
        theme_ctl,
        theme_sig,
        to_logic,
        toasts,
        settings_open,
        home,
        versions,
    } = reach;
    let theme_ctl = StoredValue::new_local(theme_ctl);
    let to_logic = StoredValue::new_local(to_logic);
    Callback::new(move |row| match row {
        ShellRow::ShowPanel => ambre_chrome::show_panel(),
        ShellRow::BackToHome => home.run(()),
        ShellRow::VersionHistory => versions.run(()),
        ShellRow::DarkTheme => theme_ctl.with_value(|ctl| {
            to_logic.with_value(|outbox| toggle_theme(ctl, theme_sig, outbox, toasts));
        }),
        ShellRow::Settings => settings_open.set(ambre_chrome::Openness::Open),
        ShellRow::SignOut => to_logic.with_value(sign_out),
    })
}

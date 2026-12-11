//! What the page makes of the user settings (`ambre-spec-user-settings.md`),
//! testable on the host.
//!
//! The boot reads the boot hint before the first frame, and every
//! `SettingsChanged` of the Logic thread moves the theme and the hint.

use ambre_canvas::Theme;
use ambre_client_core::{BootHint, DocumentLocale, ThemeChoice};

/// The theme `choice` draws, `system` being the theme the system asks for.
pub(crate) const fn rendered(choice: ThemeChoice, system: Theme) -> Theme {
    match choice {
        ThemeChoice::Light => Theme::Light,
        ThemeChoice::Dark => Theme::Dark,
        ThemeChoice::System => system,
    }
}

/// The theme a page boots in: the one the boot hint names, or the theme the
/// system asks for without one (`SETTINGS-032`, `UI-THREAD-065`). The boot
/// reads no other store (`UI-THREAD-066`).
pub(crate) fn boot_theme(hint: Option<&BootHint>, system: Theme) -> Theme {
    hint.map_or(system, |hint| rendered(hint.theme, system))
}

/// The language a page boots in: the one the boot hint names, or the
/// browser's without one (`SETTINGS-033`, `SETTINGS-024`). A hint that names
/// no language takes the browser's too.
pub(crate) fn boot_language(
    hint: Option<&BootHint>,
    browser: &DocumentLocale,
) -> ambre_chrome::commands::Locale {
    let stored = hint.map_or(&DocumentLocale::NONE, |hint| &hint.interface_language);
    ambre_chrome::interface_locale(stored, browser)
}

/// The choice a click on the theme switch writes: the theme it switched to.
pub(crate) const fn chosen(theme: Theme) -> ThemeChoice {
    match theme {
        Theme::Light => ThemeChoice::Light,
        Theme::Dark => ThemeChoice::Dark,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "settings_view_tests.rs"]
mod tests;

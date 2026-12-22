//! The page palette of the Prose view, read from the theme tokens.

use ambre_canvas::theme::Theme;
use ambre_prose::ui::paint::{Ground, PagePalette, ThemeInks};

/// The page palette, read from the theme tokens (`PROSE-UI-014`).
///
/// The ink and the rules are the paper's, the set the print reads too, so
/// no theme reaches them (`PROSE-UI-255`). The dark ground shows the sheet a
/// shade darker, as the mockup does, and no print reads it (`PROSE-UI-302`).
/// The shadow falls on the ground of the theme. The accent and the three
/// statuses are the chrome's own, so a page and the control beside it agree.
pub(crate) fn page_palette(theme: Theme) -> PagePalette {
    let canvas = theme.palette();
    let chrome = theme.chrome_palette();
    let ground = match theme {
        Theme::Dark => Ground::Dark,
        Theme::Light => Ground::Light,
    };
    PagePalette::on_screen(
        ThemeInks {
            sheet_border: canvas.sheet_border,
            accent: chrome.accent,
            warning: chrome.warning,
            success: chrome.success,
            error: chrome.error,
            // The paper is the same in either theme. The marks take the
            // muted ink of the light theme, which reads on it in both
            // (`PROSE-UI-436`).
            muted: Theme::Light.chrome_palette().text_dim,
        },
        ground,
    )
}

//! The heads that show the count of a selection
//! (`features/ambre-spec-prose-word-count.md section 2`). One is the head of
//! the panel, for a reader too. The other heads the menu a phone shows as a
//! sheet.

use ambre_chrome::{PageAccess, PanelContent, PanelSection};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// The panel of the page: `written` for a user who can write, `read` for a
/// reader. A reader selects and copies too, so the head counts their
/// selection (`PROSE-FEAT-521`). The section under it still says read only.
pub(super) fn panel_of(
    signals: ProseSignals,
    written: PanelContent,
    read: Signal<Vec<PanelSection>>,
) -> PanelContent {
    let (title, subtitle) = (written.title, written.subtitle);
    let mut shown = PageAccess::here().panel(written, read);
    let (read_title, read_subtitle) = (shown.title, shown.subtitle);
    let selected = move || signals.selection_count.with(Option::is_some);
    shown.title = Signal::derive(move || {
        if selected() {
            title.get()
        } else {
            read_title.get()
        }
    });
    shown.subtitle = Signal::derive(move || {
        if selected() {
            subtitle.get()
        } else {
            read_subtitle.get()
        }
    });
    shown
}

/// The count the menu of a phone heads: the words and the characters of the
/// selection (`PROSE-FEAT-519`), else the line `head` of the panel.
#[must_use]
pub fn menu_count(signals: ProseSignals, head: Signal<String>) -> Signal<String> {
    Signal::derive(move || {
        signals
            .selection_count
            .get()
            .map_or_else(|| head.get(), crate::ui::status::selection_label)
    })
}

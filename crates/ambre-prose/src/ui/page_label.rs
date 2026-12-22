//! The page in view, and the label at the bottom right of the canvas that
//! names it (`features/ambre-spec-prose-viewport.md section 2`, the page in
//! view).
//!
//! The label is a DOM element over the canvas, outside the document. This
//! view knows the caret, the column and the offset, so it picks the page and
//! publishes a [`PageLabel`]. The status bar reads the same page, so the two
//! never disagree (`PROSE-FEAT-339`).

use crate::message::Page;
use crate::ui::column::PageBreaks;
use crate::ui::state::ProseUiState;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px, View};

/// What the label at the bottom right of the canvas names, and where the
/// canvas ends, in pixels of the view from its corner (`PROSE-UI-428`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageLabel {
    /// The page in view (`PROSE-UI-427`).
    pub page: Pos<Page>,
    /// The pages of the document.
    pub count: Len<Page>,
    /// How wide the canvas is: the label rests left of its right edge.
    pub canvas_width: Px<View>,
    /// How tall the canvas is: the label rests above its foot.
    pub canvas_height: Px<View>,
}

impl PageLabel {
    /// What the label shows: the bare number of the page, `3`, discreet
    /// beside the page (`PROSE-UI-428`). It never reads past the count.
    #[must_use]
    pub fn text(&self) -> String {
        let count = self.count.get().max(1);
        self.page.number().get().min(count).to_string()
    }

    /// What a screen reader hears, in the interface language: `Page 3 of
    /// 12` (`PROSE-UI-429`).
    #[must_use]
    pub fn spoken(&self) -> String {
        let count = self.count.get().max(1);
        let on = self.page.number().get().min(count);
        ambre_commands::trf!("Page {} of {}", "Page {} sur {}", on, count)
    }
}

impl ProseUiState {
    /// The page in view: the page that holds the caret while the caret is on
    /// the canvas. Else it is the page that takes the most of the canvas, the
    /// earlier of two that take as much. `None` for a layout with no page
    /// (`PROSE-UI-427`).
    #[must_use]
    pub fn page_in_view(&self) -> Option<Pos<Page>> {
        let visible = self.column.visible_pages(&self.viewport)?;
        let top = self.viewport.scroll_y;
        let bottom = top + self.viewport.visible_height();
        let caret_page = self
            .caret_span()
            .filter(|&(from, to)| from < bottom && to > top)
            .and_then(|(from, _)| self.column.doc_y_to_page(from))
            .map(|(page, _)| page);
        if caret_page.is_some() {
            return caret_page;
        }
        let shown = |page: Pos<Page>| {
            let start = self.column.page_top_y(page);
            let end = start + self.column.page_height;
            (end.min(bottom) - start.max(top)).max(Px::<Doc>::ZERO)
        };
        // A strict comparison keeps the earlier of two equal shares.
        let first = (visible.start, shown(visible.start));
        let (page, _) = visible.into_iter().fold(first, |best, page| {
            let share = shown(page);
            if share > best.1 { (page, share) } else { best }
        });
        Some(page)
    }

    /// The label at the bottom right of the canvas. `None` while the sheets
    /// touch: hidden page breaks and a flow show no page. A canvas that waits
    /// for its flow shows none either (`PROSE-UI-428`).
    #[must_use]
    pub fn page_label(&self) -> Option<PageLabel> {
        let flow = self.shaped.layout.flow.is_some() || self.wanted_flow().is_some();
        if self.page_breaks == PageBreaks::Hidden || flow {
            return None;
        }
        Some(PageLabel {
            page: self.page_in_view()?,
            count: self.column.page_count,
            canvas_width: self.viewport.width,
            canvas_height: self.viewport.height,
        })
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "page_label_tests.rs"]
mod tests;

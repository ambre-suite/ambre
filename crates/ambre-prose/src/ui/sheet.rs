//! The sheet a page is drawn on, read off the part that holds the page
//! (`PROSE-FEAT-545`).
//!
//! Every reader of the layout asks for the margins, the bands and the width
//! of one page here. Two pages of one document may differ in all of them.

use super::state::ProseUiState;
use crate::logic::layout::pass::PartLayout;
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, Page};
use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px};
use ambre_draw::Rect;

impl ProseUiState {
    /// The part `page` belongs to.
    pub(crate) fn part(&self, page: Pos<Page>) -> &PartLayout {
        self.shaped.layout.part_on(page)
    }

    /// Where the text of `page` starts on the column: right of its left
    /// margin, and below its header.
    pub(crate) fn text_corner(&self, page: Pos<Page>) -> Point<Px<Doc>> {
        let part = self.part(page);
        Point::new(
            self.column.page_left(page) + part.sheet.margin_left,
            self.column.page_top_y(page) + part.body_top(),
        )
    }

    /// The sheet of `page` on the column.
    pub(crate) fn sheet_rect(&self, page: Pos<Page>) -> Rect {
        let sheet = &self.part(page).sheet;
        let x = f64::from(self.column.page_left(page).get());
        let y = f64::from(self.column.page_top_y(page).get());
        Rect::new(
            x,
            y,
            x + f64::from(sheet.page_width.get()),
            y + f64::from(sheet.page_height.get()),
        )
    }

    /// The page that holds `block`: the first one it is on. For a band it is
    /// the page of its caret, and for a note the page that draws it.
    pub(crate) fn page_of(&self, block: BlockId) -> Option<Pos<Page>> {
        let id = tree_id(block);
        let table = self.cell_top(block).map(|(table, _)| table);
        self.shaped
            .index_of(&table.unwrap_or(id))
            .and_then(|index| self.shaped.block(index))
            .map(|placed| placed.page_start)
            .or_else(|| self.note_page(block))
            .or_else(|| self.band.page.filter(|_| self.is_band(block)))
    }

    /// The width of the text of the part that holds `block`.
    pub(crate) fn text_width(&self, block: BlockId) -> Px<Doc> {
        let page = self.page_of(block).unwrap_or(Pos::<Page>::ZERO);
        self.part(page).sheet.content_width
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "sheet_tests.rs"]
mod tests;

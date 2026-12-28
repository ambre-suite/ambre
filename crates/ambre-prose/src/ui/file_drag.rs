//! A file dragged over the page, and the line that shows where its picture
//! lands (`features/ambre-spec-prose-images.md section 4`).
//!
//! A picture stands between two blocks of the text and never inside one. So
//! the line runs across the text, at the nearest gap between two blocks.

use ambre_core::index::Pos;
use ambre_core::{Count, Doc, Payload, Point, Px, View};
use ambre_draw::{DrawSurface, Rect};

use crate::logic::document::numbering::ListDepth;
use crate::logic::layout::run::Flow;
use crate::logic::outcome::block_id;
use crate::message::{DropPlace, Page, ProseCommand};
use crate::ui::column::DocPos;
use crate::ui::state::ProseUiState;
use crate::ui::walk::PagePalette;

/// The thickness of the line, in screen pixels. It is the same at every zoom.
const LINE: Px<View> = Px::<View>::new(2.0);

/// One step of a drag of files over the page, as the shell hears it.
#[derive(Clone, Debug, PartialEq)]
pub enum FileDrag {
    /// Pictures are over the page at a point. The last one before a drop
    /// decides where they land.
    Over(Point<Px<View>>),
    /// The drag left, or ended with no picture.
    Left,
    /// The pictures of a drop, read whole.
    Pictures(Vec<Payload<ambre_client_core::FileBytes>>),
}

/// Where the pictures of a drag land, and where the line is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FilePlace {
    pub place: DropPlace,
    pub(super) page: Pos<Page>,
    /// The line, from the top of the body of `page`.
    y: Px<Doc>,
}

impl ProseUiState {
    /// Follow one step of a drag of files. The pictures of a drop answer the
    /// command that inserts them where the line stood (`PROSE-UI-599`).
    pub fn take_file_drag(&mut self, step: FileDrag) -> Option<ProseCommand> {
        match step {
            FileDrag::Over(at) => {
                self.file_place = self.file_place_at(at);
                None
            }
            FileDrag::Left => {
                self.file_place = None;
                None
            }
            FileDrag::Pictures(files) => {
                let place = self.file_place.take().map(|at| at.place);
                Some(ProseCommand::InsertPictures { place, files })
            }
        }
    }

    /// The place the line of a dragged picture shows, while one is dragged.
    #[must_use]
    pub fn dragged_place(&self) -> Option<DropPlace> {
        self.file_place.map(|at| at.place)
    }

    /// The gap between two blocks nearest to a canvas point.
    pub(super) fn file_place_at(&self, at: Point<Px<View>>) -> Option<FilePlace> {
        let DocPos::OnPage {
            page, y_in_page, ..
        } = self.column.screen_to_doc(&self.viewport, at)
        else {
            return None;
        };
        let y = y_in_page - self.shaped.layout.body_top();
        let (pieces, _) = self.pieces(page);
        let under = pieces
            .iter()
            .take_while(|piece| y >= piece.fragment.top)
            .last()
            .or(pieces.first())?;
        let block = self.shaped.block(under.index)?;
        let nested = |index| !self.depth_of(index).is_zero();
        let top = under.fragment.top;
        let middle = top + under.fragment.height / 2.0;
        // A block cut by a page has one of its two gaps on this page at most.
        let starts = page == block.page_start;
        let ends = page == block.last_page();
        if starts && !nested(under.index) && (!ends || y < middle) {
            return Some(FilePlace {
                place: DropPlace::Before(block_id(block.block_id)),
                page,
                y: top,
            });
        }
        // The items nested in a list item stay with it, so the picture lands
        // after the last of them.
        let last = pieces
            .iter()
            .skip_while(|piece| piece.index <= under.index)
            .take_while(|piece| nested(piece.index))
            .last()
            .unwrap_or(under);
        let block = self.shaped.block(last.index)?;
        Some(FilePlace {
            place: DropPlace::After(block_id(block.block_id)),
            page,
            y: last.fragment.top + last.fragment.height,
        })
    }

    /// How deep the block at `index` nests in a list, zero at the top.
    pub(super) fn depth_of(&self, index: Pos<Flow>) -> Count<ListDepth> {
        let id = self.shaped.block(index).map(|block| block.block_id);
        id.and_then(|id| self.shaped.markers.get(&id))
            .map(|(_, mark)| mark.depth)
            .unwrap_or_default()
    }

    /// Draw the line over the pages, and the veil of a dragged block, in the column's space.
    pub(crate) fn paint_file_place<S: DrawSurface>(&self, surface: &mut S, palette: &PagePalette) {
        self.paint_block_veil(surface, palette);
        let Some(at) = self.file_place else {
            return;
        };
        let layout = &self.shaped.layout;
        let x = f64::from(layout.margin_left.get());
        let y = f64::from((self.column.page_top_y(at.page) + layout.body_top() + at.y).get());
        let half = f64::from(LINE.get()) / f64::from(self.viewport.scale()) / 2.0;
        let right = x + f64::from(layout.content_width.get());
        surface.fill_rect(Rect::new(x, y - half, right, y + half), palette.accent);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "file_drag_tests.rs"]
mod tests;

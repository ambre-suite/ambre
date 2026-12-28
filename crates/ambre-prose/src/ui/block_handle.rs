//! The handle beside the block under the pointer: a drag moves the block, a
//! press opens its menu (`features/ambre-spec-prose-block-moves.md section 4`).
//!
//! The chrome draws the handle and hears the pointer. This module says where
//! the handle stands, where the block would land, and what the page draws
//! meanwhile. The line of the landing place is the one of a dropped picture.

use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::Consumed;

use crate::logic::layout::run::{Affinity, Flow};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{
    BlockId, BlockType, CursorPosition, DocChar, DropPlace, EditMode, ProseCommand,
};
use crate::ui::band::{BodyBox, ReadsOnly};
use crate::ui::block_moves::Followed;
use crate::ui::cell_selection::CellPickKind;
use crate::ui::column::DocPos;
use crate::ui::file_drag::FilePlace;
use crate::ui::state::ProseUiState;

/// The width and the height of the handle, in screen pixels. It keeps them at
/// every zoom.
pub const HANDLE: (Px<View>, Px<View>) = (Px::<View>::new(22.0), Px::<View>::new(26.0));

/// The room between the handle and the text, in screen pixels.
const HANDLE_GAP: Px<View> = Px::<View>::new(12.0);

/// The picture of the dragged block that goes with the pointer
/// (`PROSE-UI-726`).
#[derive(Clone, PartialEq)]
pub struct BlockGhost {
    /// The first words of the block, or the name of what holds no text.
    pub words: String,
    /// The pointer, on the canvas.
    pub at: Point<Px<View>>,
    /// Where the block stands, which a veil makes paler. The canvas draws
    /// its fills under the glyphs, so the veil lies in the chrome.
    pub from: Vec<BodyBox>,
    /// The width and the height of the canvas, which clips the picture.
    pub canvas: (Px<View>, Px<View>),
}

/// The words are the user's, so a log reads their length alone.
impl std::fmt::Debug for BlockGhost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockGhost")
            .field("words_len", &self.words.len())
            .field("at", &self.at)
            .finish()
    }
}

/// The handle on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownHandle {
    /// The block it moves.
    pub block: BlockId,
    /// Its top left corner on the canvas.
    pub at: Point<Px<View>>,
}

/// One step of the pointer on the handle, as the chrome hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HandleStep {
    /// The pointer pulls the handle of a block.
    Grab(BlockId),
    /// The pointer is over a point of the canvas during the drag.
    Over(Point<Px<View>>),
    /// The pointer lets the block go.
    Drop,
    /// The browser took the pointer away.
    Cancel,
    /// A press with no drag: the menu of a block opens at a point.
    Menu(BlockId, Point<Px<View>>),
}

/// A block a drag holds. It writes nothing until the release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockDrag {
    block: BlockId,
    /// The last point of the pointer, which scrolls the page near an edge.
    pub(super) at: Option<Point<Px<View>>>,
}

impl ProseUiState {
    /// The handle for a pointer at a canvas point (`PROSE-UI-724`). While a
    /// drag holds a block, its handle stays beside it.
    #[must_use]
    pub fn shown_handle(&self, at: Option<Point<Px<View>>>) -> Option<ShownHandle> {
        if let Some(drag) = self.pulled.block {
            return self.handle_of(drag.block);
        }
        // No handle where no block moves (`PROSE-UI-702`).
        let still = self.band.access == ReadsOnly::Reads
            || self.edit_mode == EditMode::Suggesting
            || self.band_focus().is_some()
            || self.note_focus().is_some()
            || self.dragging.is_some();
        if still {
            return None;
        }
        self.handle_of(self.top_block_at(at?)?)
    }

    /// The picture of the dragged block, from the first move to the release
    /// (`PROSE-UI-726`).
    #[must_use]
    pub fn block_ghost(&self) -> Option<BlockGhost> {
        let drag = self.pulled.block?;
        let text = self.shown_text(drag.block).unwrap_or_default();
        let start: String = text.trim().chars().take(80).collect();
        let kind = self.block_layout(drag.block).map(|laid| laid.block_type);
        let words = match kind {
            Some(BlockType::Image) => ambre_commands::tr!("Picture").to_owned(),
            Some(BlockType::Table) => ambre_commands::tr!("Table").to_owned(),
            Some(BlockType::Toc) => ambre_commands::tr!("Table of contents").to_owned(),
            Some(BlockType::PageBreak) => ambre_commands::tr!("Page break").to_owned(),
            Some(BlockType::HRule) => ambre_commands::tr!("Separator").to_owned(),
            _ if start.is_empty() => ambre_commands::tr!("Paragraph").to_owned(),
            _ => start,
        };
        Some(BlockGhost {
            words,
            at: drag.at?,
            from: self.dragged_boxes(drag.block),
            canvas: (self.viewport.width, self.viewport.height),
        })
    }

    /// The block of the page at a canvas point, the margins beside it
    /// included. A nested item answers the item at the top of its list.
    fn top_block_at(&self, at: Point<Px<View>>) -> Option<BlockId> {
        let DocPos::OnPage {
            page,
            x_in_page,
            y_in_page,
        } = self.column.screen_to_doc(&self.viewport, at)
        else {
            return None;
        };
        if x_in_page < Px::<Doc>::ZERO || x_in_page > self.column.page_width {
            return None;
        }
        let y = y_in_page - self.shaped.layout.body_top();
        let (pieces, _) = self.pieces(page);
        let under = pieces
            .iter()
            .take_while(|piece| y >= piece.fragment.top)
            .last()?;
        let last = pieces.last()?.fragment;
        if y > last.top + last.height {
            return None;
        }
        self.top_of(under.index).and_then(|top| self.block_of(top))
    }

    /// The handle of `block`, beside its first line in view.
    fn handle_of(&self, block: BlockId) -> Option<ShownHandle> {
        let index = self.flow_index(&tree_id(block))?;
        let layout = &self.shaped.layout;
        let scale = self.viewport.scale();
        let on_canvas = |y: Px<Doc>| Px::<View>::new((y - self.viewport.scroll_y).get() * scale);
        // The parts of the block and of its nested items, page after page.
        let mut bottom = None;
        for page in self
            .column
            .built_pages(&self.viewport)
            .into_iter()
            .flatten()
        {
            let top_of_page = self.column.page_top_y(page) + layout.body_top();
            let (pieces, _) = self.pieces(page);
            for piece in pieces
                .iter()
                .filter(|piece| self.top_of(piece.index) == Some(index))
            {
                let top = on_canvas(top_of_page + piece.fragment.top);
                let end = on_canvas(top_of_page + piece.fragment.top + piece.fragment.height);
                bottom = Some(end);
                if end <= Px::<View>::ZERO {
                    continue;
                }
                let line = self.first_line(piece.index).map_or(end - top, |line| {
                    Px::<View>::new(line.get() * scale).min(end - top)
                });
                let y = (top + (line - HANDLE.1) / 2.0).max(Px::<View>::ZERO);
                return Some(self.handle_at(block, y));
            }
        }
        // Scrolled out during a drag: the handle waits at the edge.
        bottom.map(|end| self.handle_at(block, end - HANDLE.1))
    }

    /// The handle of `block` at a height of the canvas, in the left margin.
    fn handle_at(&self, block: BlockId, y: Px<View>) -> ShownHandle {
        let margin = self.shaped.layout.margin_left.get() * self.viewport.scale();
        let text = self.column.left(&self.viewport) + Px::<View>::new(margin);
        let x = (text - HANDLE_GAP - HANDLE.0).max(Px::<View>::ZERO);
        ShownHandle {
            block,
            at: Point::new(x, y),
        }
    }

    /// The height of the first line of the block at `index`, if it has text.
    fn first_line(&self, index: Pos<Flow>) -> Option<Px<Doc>> {
        let block = self.block_of(index)?;
        let (top, bottom) = self.flow_span(block, Pos::<DocChar>::ZERO, Affinity::Downstream)?;
        Some(bottom - top)
    }

    fn block_of(&self, index: Pos<Flow>) -> Option<BlockId> {
        Some(block_id(self.shaped.block(index)?.block_id))
    }

    /// The block no item holds, at `index` or before it. `None` when the
    /// layout in view starts under it.
    fn top_of(&self, index: Pos<Flow>) -> Option<Pos<Flow>> {
        let mut at = index;
        while !self.depth_of(at).is_zero() {
            at = at.prev()?;
        }
        self.shaped.block(at).map(|_| at)
    }

    /// The top block before the one at `index`, `None` for the first.
    fn top_before(&self, index: Pos<Flow>) -> Option<BlockId> {
        self.top_of(index.prev()?)
            .and_then(|top| self.block_of(top))
    }

    /// Where `block` lands for a pointer at a canvas point: the block it goes
    /// after, `None` for the first place, and its line. A place that leaves
    /// the block where it is answers `None`.
    fn landing(&self, block: BlockId, at: Point<Px<View>>) -> Option<(Option<BlockId>, FilePlace)> {
        let place = self.file_place_at(at)?;
        let beside = self.flow_index(&tree_id(place.place.block()))?;
        let after = match place.place {
            DropPlace::Before(_) => self.top_before(beside),
            DropPlace::After(_) => self.block_of(self.top_of(beside)?),
        };
        let held = self.top_before(self.flow_index(&tree_id(block))?);
        (after != Some(block) && after != held).then_some((after, place))
    }

    /// Follow one step of the handle. The release answers the command that
    /// moves the block where the line stood (`PROSE-UI-725`).
    pub fn take_handle(&mut self, step: HandleStep) -> Option<ProseCommand> {
        match step {
            HandleStep::Grab(block) => {
                self.pulled.block = Some(BlockDrag { block, at: None });
                None
            }
            HandleStep::Over(at) => {
                self.pull_block(at);
                None
            }
            HandleStep::Cancel => {
                let _ = self.end_block_drag();
                None
            }
            HandleStep::Drop => {
                let drag = self.pulled.block;
                let _ = self.end_block_drag();
                let drag = drag?;
                let (after_id, _) = self.landing(drag.block, drag.at?)?;
                self.enter_block(drag.block);
                self.pulled.followed = self.caret_span().map(|(from, _)| Followed::from(from));
                Some(ProseCommand::MoveBlock {
                    block_id: drag.block,
                    new_parent: None,
                    after_id,
                })
            }
            HandleStep::Menu(block, at) => {
                self.pick_block(block);
                self.menu_at = Some(at);
                None
            }
        }
    }

    /// The dragged block follows the pointer to a canvas point. An Escape
    /// ended the drag when none is held.
    pub(super) fn pull_block(&mut self, at: Point<Px<View>>) {
        let Some(drag) = self.pulled.block.as_mut() else {
            return;
        };
        drag.at = Some(at);
        let block = drag.block;
        self.file_place = self.landing(block, at).map(|(_, place)| place);
    }

    /// Let the dragged block go with nothing written, and say whether a drag
    /// held one.
    fn end_block_drag(&mut self) -> Consumed {
        let held = self.pulled.block.take().is_some();
        if held {
            self.file_place = None;
        }
        Consumed::yes_if(held)
    }

    /// Escape ends the copy of a format, or the drag of a block
    /// (`PROSE-UI-715`).
    pub(super) fn gives_up(&mut self) -> Consumed {
        if self.end_block_drag().is_yes() {
            return Consumed::Yes;
        }
        self.end_format_copy()
    }

    /// Put the caret at the start of `block`, or in the first cell of a table,
    /// unless it is in the block already. The next letter then writes there,
    /// and replaces nothing.
    fn enter_block(&mut self, block: BlockId) {
        let index = self.flow_index(&tree_id(block));
        let held = self.caret_spot().and_then(|(at, _)| {
            let table = self.cell_place(at).map(|(table, ..)| table);
            self.flow_index(&table.unwrap_or(tree_id(at)))
        });
        if held.and_then(|at| self.top_of(at)) != index {
            let into = self.first_cell(block).unwrap_or(block);
            self.set_caret((into, Pos::<DocChar>::ZERO));
        }
    }

    /// The first text of the table `block`, if it is one.
    fn first_cell(&self, block: BlockId) -> Option<BlockId> {
        let table = self.shaped.tables.get(&tree_id(block))?;
        let (cell, _, _) = table.cells.iter().next()?.blocks.iter().next()?;
        Some(block_id(*cell))
    }

    /// Select `block` whole, with the items nested in it, so the commands of
    /// its menu act on it. No bar shows over that selection.
    fn pick_block(&mut self, block: BlockId) {
        self.cell_pick = None;
        self.object_selected = None;
        let start = (block, Pos::<DocChar>::ZERO);
        if let Some(object) = self.object_of(block) {
            self.set_caret(start);
            self.object_selected = Some(object);
            return;
        }
        if let Some(cell) = self.first_cell(block) {
            self.set_caret((cell, Pos::<DocChar>::ZERO));
            self.pick_cells(CellPickKind::Table);
            return;
        }
        let end = self.last_nested(block);
        self.set_caret(start);
        let offset = self.block_len(end).as_end();
        if (end, offset) != start {
            self.cursor = Some(CursorPosition {
                block_id: end,
                offset,
                anchor: Some(start),
            });
        }
        self.bar_dismissed = self.selection();
    }

    /// The last item nested in `block`, or `block` itself.
    fn last_nested(&self, block: BlockId) -> BlockId {
        let Some(index) = self.flow_index(&tree_id(block)) else {
            return block;
        };
        std::iter::successors(Some(index.next()), |at| Some(at.next()))
            .take_while(|at| !self.depth_of(*at).is_zero())
            .last()
            .and_then(|at| self.block_of(at))
            .unwrap_or(block)
    }

    /// Where the dragged block stands in view, a box for each part of it.
    fn dragged_boxes(&self, block: BlockId) -> Vec<BodyBox> {
        let index = self.flow_index(&tree_id(block));
        let layout = &self.shaped.layout;
        let scale = self.viewport.scale();
        let on_canvas = |length: Px<Doc>| Px::<View>::new(length.get() * scale);
        let x = self.column.left(&self.viewport) + on_canvas(layout.margin_left);
        let pages = self.column.built_pages(&self.viewport).into_iter();
        let mut boxes = Vec::new();
        for page in pages.flatten() {
            let top_of_page = self.column.page_top_y(page) + layout.body_top();
            let (pieces, _) = self.pieces(page);
            for piece in pieces
                .iter()
                .filter(|piece| self.top_of(piece.index) == index)
            {
                let top = top_of_page + piece.fragment.top - self.viewport.scroll_y;
                boxes.push((
                    Point::new(x, on_canvas(top)),
                    (
                        on_canvas(layout.content_width),
                        on_canvas(piece.fragment.height),
                    ),
                ));
            }
        }
        boxes
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "block_handle_tests.rs"]
mod tests;

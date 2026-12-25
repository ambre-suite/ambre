//! The headings the navigation list shows, the one the reader is in, and the
//! jump to one (`features/ambre-spec-prose-viewport.md section 2`, the heading
//! in view).
//!
//! The Logic thread reads the list. This view knows the offset and the place
//! of each block in the flow, so it says which heading the reader is in.

use crate::logic::layout::run::Flow;
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, DocChar, HeadingEntry};
use crate::ui::column::FIT_GROUND;
use crate::ui::state::ProseUiState;
use ambre_core::index::Pos;
use ambre_core::{Doc, Px, View};

/// How wide the column of the headings list is. The stylesheet writes the
/// same width (`PROSE-UI-556`).
pub const LIST_WIDTH: Px<View> = Px::<View>::new(248.0);

/// Whether the headings list shows, for this reader alone (`PROSE-UI-552`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadingsList {
    #[default]
    Closed,
    Open,
    /// Open, and the keyboard focus is on its way into it.
    Entered,
}

impl HeadingsList {
    /// What a press of the status bar toggle makes of it.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Closed => Self::Open,
            Self::Open | Self::Entered => Self::Closed,
        }
    }
}

/// Where the headings list goes (`PROSE-UI-556`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadingsDock {
    /// Over the canvas, which keeps its width.
    #[default]
    Floating,
    /// In a column of its own, beside the canvas.
    Docked,
}

impl HeadingsDock {
    /// The word the stylesheet reads.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::Docked => "docked",
        }
    }
}

/// What the headings list asks of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingAsk {
    /// Show a heading. The caret stays, so a phone keeps its keyboard down.
    Show(BlockId),
    /// Show a heading, and put the caret at its start.
    Go(BlockId),
    /// Give the keyboard focus back to the page.
    Page,
}

/// The part of a block that must show for the reader to be in it. The offset
/// of a block is a sum of rounded lengths. The block above it can then keep a
/// fraction of a pixel on the canvas.
const SLIVER: Px<Doc> = Px::<Doc>::new(1.0);

/// The headings as the Logic thread last read them, and what this view keeps
/// of the reader's place among them.
#[derive(Clone, Debug, Default)]
pub struct Headings {
    /// Every heading that holds text, in document order (`PROSE-FEAT-482`).
    pub entries: Vec<HeadingEntry>,
    /// The heading the reader last jumped to.
    held: Option<BlockId>,
    /// The heading last found in view, kept while its pages are on their way.
    shown: Option<BlockId>,
}

impl ProseUiState {
    /// Bring a heading to the top of the canvas (`PROSE-UI-550`).
    ///
    /// Nothing is written and the caret stays (`PROSE-UI-551`). A heading the
    /// list or the layout no longer holds moves nothing: a block that never
    /// comes would hold back every later request for pages. The motion a flick
    /// left stops, or it would carry the column off the heading.
    pub fn go_to_heading(&mut self, heading: BlockId) {
        let Some(placed) = self.placed_block(heading) else {
            return;
        };
        if self.flow_index(&tree_id(placed)).is_none() {
            return;
        }
        self.stop_fling();
        self.headings.held = Some(heading);
        self.reveal_block(placed);
    }

    /// Show a heading and put the caret at its start (`PROSE-UI-557`). One the
    /// list no longer holds moves nothing.
    pub(super) fn caret_to_heading(&mut self, heading: BlockId) {
        if self.placed_block(heading).is_none() {
            return;
        }
        self.go_to_heading(heading);
        self.slash = None;
        self.place_caret(heading, Pos::<DocChar>::ZERO);
    }

    /// Where the headings list goes beside a canvas of the present width
    /// (`PROSE-UI-556`). `beside` is where it stands now: a docked list
    /// already took its width from the canvas.
    ///
    /// The list docks when the page still shows at its printed size next to
    /// it. A narrower canvas would lay the text out again as a flow.
    #[must_use]
    pub fn headings_dock(&self, beside: HeadingsDock) -> HeadingsDock {
        let sheet = self.shaped.layout.sheet_width().get();
        let taken = match beside {
            HeadingsDock::Floating => LIST_WIDTH,
            HeadingsDock::Docked => Px::<View>::ZERO,
        };
        let left = self.viewport.width - taken - FIT_GROUND * 2.0;
        if sheet > 0.0 && sheet <= left.get() {
            HeadingsDock::Docked
        } else {
            HeadingsDock::Floating
        }
    }

    /// The heading the reader is in: the last one at or before the first
    /// block the canvas shows. `None` before the first heading
    /// (`PROSE-UI-548`).
    ///
    /// A heading near the end cannot reach the top of the canvas. So the one
    /// the reader jumped to stays the answer until the column moves
    /// (`PROSE-UI-549`). It reads the headings and the pages on the canvas,
    /// never the document.
    pub fn heading_in_view(&mut self) -> Option<BlockId> {
        self.headings.held = self.still_held();
        if self.headings.held.is_some() {
            self.headings.shown = self.headings.held;
            return self.headings.held;
        }
        // A scroll outran the layout: the last answer stands until the pages
        // of the canvas come.
        if let Some(top) = self.first_block_shown() {
            self.headings.shown = self
                .headings
                .entries
                .iter()
                .rev()
                .find(|entry| {
                    self.flow_index(&tree_id(entry.placed))
                        .is_some_and(|at| at <= top)
                })
                .map(|entry| entry.block_id);
        }
        self.headings.shown
    }

    /// The block a layout places for a heading of the list.
    fn placed_block(&self, heading: BlockId) -> Option<BlockId> {
        self.headings
            .entries
            .iter()
            .find(|entry| entry.block_id == heading)
            .map(|entry| entry.placed)
    }

    /// The heading the reader last jumped to, while the column stands where
    /// the jump left it or still waits for its pages.
    fn still_held(&self) -> Option<BlockId> {
        self.headings.held.filter(|held| {
            self.placed_block(*held).is_some_and(|placed| {
                self.awaited_reveal == Some(placed)
                    || self.block_offset(placed) == Some(self.viewport.scroll_y)
            })
        })
    }

    /// The first block with a part below the top edge of the canvas, `None`
    /// while the layout in force does not carry it.
    fn first_block_shown(&self) -> Option<Pos<Flow>> {
        let (page, within) = self.column.doc_y_to_page(self.viewport.scroll_y)?;
        let body = within - self.shaped.layout.body_top();
        let below = |at: &&Pos<Flow>| {
            self.shaped.block(**at).is_some_and(|block| {
                let (top, height) = if block.page_start == page {
                    (block.y_in_page, block.height)
                } else {
                    let fragment = page.len_from(block.page_start).to_usize() - 1;
                    let height = block.continuation_heights.get(fragment);
                    (Px::<Doc>::ZERO, height.copied().unwrap_or(Px::<Doc>::ZERO))
                };
                top + height > body + SLIVER
            })
        };
        let first = |blocks: &[Pos<Flow>]| blocks.iter().find(below).copied();
        // Past the last block of a page, the reader sees the next page first.
        first(self.shaped.blocks_on(page))
            .or_else(|| self.shaped.blocks_on(page.next()).first().copied())
            .or_else(|| self.shaped.blocks_on(page).last().copied())
    }
}

/// The unit tests of the `headings` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "headings_tests.rs"]
mod tests;

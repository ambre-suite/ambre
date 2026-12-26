//! The flow a narrow canvas reads
//! (`features/ambre-spec-prose-page-rendering.md section 3`).
//!
//! A canvas too narrow for the page at its printed size reads one continuous
//! sheet, its lines broken to its width (`PROSE-UI-354`). The Logic thread
//! lays the flow out. The view decides when to ask for it, from the size it
//! is given and never from a device class (`CHROME-034`). It keeps the line
//! at the top of the canvas when the width changes (`PROSE-UI-359`). Nothing
//! here writes to the document.

use ambre_core::{Doc, Px, View};

use crate::logic::outcome::{block_id, tree_id};
use crate::message::BlockId;
use crate::message::ProseCommand;
use crate::ui::column::FIT_GROUND;
use crate::ui::state::ProseUiState;

/// The ground on each side of the sheet of a flow, in screen pixels, as the
/// phone of the chrome mockup draws it (`PROSE-UI-354`).
pub const FLOW_GROUND: Px<View> = Px::<View>::new(20.0);

/// The block at the top of the canvas, and where in it the top of the
/// canvas sits (`PROSE-UI-359`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlowAnchor {
    pub block: BlockId,
    pub place: AnchorPlace,
}

/// Where the top of the canvas sits on the block of a [`FlowAnchor`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AnchorPlace {
    /// The canvas showed the top of the column: it shows it again, the
    /// ground and the paper above the first line included.
    ColumnTop,
    /// `into` down a block `whole` tall. The same share of the block laid
    /// out at the new width goes back to the top.
    Within { into: Px<Doc>, whole: Px<Doc> },
}

impl ProseUiState {
    /// The width of the flow this canvas reads, in document pixels, or
    /// `None` for the pages (`PROSE-UI-354`, `PROSE-UI-356`).
    ///
    /// The canvas reads the flow when the page at its printed size does not
    /// fit it, less the ground of Fit to window. The flow fills
    /// the canvas less [`FLOW_GROUND`] on each side, at the zoom in force
    /// (`PROSE-UI-360`), and is never wider than the page. `None` before a
    /// layout has said how wide the page is.
    #[must_use]
    pub fn wanted_flow(&self) -> Option<Px<Doc>> {
        let sheet = self.shaped.layout.sheet_width().get();
        let canvas = self.viewport.width.get();
        if sheet <= 0.0 || canvas <= 0.0 {
            return None;
        }
        if sheet <= canvas - FIT_GROUND.get() * 2.0 {
            return None;
        }
        // A flow draws no header and no footer: the pages come back while the
        // caret is in one (`PROSE-UI-607`).
        if self.band_open() {
            return None;
        }
        let room = (canvas - FLOW_GROUND.get() * 2.0) / self.viewport.scale();
        // Whole pixels: a width that moves by a fraction asks for nothing.
        Some(Px::<Doc>::new(room.min(sheet).floor().max(1.0)))
    }

    /// The width of the flow the layout in force shows, `None` for pages.
    #[must_use]
    pub fn shown_flow(&self) -> Option<Px<Doc>> {
        self.shaped
            .layout
            .flow
            .map(|_| self.shaped.layout.page_width)
    }

    /// What to ask the Logic thread when the canvas wants another flow than
    /// the one shown, or the pages back (`PROSE-UI-354`, `PROSE-UI-359`).
    /// `None` when the layout in force is the one wanted, or was asked for.
    pub(crate) fn flow_request(&mut self) -> Option<ProseCommand> {
        if self.shaped.layout.page_count.is_zero() {
            return None;
        }
        let wanted = self.wanted_flow();
        if wanted == self.shown_flow() || self.asked_flow == Some(wanted) {
            return None;
        }
        self.asked_flow = Some(wanted);
        self.flow_anchor = self.top_anchor();
        Some(ProseCommand::FlowWidth {
            width: wanted,
            anchor: self.flow_anchor.map(|anchor| anchor.block),
        })
    }

    /// The block under the top of the canvas, and how far down it.
    fn top_anchor(&self) -> Option<FlowAnchor> {
        let (page, y) = self.column.doc_y_to_page(self.viewport.scroll_y)?;
        let y = y - self.shaped.layout.body_top();
        let mut chosen = None;
        for index in self.blocks_on(page) {
            let Some(block) = self.shaped.block(*index) else {
                continue;
            };
            let tops = self
                .shaped
                .blocks
                .get(&block.block_id)
                .map(|run| run.data().line_tops())
                .unwrap_or_default();
            let Some(piece) = crate::ui::hit::fragment(block, page, &tops) else {
                continue;
            };
            let whole: Px<Doc> = block.height + block.continuation_heights.iter().copied().sum();
            let into = (piece.run_top + (y - piece.top).max(Px::<Doc>::ZERO)).min(whole);
            let place = if self.viewport.scroll_y <= Px::<Doc>::ZERO {
                AnchorPlace::ColumnTop
            } else {
                AnchorPlace::Within { into, whole }
            };
            chosen = Some(FlowAnchor {
                block: block_id(block.block_id),
                place,
            });
            if piece.top + piece.height > y {
                break;
            }
        }
        chosen
    }

    /// Bring the anchor taken when the width was asked back to the top of
    /// the canvas, once a layout at that width carries it (`PROSE-UI-359`).
    pub(crate) fn settle_flow_anchor(&mut self) {
        let Some(anchor) = self.flow_anchor else {
            return;
        };
        let Some(index) = self.shaped.index_of(&tree_id(anchor.block)) else {
            self.flow_anchor = None;
            self.awaited_reveal = Some(anchor.block);
            return;
        };
        self.flow_anchor = None;
        let AnchorPlace::Within {
            into,
            whole: before,
        } = anchor.place
        else {
            self.viewport.scroll_y = Px::<Doc>::ZERO;
            return;
        };
        let Some(block) = self.shaped.block(index) else {
            return;
        };
        let whole: Px<Doc> = block.height + block.continuation_heights.iter().copied().sum();
        let down = if before > Px::<Doc>::ZERO {
            whole * (into / before)
        } else {
            Px::<Doc>::ZERO
        };
        let top = self.column.page_top_y(block.page_start)
            + self.shaped.layout.body_top()
            + block.y_in_page
            + down;
        self.viewport.scroll_y = self.column.clamp_scroll(&self.viewport, top);
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "flow_tests.rs"]
pub(crate) mod tests;

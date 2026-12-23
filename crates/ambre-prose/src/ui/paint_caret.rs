//! The carets and the selections a frame paints: the local caret, the
//! composition, the selections and the carets of the peers
//! (`features/ambre-spec-prose-selection.md section 2`).

use super::paint::{CARET_WIDTH, LocalCaret, ScreenBlock, covered};
use super::walk::PagePalette;
use crate::logic::layout::run::{ParleyRunData, RunChar, RunLine, ShapedRun};
use crate::message::{BlockId, CursorPosition};
use crate::ui::caret::Spot;
use crate::ui::state::ProseUiState;
use crate::ui::walk::{Placed, to_rect};
use crate::ui::walk_run::draw_shape;
use ambre_core::index::Pos;
use ambre_core::{Px, Surface};
use ambre_draw::{DrawSurface, Rect};

/// The tab a remote caret carries above its bar, standing for its label.
const LABEL_TAB: Px<Surface> = Px::<Surface>::new(5.0);

/// The two ends of a selection in flow order, or `None` for a caret alone.
fn ordered(ui: &ProseUiState, cursor: &CursorPosition) -> Option<(Spot, Spot)> {
    let anchor = cursor.anchor?;
    let focus = (cursor.block_id, cursor.offset);
    // A block out of the reading order sorts after every block in it.
    let key = |(block, offset): Spot| {
        let rank = ui.reading_rank(block);
        (rank.is_none(), rank, offset)
    };
    if key(anchor) <= key(focus) {
        Some((anchor, focus))
    } else {
        Some((focus, anchor))
    }
}

impl ProseUiState {
    /// The local caret in block `id`, when it is drawn there: its line and
    /// its box in the run.
    pub(super) fn local_caret(
        &self,
        id: BlockId,
        data: &ParleyRunData,
        local: LocalCaret,
    ) -> Option<(Pos<RunLine>, ambre_draw::BoundingBox)> {
        self.cursor
            .as_ref()
            .filter(|cursor| {
                local == LocalCaret::Shown && cursor.block_id == id && cursor.anchor.is_none()
            })
            // Parted and not yet answered, the block leaves its caret to the
            // paragraph drawn below it (`PROSE-UI-203`).
            .filter(|_| {
                !(self.ghost().is_some()
                    && self
                        .splitting
                        .is_some_and(|split| split.block == id && split.new_block.is_none()))
            })
            .map(|cursor| {
                let laid = self.to_laid(id, cursor.offset);
                (
                    data.line_of(laid, self.caret_affinity),
                    data.caret_box_at(laid, self.caret_affinity),
                )
            })
    }

    /// The composition in progress, shaped for the text composed now, and
    /// its width.
    pub(super) fn composition(&self) -> Option<(Px<Surface>, ShapedRun)> {
        let (shaped_text, shape) = self.compose_shape.as_ref()?;
        (*shaped_text == self.composing).then(|| {
            let width = Px::<Surface>::new(f64::from(shape.data().full_width().get()));
            (width, shape.clone())
        })
    }

    /// Under the glyphs: the local selection, then each peer's.
    pub(super) fn paint_selections<S: DrawSurface>(
        &self,
        surface: &mut S,
        palette: &PagePalette,
        block: &ScreenBlock,
        cells: Option<&crate::ui::cell_selection::CellRange>,
    ) {
        let (id, data, placed) = (block.id, block.run.data(), &block.placed);
        // The local selection counts the document, draft included, as the
        // local caret does. A peer's counts what the Logic thread answered.
        let laid = |(at, offset): Spot| (at, self.to_laid(at, offset));
        let answered = |(at, offset): Spot| (at, offset.as_axis::<RunChar>());
        // A selection of cells tints each cell whole, and draws no text
        // selection (`PROSE-UI-477`).
        if block.local == LocalCaret::Shown
            && cells.is_none()
            && let Some((first, last)) = self
                .cursor
                .as_ref()
                .and_then(|cursor| ordered(self, cursor))
            && let Some(span) = covered(self, id, data.len(), (laid(first), laid(last)))
        {
            for rect in data.range_boxes(span) {
                surface.fill_rect(to_rect(placed, &rect), palette.accent.multiply_alpha(0.2));
            }
        }
        for peer in self.remote_at.get(&id).map_or(&[][..], Vec::as_slice) {
            if let Some((first, last)) = ordered(self, &peer.position)
                && let Some(span) = covered(self, id, data.len(), (answered(first), answered(last)))
            {
                let colour = ambre_draw::peer_color(&peer.user_id).multiply_alpha(1.0 / 6.0);
                for rect in data.range_boxes(span) {
                    surface.fill_rect(to_rect(placed, &rect), colour);
                }
            }
        }
    }

    /// The composition in progress at the local caret, and the caret after
    /// it. It never waits on the document (`PROSE-UI-142`).
    pub(super) fn paint_caret<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        palette: &PagePalette,
        block: &ScreenBlock,
    ) {
        let Some((_, caret)) = self.local_caret(block.id, block.run.data(), block.local) else {
            return;
        };
        let mut rect = to_rect(&block.placed, &caret);
        if let Some((width, shape)) = self.composition() {
            draw_shape(surface, &shape, rect.origin(), palette.text);
            let base = rect.y1 - 1.0;
            surface.stroke_line(
                ambre_draw::Line::new((rect.x0, base), (rect.x0 + width.get(), base)),
                palette.text,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
            rect.x0 += width.get();
        }
        let bar = Rect::new(rect.x0, rect.y0, rect.x0 + CARET_WIDTH.get(), rect.y1);
        surface.fill_rect(bar, palette.accent);
        // The host places the input pipe on this bar (`CHROME-007`).
        self.caret_drawn = Some(self.page_frame.transform_rect_bbox(bar));
    }

    /// The carets of the other peers in one block, each with the tab that
    /// stands for its label.
    pub(super) fn paint_carets<S: DrawSurface>(
        &self,
        surface: &mut S,
        id: BlockId,
        data: &ParleyRunData,
        placed: &Placed,
    ) {
        for peer in self.remote_at.get(&id).map_or(&[][..], Vec::as_slice) {
            let colour = ambre_draw::peer_color(&peer.user_id);
            let caret = to_rect(
                placed,
                &data.caret_box(peer.position.offset.as_axis::<RunChar>()),
            );
            surface.fill_rect(
                Rect::new(caret.x0, caret.y0, caret.x0 + CARET_WIDTH.get(), caret.y1),
                colour.multiply_alpha(0.8),
            );
            surface.fill_rect(
                Rect::new(
                    caret.x0,
                    caret.y0 - LABEL_TAB.get(),
                    caret.x0 + LABEL_TAB.get(),
                    caret.y0,
                ),
                colour,
            );
        }
    }
}

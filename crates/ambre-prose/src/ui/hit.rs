//! From a point on the canvas to a place in the text
//! (`features/ambre-spec-prose-selection.md section 2`).
//!
//! The answer is read off the runs the layout carries, never off a fresh
//! shaping pass (`PROSE-UI-114`). So a block the view culled and never painted
//! answers like any other (`PROSE-UI-172`).

use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::HitTest;
use loro::TreeID;

use crate::logic::document::band::from_page;
use crate::logic::layout::place::{BlockLayout, NOTE_SEPARATOR};
use crate::logic::layout::run::{CellShape, RunChar, TableShape, TextBeside};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, Page};
use crate::message::{DocChar, VAlign};
use crate::ui::column::DocPos;
use crate::ui::provisional::PieceRuns;
use crate::ui::state::ProseUiState;

/// The part of a block one page shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fragment {
    /// The top of the fragment, from the top of the body.
    pub top: Px<Doc>,
    pub height: Px<Doc>,
    /// The top of the fragment's first line, from the top of the run.
    pub run_top: Px<Doc>,
    /// The header rows a table draws again above the fragment, zero for
    /// none (`PROSE-UI-482`). `run_top` then names the run under them.
    pub head: Px<Doc>,
}

/// Where a cell and its text sit, from the top-left corner of its table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CellFrame {
    pub x0: Px<Doc>,
    pub y0: Px<Doc>,
    pub x1: Px<Doc>,
    pub y1: Px<Doc>,
    /// The top-left corner of the text: inside the padding, at the cell's
    /// vertical alignment (`PROSE-UI-180`).
    pub text_x: Px<Doc>,
    pub text_y: Px<Doc>,
}

/// The frame of `cell` in `table`. The view draws and hits it alike.
pub(crate) fn cell_frame(table: &TableShape, cell: &CellShape) -> Option<CellFrame> {
    let y0 = table.row_top(cell.rows.start)?;
    let y1 = table.row_top(cell.rows.end)?;
    let pad = cell.style.padding;
    // The text stands past the top and the left edges (`PROSE-IO-171`).
    let (edge_top, edge_left) = cell
        .style
        .border
        .as_ref()
        .map_or((Px::<Doc>::ZERO, Px::<Doc>::ZERO), |border| {
            (border.top, border.inset_left())
        });
    let room = (y1 - y0 - pad * 2.0 - edge_top - cell.content_height).max(Px::<Doc>::ZERO);
    let shift = match cell.style.valign {
        VAlign::Top => Px::<Doc>::ZERO,
        VAlign::Middle => room / 2.0,
        VAlign::Bottom => room,
    };
    Some(CellFrame {
        x0: cell.x,
        y0,
        x1: cell.x + cell.width,
        y1,
        text_x: cell.x + pad + edge_left,
        text_y: y0 + pad + edge_top + shift,
    })
}

/// The offset a hit reads off the run drawn under the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HitOffset {
    /// Read off a provisional run, which holds the draft: a document offset.
    Drawn(Pos<DocChar>),
    /// Read off the run of the layout in force, which lacks the draft.
    Laid(Pos<RunChar>),
}

impl HitOffset {
    /// The offset read off the run drawn for `block`, in the space that run
    /// counts.
    fn of(ui: &ProseUiState, block: BlockId, offset: Pos<RunChar>) -> Self {
        if ui.provisional_run(block).is_some() {
            Self::Drawn(offset.as_axis::<DocChar>())
        } else {
            Self::Laid(offset)
        }
    }
}

/// The block and the offset under `(x, y)` in `table`, both from its
/// top-left corner, the offset counted in the run held there.
fn cell_hit(table: &TableShape, x: Px<Doc>, y: Px<Doc>) -> Option<(BlockId, Pos<RunChar>)> {
    let (cell, frame) = table.cells.iter().find_map(|cell| {
        let frame = cell_frame(table, cell)?;
        (x >= frame.x0 && x < frame.x1 && y >= frame.y0 && y < frame.y1).then_some((cell, frame))
    })?;
    let y = y - frame.text_y;
    let mut chosen = cell.blocks.first()?;
    for held in &cell.blocks {
        if y >= held.1 {
            chosen = held;
        }
    }
    let (held, top, run) = chosen;
    let id = block_id(*held);
    let data = run.data();
    let x = x - frame.text_x - data.indent();
    let y = (y - *top).clamp(Px::<Doc>::ZERO, data.height().max(Px::<Doc>::ZERO));
    Some((id, data.offset_at(Point::new(x, y))))
}

/// The fragment of `block` on `page`, or `None` when the block shows nothing
/// there.
pub(crate) fn fragment(
    block: &BlockLayout,
    page: Pos<Page>,
    line_tops: &[Px<Doc>],
) -> Option<Fragment> {
    if page == block.page_start {
        return Some(Fragment {
            top: block.y_in_page,
            height: block.height,
            run_top: Px::<Doc>::ZERO,
            head: Px::<Doc>::ZERO,
        });
    }
    let k = page.len_from(block.page_start).to_usize().checked_sub(1)?;
    let height = *block.continuation_heights.get(k)?;
    // A flow cuts at the edge of a slice, so its cut is a distance and not
    // the top of a line (`PROSE-UI-355`).
    if let Some(cut) = block.run_cuts.get(k) {
        return Some(Fragment {
            top: Px::<Doc>::ZERO,
            height,
            run_top: *cut,
            head: Px::<Doc>::ZERO,
        });
    }
    let first_line = block.split_points.get(k)?.to_usize();
    let cut = line_tops
        .get(first_line)
        .copied()
        .unwrap_or(Px::<Doc>::ZERO);
    // The layout kept room for the header above a fragment that starts
    // below it, the rule `place::split` holds (`PROSE-UI-482`).
    let head = if cut >= block.head {
        block.head
    } else {
        Px::<Doc>::ZERO
    };
    Some(Fragment {
        top: Px::<Doc>::ZERO,
        height,
        run_top: cut - head,
        head,
    })
}

/// A band drawn on a page: its block, and its top and bottom from the top of
/// the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BandSlot {
    pub block: TreeID,
    pub top: Px<Doc>,
    pub bottom: Px<Doc>,
}

/// A footnote drawn on a page. It carries its identity, the block holding its
/// text, and its top and bottom from the top of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NoteSlot {
    pub footnote_id: ambre_core::Id<ambre_core::id::Footnote>,
    pub block: TreeID,
    pub top: Px<Doc>,
    pub bottom: Px<Doc>,
    /// Where the separator above the note runs, from the top of the page.
    /// `None` unless the note opens its group and the page shows the rule.
    pub rule: Option<Px<Doc>>,
}

/// The notes `block` calls that a slice `slice` tall shows, each under the
/// block, the separator above the first (`PROSE-UI-362`). A note the edge of
/// a slice cuts shows on both slices.
fn flow_slots(page: Pos<Page>, slice: Px<Doc>, block: &BlockLayout) -> Vec<NoteSlot> {
    let shown = slice * page.get() as f32;
    block
        .notes
        .iter()
        .enumerate()
        .filter_map(|(index, note)| {
            let top = slice * note.page.get() as f32 + note.flow_top? - shown;
            let bottom = top + note.height;
            let rule = top - NOTE_SEPARATOR / 2.0;
            let opens = index == 0 && rule >= Px::<Doc>::ZERO && rule < slice;
            (top < slice && bottom > Px::<Doc>::ZERO || opens).then_some(NoteSlot {
                footnote_id: note.footnote_id,
                block: note.block_id,
                top,
                bottom,
                rule: opens.then_some(rule),
            })
        })
        .collect()
}

/// The block and the offset under a canvas point (`UI-THREAD-001`).
///
/// A point in a header or a footer lands in its text. Elsewhere, a point
/// above the first block of a page lands on that block, and one below the
/// last on the last. `None` for a layout with no page, or a page that shows
/// no block.
impl HitTest for ProseUiState {
    type Target = (BlockId, Pos<DocChar>);

    fn hit_test(&self, at: Point<Px<View>>) -> Option<(BlockId, Pos<DocChar>)> {
        let (block, offset) = self.hit(at)?;
        Some((block, self.doc_of_hit(block, offset)))
    }
}

impl ProseUiState {
    /// The notes `page` draws, in the order of their ordinals. A page stacks
    /// them up from the foot of its body. A flow draws each one under the
    /// block that calls it. The one geometry the painter and the hit-test
    /// both read.
    pub(crate) fn note_slots(&self, page: Pos<Page>) -> Vec<NoteSlot> {
        let layout = &self.shaped.layout;
        let calling = self
            .blocks_on(page)
            .iter()
            .filter_map(|index| self.shaped.block(*index));
        if layout.flow.is_some() {
            return calling
                .flat_map(|block| flow_slots(page, layout.page_height, block))
                .collect();
        }
        let mut notes: Vec<&crate::logic::layout::place::FootnoteLayout> = calling
            .flat_map(|block| block.notes.iter())
            .filter(|note| note.page == page)
            .collect();
        notes.sort_by_key(|note| note.ordinal);
        let total: Px<Doc> = notes.iter().map(|note| note.height).sum();
        let mut y = layout.body_top() + layout.body_height() - total;
        notes
            .into_iter()
            .enumerate()
            .map(|(index, note)| {
                let top = y;
                y += note.height;
                NoteSlot {
                    footnote_id: note.footnote_id,
                    block: note.block_id,
                    top,
                    bottom: y,
                    rule: (index == 0).then_some(top - NOTE_SEPARATOR / 2.0),
                }
            })
            .collect()
    }

    /// The header and the footer `page` draws, where it draws them. The one
    /// geometry the painter and the hit-test both read.
    pub(crate) fn band_slots(&self, page: Pos<Page>) -> Vec<BandSlot> {
        let layout = &self.shaped.layout;
        let first = page == Pos::<Page>::ZERO && layout.bands.different_first_page.has_own();
        let (header_height, footer_height) = if first {
            (layout.header_first_height, layout.footer_first_height)
        } else {
            (layout.header_height, layout.footer_height)
        };
        let top = layout.margin_top;
        let bottom = top + layout.content_height;
        let (header, footer) = layout.bands_on_page(page);
        [
            (header, top, top + header_height),
            (footer, bottom - footer_height, bottom),
        ]
        .into_iter()
        .filter_map(|(band, top, bottom)| {
            Some(BandSlot {
                block: band?.block?,
                top,
                bottom,
            })
        })
        .collect()
    }

    /// Whether `block` is the text of a header, a footer or a note: one
    /// block drawn apart from the flow, which holds its own selection.
    pub(crate) fn is_band(&self, block: BlockId) -> bool {
        let id = tree_id(block);
        self.shaped.layout.bands.register_of(&id).is_some() || self.note_page(block).is_some()
    }

    /// The page a note's text is drawn on, when `block` holds a note's text.
    pub(crate) fn note_page(&self, block: BlockId) -> Option<Pos<Page>> {
        let id = tree_id(block);
        self.shaped
            .layout
            .blocks
            .iter()
            .flat_map(|placed| placed.notes.iter())
            .find(|note| note.block_id == id)
            .map(|note| note.page)
    }

    /// The text of a band or a note under a point of `page`, when the point
    /// is in one.
    fn band_hit(
        &self,
        page: Pos<Page>,
        x_in_page: Px<Doc>,
        y_in_page: Px<Doc>,
    ) -> Option<(BlockId, HitOffset)> {
        let bands = self
            .band_slots(page)
            .into_iter()
            .map(|slot| (slot.block, slot.top, slot.bottom));
        let notes = self
            .note_slots(page)
            .into_iter()
            .map(|slot| (slot.block, slot.top, slot.bottom));
        let (block, top, bottom) = bands
            .chain(notes)
            .find(|(_, top, bottom)| y_in_page >= *top && y_in_page < *bottom)?;
        let slot = BandSlot { block, top, bottom };
        let band = self.shaped.band_pages.get(&(slot.block, page));
        let run = match band {
            Some(band) => band.run.data(),
            None => self.drawn_of(slot.block)?.data(),
        };
        let x = x_in_page - self.shaped.layout.margin_left - run.indent();
        let y = (y_in_page - slot.top).clamp(
            Px::<Doc>::ZERO,
            (slot.bottom - slot.top).max(Px::<Doc>::ZERO),
        );
        let id = block_id(slot.block);
        let at = run.offset_at(Point::new(x, y));
        // The page under the point draws the values of its own fields, and
        // the place is read off them (`PROSE-UI-618`).
        let offset = match band {
            Some(band) => HitOffset::Drawn(self.draft.to_doc(id, from_page(&band.fields, at))),
            None => HitOffset::of(self, id, at),
        };
        Some((id, offset))
    }

    /// The indices of the blocks a page shows, in flow order. Read from the
    /// index built when the layout was taken, never by walking every block.
    pub(crate) fn blocks_on(&self, page: Pos<Page>) -> &[Pos<crate::logic::layout::run::Flow>] {
        self.shaped.blocks_on(page)
    }

    /// The document offset a hit on `block` names.
    pub(crate) fn doc_of_hit(&self, block: BlockId, offset: HitOffset) -> Pos<DocChar> {
        match offset {
            HitOffset::Drawn(doc) => doc,
            HitOffset::Laid(laid) => self.to_doc(block, laid),
        }
    }

    /// The block and the offset under a canvas point, tagged with the run it
    /// was read off. [`HitTest`] gives it as a document offset.
    ///
    /// A point in the paragraph a split opens lands in it once the document
    /// has named it, before a layout carries it (`PROSE-UI-214`).
    pub(crate) fn hit(&self, at: Point<Px<View>>) -> Option<(BlockId, HitOffset)> {
        let DocPos::OnPage {
            page,
            x_in_page,
            y_in_page,
        } = self.column.screen_to_doc(&self.viewport, at)
        else {
            return None;
        };
        // A header, a footer or a note answers like body text (`PROSE-UI-033`,
        // `PROSE-UI-187`).
        if let Some(hit) = self.band_hit(page, x_in_page, y_in_page) {
            return Some(hit);
        }
        let layout = &self.shaped.layout;
        let y_body = y_in_page - layout.body_top();
        let (pieces, ghost_at) = self.pieces(page);
        if let (Some(at), Some(new_block), Some(ghost)) = (
            ghost_at,
            self.splitting.and_then(|split| split.new_block),
            self.provisional.ghost(),
        ) && y_body >= at.top
            && y_body < at.top + at.height
        {
            let run = ghost.run.data();
            let x = x_in_page - layout.margin_left - run.indent();
            return Some((
                new_block,
                HitOffset::Drawn(
                    run.offset_at(Point::new(x, y_body - at.top))
                        .as_axis::<DocChar>(),
                ),
            ));
        }
        let mut chosen: Option<&crate::ui::provisional::Piece> = None;
        // A picture with text beside it answers for its own box alone: the
        // rest of its height is that text (`PROSE-UI-744`).
        let at_x = x_in_page - layout.margin_left;
        let taken = |piece: &&crate::ui::provisional::Piece| {
            let Some(picture) = piece.picture.as_ref() else {
                return true;
            };
            picture.beside != TextBeside::Runs
                || (at_x >= picture.x
                    && at_x < picture.x + picture.width
                    && y_body >= piece.fragment.top
                    && y_body < piece.fragment.top + piece.fragment.height)
        };
        let alone = pieces.len() == 1;
        for piece in pieces.iter().filter(|piece| alone || taken(piece)) {
            let first = chosen.is_none();
            if first || y_body >= piece.fragment.top {
                chosen = Some(piece);
            }
            if y_body < piece.fragment.top + piece.fragment.height {
                break;
            }
        }
        let chosen = chosen?;
        let block = self.shaped.block(chosen.index)?;
        let piece = chosen.fragment;
        // A press in a table lands in the cell under it, in the text drawn
        // there (`PROSE-UI-216`).
        if let Some(table) = &chosen.table {
            let x = x_in_page - layout.margin_left;
            let into =
                (y_body - piece.top).clamp(Px::<Doc>::ZERO, piece.height.max(Px::<Doc>::ZERO));
            // A press on a header drawn again lands in the header itself.
            let y = if into < piece.head {
                into
            } else {
                into + piece.run_top
            };
            if let Some((id, offset)) = cell_hit(table, x, y) {
                // A table drawn with its provisional runs counts the document
                // in them, even once an input replayed since made them stale.
                let drawn = chosen.provisional == PieceRuns::Provisional
                    && self.drawn_provisional_run(id).is_some();
                let offset = if drawn {
                    HitOffset::Drawn(offset.as_axis::<DocChar>())
                } else {
                    HitOffset::Laid(offset)
                };
                return Some((id, offset));
            }
        }
        let offset = match &chosen.run {
            Some(run) => {
                let run = run.data();
                let x = x_in_page - layout.margin_left - run.indent();
                let y = (y_body - piece.top)
                    .clamp(Px::<Doc>::ZERO, piece.height.max(Px::<Doc>::ZERO))
                    + piece.run_top;
                run.offset_at(Point::new(x, y))
            }
            None => Pos::<RunChar>::ZERO,
        };
        let offset = if chosen.provisional == PieceRuns::Provisional {
            HitOffset::Drawn(offset.as_axis::<DocChar>())
        } else {
            HitOffset::Laid(offset)
        };
        Some((block_id(block.block_id), offset))
    }
}

/// The unit tests of the `hit` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "hit_tests.rs"]
mod tests;

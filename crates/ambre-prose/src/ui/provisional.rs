//! The paragraphs the view draws before the document answers
//! (`features/ambre-spec-prose-text-editing.md`).
//!
//! A block the draft changes is shaped again, whole, on the UI thread. Its
//! text is the one in force with the draft laid over it, shaped in the style
//! and at the width of its run. It wraps as the paragraph will
//! (`PROSE-UI-201`), and the text deleted is gone from it (`PROSE-UI-202`). A
//! split draws its block parted and the paragraph it opens below it, the text
//! typed into it included (`PROSE-UI-203`).
//!
//! The runs are kept with what they were shaped from. A frame reads them only
//! while that still holds, and reads the layout in force otherwise.

use ambre_core::index::{IdxVec, Len, Pos, Span};
use std::collections::HashMap;
use std::sync::Arc;

use crate::logic::layout::measure::{MarkedSpan, reshape_paragraph, shape_block};
use crate::logic::layout::run::LayoutVersion;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::{BlockId, Page};
use crate::ui::input::ProseInput;
use ambre_bus::app::grid::Row;
use ambre_core::{Byte, char_len, char_to_byte};
use ambre_core::{Doc, Px};

use crate::logic::layout::run::{RunChar, ShapedRun, TableShape};
use crate::ui::hit::{Fragment, fragment};
use crate::ui::state::ProseUiState;
use ambre_core::Flag as _;

/// A picture and the text beside it, as the walk of a page meets them.
#[derive(Clone, Copy)]
struct BesideGroup {
    /// The foot of the picture, as laid.
    foot: Px<Doc>,
    /// Where the text beside it ends so far, as laid.
    text: Px<Doc>,
    /// How far the text above moved the picture.
    moved: Px<Doc>,
}

impl BesideGroup {
    /// How far the first block under the picture moves, when the text beside
    /// it moved by `shift`.
    fn shift_under(self, shift: Px<Doc>) -> Px<Doc> {
        let foot = |text: Px<Doc>| text.max(self.foot);
        self.moved + foot(self.text + shift - self.moved) - foot(self.text)
    }
}

/// A split sent and not yet laid out. It names the block it parts and the
/// offset it parts at, then the block it minted once the document answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splitting {
    pub block: BlockId,
    pub at: Pos<DocChar>,
    pub new_block: Option<BlockId>,
    /// Whether the block parted takes the slash menu. The block it mints
    /// takes it too, before a layout holds it (`PROSE-UI-499`).
    pub room: crate::ui::slash::MenuRoom,
}

/// What the provisional runs were shaped from: the draft, the layout, the
/// split and the text held behind it.
///
/// The held text is document content, so `Debug` prints its length alone.
#[derive(Clone, PartialEq)]
struct Key {
    generation: ambre_core::Seq<crate::ui::state::DraftRevision>,
    version: ambre_core::Seq<LayoutVersion>,
    splitting: Option<Splitting>,
    held: String,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key")
            .field("generation", &self.generation)
            .field("version", &self.version)
            .field("splitting", &self.splitting)
            .field("held", &ambre_core::Redacted::new(&self.held))
            .finish()
    }
}

/// The provisional runs, and what they were shaped from.
#[derive(Clone, Debug, Default)]
pub struct Provisional {
    key: Option<Key>,
    runs: HashMap<BlockId, ShapedRun>,
    ghost: Option<Ghost>,
}

impl Provisional {
    /// The paragraph a split opens as last drawn, fresh or not.
    pub(crate) fn ghost(&self) -> Option<&Ghost> {
        self.ghost.as_ref()
    }
}

/// The paragraph a split opens, drawn below the block it parts until a
/// layout carries it.
#[derive(Clone, Debug)]
pub(crate) struct Ghost {
    pub below: BlockId,
    pub run: ShapedRun,
    /// Where the caret is drawn in it, while the document has not named it.
    pub caret: Option<Pos<RunChar>>,
}

/// One block a page shows, where the view draws it.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub index: Pos<crate::logic::layout::run::Flow>,
    pub fragment: Fragment,
    pub run: Option<ShapedRun>,
    pub table: Option<Arc<TableShape>>,
    /// The box and the texts of a picture.
    pub picture: Option<Arc<crate::logic::layout::run::PictureShape>>,
    /// Whether `run` is provisional, or `table` holds the provisional runs of
    /// its cell blocks: their offsets are then the document's.
    pub provisional: PieceRuns,
}

ambre_core::define_flag! {
    /// Whether a piece draws the runs the layout carries, or provisional
    /// ones shaped on this thread.
    pub(crate) enum PieceRuns {
        /// The runs the layout carries: their offsets are the run's.
        Laid,
        /// Provisional runs: their offsets are the document's.
        Provisional,
    }
}

/// The marks over `bytes` of a text, counted from its start.
fn clip_marks(marks: &[MarkedSpan], bytes: Span<Byte>) -> Vec<MarkedSpan> {
    marks
        .iter()
        .filter(|mark| mark.end > bytes.start && mark.start < bytes.end)
        .map(|mark| MarkedSpan {
            start: Pos::<Byte>::ZERO + mark.start.max(bytes.start).len_from(bytes.start),
            end: Pos::<Byte>::ZERO + mark.end.min(bytes.end).len_from(bytes.start),
            ..mark.clone()
        })
        .collect()
}

impl ProseUiState {
    /// The text held behind a structural command: typed, not yet sent.
    fn held_text(&self) -> String {
        self.queued
            .iter()
            .map_while(|input| match input {
                ProseInput::Text(text) | ProseInput::ComposeEnd(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn provisional_key(&self) -> Key {
        Key {
            generation: self.draft.generation(),
            version: self.layout_version,
            splitting: self.splitting,
            held: self.held_text(),
        }
    }

    /// Whether the provisional runs read what the view shows now.
    fn provisional_fresh(&self) -> bool {
        self.provisional.key.as_ref() == Some(&self.provisional_key())
    }

    /// Whether the provisional runs were shaped over the layout in force. A
    /// frame draws them then, so a press reads them even when an input
    /// replayed since has made them stale.
    fn provisional_drawn(&self) -> bool {
        self.provisional.key.as_ref().map(|key| key.version) == Some(self.layout_version)
    }

    /// The provisional run a frame draws for `block`, fresh or not.
    pub(crate) fn drawn_provisional_run(&self, block: BlockId) -> Option<&ShapedRun> {
        self.provisional
            .runs
            .get(&block)
            .filter(|_| self.provisional_drawn())
    }

    /// The provisional run of `block`, while it is fresh.
    pub(crate) fn provisional_run(&self, block: BlockId) -> Option<&ShapedRun> {
        if !self.provisional_fresh() {
            return None;
        }
        self.provisional.runs.get(&block)
    }

    /// The run drawn for a block that has one: the provisional one while it
    /// is fresh, the laid one otherwise.
    pub(crate) fn drawn_of(&self, id: loro::TreeID) -> Option<&ShapedRun> {
        self.provisional_run(crate::logic::outcome::block_id(id))
            .or_else(|| self.shaped.blocks.get(&id))
    }

    /// The paragraph a split opens, while it is fresh.
    pub(crate) fn ghost(&self) -> Option<&Ghost> {
        self.provisional
            .ghost
            .as_ref()
            .filter(|_| self.provisional_fresh())
    }

    /// The run a cell block is laid out in, and the width of its cell's
    /// text: the column's, inside the padding.
    pub(crate) fn cell_run(&self, block: BlockId) -> Option<(&ShapedRun, Px<Doc>)> {
        let (cell, run) = self.shaped.cell_run(&tree_id(block))?;
        Some((
            run,
            (cell.width - cell.style.padding * 2.0).max(Px::<Doc>::ZERO),
        ))
    }

    /// `table` with the cell blocks drawn provisionally in place of their
    /// runs, and what it grew. A block pushes the blocks below it in its
    /// cell, and a cell its last row when it outgrows the rows it spans. A
    /// row never shrinks before the answer.
    fn provisional_table(&self, table: &TableShape) -> (TableShape, Px<Doc>) {
        let mut shape = table.clone();
        let rows = table.row_tops.len().saturating_sub(Len::<Row>::ONE);
        let mut growth: IdxVec<Row, Px<Doc>> = vec![Px::<Doc>::ZERO; rows.to_usize()].into();
        for cell in &mut shape.cells {
            let mut shift = Px::<Doc>::ZERO;
            for (block, top, run) in &mut cell.blocks {
                *top += shift;
                if let Some(new) = self
                    .provisional
                    .runs
                    .get(&crate::logic::outcome::block_id(*block))
                {
                    shift += new.data().height() - run.data().height();
                    *run = new.clone();
                }
            }
            if shift == Px::<Doc>::ZERO {
                continue;
            }
            cell.content_height = (cell.content_height + shift).max(Px::<Doc>::ZERO);
            let spanned = match (table.row_top(cell.rows.start), table.row_top(cell.rows.end)) {
                (Some(y0), Some(y1)) => y1 - y0,
                _ => continue,
            };
            let lack = cell.content_height + cell.style.padding * 2.0 - spanned;
            if let Some(slot) = cell.rows.last().and_then(|last| growth.get_mut(last)) {
                *slot = slot.max(lack);
            }
        }
        let mut grown = Px::<Doc>::ZERO;
        for (at, lack) in growth.iter_enumerated() {
            grown += lack.max(Px::<Doc>::ZERO);
            if let Some(top) = shape.row_tops.get_mut(at.next()) {
                *top += grown;
            }
        }
        (shape, grown)
    }

    /// Shape again every block the draft or a split changes, on the
    /// contexts of the thread that paints. Runs already shaped from the
    /// same state are kept.
    pub(crate) fn shape_provisional(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        let key = self.provisional_key();
        if self.provisional.key.as_ref() == Some(&key) {
            return;
        }
        let width = self.shaped.layout.content_width;
        let mut blocks = self.draft.blocks();
        if let Some(split) = self.splitting
            && !blocks.contains(&split.block)
        {
            blocks.push(split.block);
        }
        let mut runs = HashMap::new();
        let mut ghost = None;
        for block in blocks {
            // A block of the flow, a band or a note, at the width of the
            // text; a cell's, at its column's inside the padding.
            let (laid, width) = if self.shaped.carries(&tree_id(block)) || self.is_band(block) {
                let Some(laid) = self.shaped.blocks.get(&tree_id(block)) else {
                    continue;
                };
                (laid.data(), width)
            } else {
                let Some((laid, text_width)) = self.cell_run(block) else {
                    continue;
                };
                (laid.data(), text_width)
            };
            let Some(style) = laid.style().cloned() else {
                continue;
            };
            let mut text = self.draft.text_of(block, laid.text());
            let mut marks = self.draft.marks_of(block, laid.text(), laid.marks());
            if let Some(split) = self.splitting.filter(|split| split.block == block) {
                let cut = char_to_byte(&text, split.at.as_axis::<ambre_core::Char>());
                let end = Len::<Byte>::of(text.len()).as_end();
                let tail = text.get(cut.to_usize()..).unwrap_or("").to_owned();
                let tail_marks = clip_marks(&marks, Span::<Byte>::new(cut, end));
                text.truncate(cut.to_usize());
                marks = clip_marks(&marks, Span::<Byte>::new(Pos::<Byte>::ZERO, cut));
                let (ghost_text, ghost_marks, caret) = match split.new_block {
                    Some(new_block) => (
                        self.draft.text_of(new_block, &tail),
                        self.draft.marks_of(new_block, &tail, &tail_marks),
                        None,
                    ),
                    None => {
                        let held = self.held_text();
                        let n = Len::<Byte>::of(held.len());
                        let mut ghost_marks = tail_marks;
                        for mark in &mut ghost_marks {
                            mark.start += n;
                            mark.end += n;
                        }
                        // The text held takes the marks before the split.
                        let before = laid.marks_before(laid.len().as_end());
                        if !n.is_zero() {
                            ghost_marks.insert(
                                0,
                                MarkedSpan {
                                    start: Pos::<Byte>::ZERO,
                                    end: n.as_end(),
                                    ..before
                                },
                            );
                        }
                        let caret = char_len(&held).as_axis::<RunChar>().as_end();
                        (format!("{held}{tail}"), ghost_marks, Some(caret))
                    }
                };
                // The paragraph it opens starts lower beside a picture.
                let below = match style.beside {
                    None => style.clone(),
                    Some(room) => {
                        let above = shape_block(
                            font_cx,
                            layout_cx,
                            (&text, &marks),
                            &style,
                            style.text_width(width),
                        );
                        crate::logic::layout::measure::EffectiveStyle {
                            beside: room.below(above.data().height()),
                            ..style.clone()
                        }
                    }
                };
                let run = shape_block(
                    font_cx,
                    layout_cx,
                    (&ghost_text, &ghost_marks),
                    &below,
                    style.text_width(width),
                );
                if let Some(new_block) = split.new_block {
                    runs.insert(new_block, run.clone());
                }
                ghost = Some(Ghost {
                    below: block,
                    run,
                    caret,
                });
            }
            // Only the lines around the draft are shaped again; the rest of
            // the laid run is kept (`PROSE-UI-215`).
            let run = reshape_paragraph(
                font_cx,
                layout_cx,
                laid,
                (&text, &marks),
                &style,
                style.text_width(width),
            );
            runs.insert(block, run);
        }
        self.provisional = Provisional {
            key: Some(key),
            runs,
            ghost,
        };
    }

    /// The blocks `page` shows, each where the view draws it, and the
    /// paragraph a split opens when it is drawn there.
    ///
    /// The blocks after a block drawn provisionally move on its last page. They
    /// move by what it grew, and by the paragraph a split opens below it. A
    /// block pushed past the foot of the body is cut there.
    pub(crate) fn pieces(&self, page: Pos<Page>) -> (Vec<Piece>, Option<Fragment>) {
        let body = self.shaped.layout.body_height();
        let drawn = self.provisional_drawn();
        let ghost = self.provisional.ghost.as_ref().filter(|_| drawn);
        let mut shift = Px::<Doc>::ZERO;
        // The picture text runs beside, and where that text ends as laid.
        let mut beside: Option<BesideGroup> = None;
        let mut ghost_at = None;
        let mut pieces = Vec::new();
        for index in self.blocks_on(page) {
            let Some(block) = self.shaped.block(*index) else {
                continue;
            };
            // A block under the picture moves with the lower of the two: the
            // picture, or the text beside it (`PROSE-UI-740`).
            if let Some(group) = beside
                && block.opened.is_none()
            {
                shift = group.shift_under(shift);
            }
            beside = block
                .opened
                .filter(|_| page == block.last_page())
                .map(|opened| {
                    let picture = self.shaped.pictures.contains_key(&block.block_id);
                    BesideGroup {
                        foot: opened.bottom(),
                        text: if picture {
                            block.y_in_page
                        } else {
                            block
                                .continuation_heights
                                .last()
                                .map_or(block.y_in_page + block.height, |height| *height)
                        },
                        moved: match beside.filter(|_| !picture) {
                            Some(group) => group.moved,
                            None => shift,
                        },
                    }
                });
            if let Some(table) = self.shaped.tables.get(&block.block_id) {
                let Some(mut piece) = fragment(block, page, &table.break_tops) else {
                    continue;
                };
                piece.top += shift;
                let mut table = Arc::clone(table);
                let mut provisional = false;
                if drawn && page == block.last_page() {
                    let (grown_table, grown) = self.provisional_table(&table);
                    if grown > Px::<Doc>::ZERO || grown_table.cells != table.cells {
                        piece.height += grown;
                        shift += grown;
                        table = Arc::new(grown_table);
                        provisional = true;
                    }
                }
                if piece.top >= body {
                    continue;
                }
                piece.height = piece.height.min(body - piece.top);
                pieces.push(Piece {
                    index: *index,
                    fragment: piece,
                    run: None,
                    table: Some(table),
                    picture: None,
                    provisional: PieceRuns::from_bool(provisional),
                });
                continue;
            }
            let id = crate::logic::outcome::block_id(block.block_id);
            let laid = self.shaped.blocks.get(&block.block_id);
            let provisional = self.provisional.runs.get(&id).filter(|_| drawn);
            let run = provisional.or(laid).cloned();
            let tops = run
                .as_ref()
                .map(|run| run.data().line_tops())
                .unwrap_or_default();
            let Some(mut piece) = fragment(block, page, &tops) else {
                continue;
            };
            piece.top += shift;
            let last = page == block.last_page();
            if last && let (Some(new), Some(old)) = (provisional, laid) {
                let grown = new.data().height() - old.data().height();
                piece.height = (piece.height + grown).max(Px::<Doc>::ZERO);
                shift += grown;
            }
            if last && let Some(ghost) = ghost.filter(|ghost| ghost.below == id) {
                let height = ghost.run.data().height();
                ghost_at = Some(Fragment {
                    top: piece.top + piece.height,
                    height,
                    run_top: Px::<Doc>::ZERO,
                    head: Px::<Doc>::ZERO,
                });
                shift += height;
            }
            if piece.top >= body {
                continue;
            }
            piece.height = piece.height.min(body - piece.top);
            pieces.push(Piece {
                index: *index,
                fragment: piece,
                run,
                table: None,
                picture: self.shaped.pictures.get(&block.block_id).cloned(),
                provisional: PieceRuns::from_bool(provisional.is_some()),
            });
        }
        let ghost_at = ghost_at
            .filter(|piece| piece.top < body)
            .map(|piece| Fragment {
                height: piece.height.min(body - piece.top),
                ..piece
            });
        (pieces, ghost_at)
    }
}

/// The unit tests of the `provisional` module.
#[cfg(test)]
#[path = "provisional_tests.rs"]
mod tests;

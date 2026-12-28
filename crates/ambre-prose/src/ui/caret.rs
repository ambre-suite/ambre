//! The caret and the selection: where they go, and what a press or a drag
//! makes of them (`features/ambre-spec-prose-selection.md section 2`).
//!
//! Everything here reads the runs of the layout in force and writes view
//! state alone. Nothing shapes a block, and nothing is sent: a selection never
//! enters the document (`PROSE-UI-010`).

use ambre_commands::SelectionMode;
use ambre_core::StepDirection;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::kinetic::EdgeSpeed;

use crate::logic::outcome::{block_id, tree_id};
use crate::message::DocChar;
use crate::message::{BlockId, CursorPosition};

use crate::logic::document::band::{from_page, on_page, past_field};
use crate::logic::layout::run::{Affinity, LineEdge, ParleyRunData, RunChar, RunLine};
use crate::ui::hit::HitOffset;
use crate::ui::presence::Told;
use crate::ui::state::ProseUiState;
use ambre_core::{Instant, PageLoad};

/// A walk of the caret with the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    PageUp,
    PageDown,
    LineStart,
    LineEnd,
    DocStart,
    DocEnd,
}

/// How far one horizontal step of the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepUnit {
    Grapheme,
    Word,
}

/// What a double or a triple press selects around the place it lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectUnit {
    Word,
    Paragraph,
}

/// A place in the text: a block and a code-point offset.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
pub(crate) type Spot = (BlockId, Pos<DocChar>);

impl ProseUiState {
    /// The run the view draws a text block with. A band with a field reads
    /// the run of its page. The provisional one serves while it reads what
    /// the view shows, the laid one otherwise, a cell's included.
    pub(crate) fn run_of(&self, block: BlockId) -> Option<&ParleyRunData> {
        self.page_run(block)
            .map(|band| &band.run)
            .or_else(|| self.provisional_run(block))
            .or_else(|| self.shaped.blocks.get(&tree_id(block)))
            .or_else(|| self.cell_run(block).map(|(run, _)| run))
            .map(|run| run.data())
    }

    /// The text a block shows, the draft laid over the layout in force. A
    /// block in a table cell reads as any other (`PROSE-UI-491`).
    pub(crate) fn shown_text(&self, block: BlockId) -> Option<String> {
        if let Some(run) = self.provisional_run(block) {
            return Some(run.data().text().to_owned());
        }
        Some(self.draft.text_of(block, self.stored_run(block)?.text()))
    }

    /// The first and the last text block of the document, the last with its
    /// length in the layout in force. They hold whether or not the layout in
    /// force carries them (`PROSE-UI-167`).
    pub(crate) fn text_ends(&self) -> Option<(BlockId, BlockId, Len<RunChar>)> {
        let ends = self.shaped.ends()?;
        let last = block_id(ends.last);
        let len = self.run_of(last).map_or(ends.last_len, ParleyRunData::len);
        Some((block_id(ends.first), last, len))
    }

    /// The nearest text block the view holds before `block`, or after it. It
    /// may not touch `block`, so no command reads it.
    pub(crate) fn neighbour(&self, block: BlockId, direction: StepDirection) -> Option<BlockId> {
        let after = direction == StepDirection::Forward;
        let index = self.flow_index(&tree_id(block))?;
        let is_text = |(at, b): &(
            Pos<crate::logic::layout::run::Flow>,
            &crate::logic::layout::place::BlockLayout,
        )| {
            // A layout that still waits for its end may hold a block twice.
            (if after { *at > index } else { *at < index })
                && b.block_id != tree_id(block)
                && self.shaped.blocks.contains_key(&b.block_id)
        };
        let found = if after {
            self.shaped.window_blocks().find(is_text)
        } else {
            self.shaped.window_blocks().rev().find(is_text)
        };
        found.map(|(_, b)| block_id(b.block_id))
    }

    /// How many code points a block holds, the draft typed into it counted.
    pub(crate) fn block_len(&self, block: BlockId) -> Len<DocChar> {
        if let Some(run) = self.provisional_run(block) {
            return run.data().len().as_axis::<DocChar>();
        }
        // The layout names the length of the last text, whatever pages it
        // carries (`PROSE-UI-685`).
        let ends = self.shaped.ends().filter(|e| e.last == tree_id(block));
        let unseen = ends.map_or(Len::<RunChar>::ZERO, |ends| ends.last_len);
        let laid = self.stored_run(block).map_or(unseen, ParleyRunData::len);
        let end = laid.as_end().as_axis::<DocChar>() + self.draft.delta(block);
        end.len_from(Pos::<DocChar>::ZERO)
    }

    /// A document offset, as the run [`Self::run_of`] gives counts it. A laid
    /// run lacks the draft, so the draft is taken out; a provisional one
    /// holds it.
    pub(crate) fn to_laid(&self, block: BlockId, offset: Pos<DocChar>) -> Pos<RunChar> {
        if let Some(band) = self.page_run(block) {
            return on_page(&band.fields, self.draft.to_laid(block, offset));
        }
        if self.provisional_run(block).is_some() {
            return offset.as_axis::<RunChar>();
        }
        self.draft.to_laid(block, offset)
    }

    /// An offset of the run [`Self::run_of`] gives, as the document counts it.
    pub(crate) fn to_doc(&self, block: BlockId, laid: Pos<RunChar>) -> Pos<DocChar> {
        if let Some(band) = self.page_run(block) {
            return self.draft.to_doc(block, from_page(&band.fields, laid));
        }
        if self.provisional_run(block).is_some() {
            return laid.as_axis::<DocChar>();
        }
        self.draft.to_doc(block, laid)
    }

    /// The two ends of the selection in flow order, or `None` for a caret
    /// alone or an empty range (`PROSE-UI-151`).
    #[must_use]
    pub fn selection(&self) -> Option<(Spot, Spot)> {
        let cursor = self.cursor.as_ref()?;
        let anchor = cursor.anchor?;
        let focus = (cursor.block_id, cursor.offset);
        if anchor == focus {
            return None;
        }
        let rank = |spot: Spot| (self.reading_rank(spot.0), spot.1);
        if rank(anchor) <= rank(focus) {
            Some((anchor, focus))
        } else {
            Some((focus, anchor))
        }
    }

    /// Move the caret, or grow the selection to it when `mode` extends it
    /// (`features/ambre-spec-prose-selection.md section 2`).
    ///
    /// A vertical move keeps the column the run of them started from
    /// (`PROSE-UI-034`); any other move ends the run.
    pub fn move_cursor(&mut self, direction: Direction, mode: SelectionMode) {
        self.whole = crate::ui::input::clipboard::Whole::No;
        let Some(cursor) = self.cursor else {
            return;
        };
        let block = cursor.block_id;
        let laid = self.to_laid(block, cursor.offset);
        let affinity = self.caret_affinity;
        let vertical = matches!(
            direction,
            Direction::Up | Direction::Down | Direction::PageUp | Direction::PageDown
        );
        let Some(run) = self.run_of(block) else {
            return;
        };
        let x_goal =
            if vertical {
                let caret = run.caret_box_at(laid, affinity);
                Some(self.x_goal.unwrap_or(
                    self.text_left(block) + run.indent() + Px::<Doc>::new(caret.x0 as f32),
                ))
            } else {
                None
            };
        let next = match direction {
            Direction::Left => self.step(block, laid, StepDirection::Backward, StepUnit::Grapheme),
            Direction::Right => self.step(block, laid, StepDirection::Forward, StepUnit::Grapheme),
            Direction::WordLeft => self.step(block, laid, StepDirection::Backward, StepUnit::Word),
            Direction::WordRight => self.step(block, laid, StepDirection::Forward, StepUnit::Word),
            Direction::Up => self.line_step(block, laid, affinity, StepDirection::Backward, x_goal),
            Direction::Down => {
                self.line_step(block, laid, affinity, StepDirection::Forward, x_goal)
            }
            Direction::PageUp | Direction::PageDown => {
                let down = if direction == Direction::PageDown {
                    StepDirection::Forward
                } else {
                    StepDirection::Backward
                };
                let caret = run.caret_box_at(laid, affinity);
                let line = Px::<Doc>::new(((caret.y1 - caret.y0) as f32).max(1.0));
                let lines = (self.viewport.visible_height() / line).floor().max(1.0) as usize;
                let mut here = (block, laid, affinity);
                for _ in 0..lines {
                    let moved = self.line_step(here.0, here.1, here.2, down, x_goal);
                    if moved == here {
                        break;
                    }
                    here = moved;
                }
                here
            }
            Direction::LineStart | Direction::LineEnd => {
                let edge = if direction == Direction::LineEnd {
                    LineEdge::End
                } else {
                    LineEdge::Start
                };
                let (offset, up) = run.line_edge(laid, affinity, edge);
                (block, offset, up)
            }
            // The text of a header or a footer has its own two ends
            // (`PROSE-UI-619`).
            Direction::DocStart if self.is_band(block) => {
                (block, Pos::<RunChar>::ZERO, Affinity::Downstream)
            }
            Direction::DocEnd if self.is_band(block) => {
                (block, run.len().as_end(), Affinity::Downstream)
            }
            Direction::DocStart => match self.reading_end(StepDirection::Backward) {
                Some(first) => (first, Pos::<RunChar>::ZERO, Affinity::Downstream),
                None => match self.text_ends() {
                    Some((first, ..)) => (first, Pos::<RunChar>::ZERO, Affinity::Downstream),
                    None => (block, laid, affinity),
                },
            },
            Direction::DocEnd => match self.reading_end(StepDirection::Forward) {
                Some(last) => (last, self.laid_end(last), Affinity::Downstream),
                None => match self.text_ends() {
                    Some((_, last, len)) => (last, len.as_end(), Affinity::Downstream),
                    None => (block, laid, affinity),
                },
            },
        };
        // A move that lands on the end of a run lands past any text drafted
        // there (`PROSE-UI-233`). A forward step and a move to a start stop
        // before it.
        let to_end = match direction {
            Direction::DocEnd => self.text_ends().is_some(),
            Direction::Right
            | Direction::WordRight
            | Direction::LineStart
            | Direction::DocStart => false,
            _ => self
                .run_of(next.0)
                .is_some_and(|run| next.1 == run.len().as_end()),
        };
        let offset = if to_end {
            self.block_len(next.0).as_end()
        } else {
            self.to_doc(next.0, next.1)
        };
        // A document end may sit on a page the layout does not carry.
        if !self.holds(next.0) {
            self.awaited_reveal = Some(next.0);
        }
        self.apply_caret((next.0, offset), next.2, x_goal, mode);
    }

    /// One grapheme or one word along the text, into the next block at an
    /// edge. Offsets count the layout in force.
    fn step(
        &self,
        block: BlockId,
        laid: Pos<RunChar>,
        direction: StepDirection,
        unit: StepUnit,
    ) -> (BlockId, Pos<RunChar>, Affinity) {
        let Some(run) = self.run_of(block) else {
            return (block, laid, Affinity::Downstream);
        };
        let inside = match (direction, unit) {
            (StepDirection::Backward, StepUnit::Grapheme) => run.grapheme_before(laid),
            (StepDirection::Forward, StepUnit::Grapheme) => run.grapheme_after(laid),
            (StepDirection::Backward, StepUnit::Word) => run.word_before(laid),
            (StepDirection::Forward, StepUnit::Word) => run.word_after(laid),
        };
        if let Some(offset) = inside {
            // A step into a field goes to its far edge: the field is one
            // character of the document (`PROSE-FEAT-163`).
            let offset = self
                .page_run(block)
                .map_or(offset, |band| past_field(&band.fields, offset, direction));
            return (block, offset, Affinity::Downstream);
        }
        match (self.reading_neighbour(block, direction), direction) {
            (Some(next), StepDirection::Forward) => {
                (next, Pos::<RunChar>::ZERO, Affinity::Downstream)
            }
            (Some(next), StepDirection::Backward) => {
                (next, self.laid_end(next), Affinity::Downstream)
            }
            (None, _) => (block, laid, Affinity::Downstream),
        }
    }

    /// The end of the run the view draws `block` with, zero for none.
    fn laid_end(&self, block: BlockId) -> Pos<RunChar> {
        self.run_of(block)
            .map_or(Len::<RunChar>::ZERO, ParleyRunData::len)
            .as_end()
    }

    /// One wrapped line up or down, at the column `x_goal` holds. Past the
    /// first line or the last, it goes to the next block of the walk. That
    /// block may sit in a cell, under the column, or past a table. At the
    /// ends of the document it goes to the start or the end.
    fn line_step(
        &self,
        block: BlockId,
        laid: Pos<RunChar>,
        affinity: Affinity,
        direction: StepDirection,
        x_goal: Option<Px<Doc>>,
    ) -> (BlockId, Pos<RunChar>, Affinity) {
        let Some(run) = self.run_of(block) else {
            return (block, laid, affinity);
        };
        let down = direction == StepDirection::Forward;
        let x = x_goal.unwrap_or(Px::<Doc>::ZERO);
        let line = run.line_of(laid, affinity);
        let inside = if down {
            (line.next() < run.line_count().as_end()).then_some(line.next())
        } else {
            line.prev()
        };
        if let Some(target) = inside {
            let (offset, up) = run.at_line(target, x - self.text_left(block) - run.indent());
            return (block, offset, up);
        }
        match self.vertical_neighbour(block, direction, x) {
            Some(next) => {
                let Some(next_run) = self.run_of(next) else {
                    return (block, laid, affinity);
                };
                let target = if down {
                    Pos::<RunLine>::ZERO
                } else {
                    next_run
                        .line_count()
                        .as_end()
                        .prev()
                        .unwrap_or(Pos::<RunLine>::ZERO)
                };
                let left = self.text_left(next) + next_run.indent();
                let (offset, up) = next_run.at_line(target, x - left);
                (next, offset, up)
            }
            None if down => (block, run.len().as_end(), Affinity::Downstream),
            None => (block, Pos::<RunChar>::ZERO, Affinity::Downstream),
        }
    }

    /// The common tail of every move: place the caret, keep or clear the
    /// column, extend or collapse the selection, then reveal the caret.
    ///
    /// A move without extension collapses the selection (`PROSE-UI-036`), and
    /// one with it keeps the anchor where it is (`PROSE-UI-160`). Every move
    /// ends here, so none can leave the caret off screen (`PROSE-UI-035`).
    fn apply_caret(
        &mut self,
        next: Spot,
        affinity: Affinity,
        x_goal: Option<Px<Doc>>,
        mode: SelectionMode,
    ) {
        let anchor = match (&self.cursor, mode) {
            (Some(cursor), SelectionMode::Extend) => {
                Some(cursor.anchor.unwrap_or((cursor.block_id, cursor.offset)))
            }
            _ => None,
        };
        self.cursor = Some(CursorPosition {
            block_id: next.0,
            offset: next.1,
            anchor: anchor.filter(|spot| *spot != next),
        });
        self.caret_affinity = affinity;
        self.x_goal = x_goal;
        self.reveal_caret();
    }

    /// After a local insertion, advance the caret past it and reveal it. The
    /// column is dropped: an edit ends a run of vertical moves.
    pub(crate) fn advance_cursor(&mut self, n: Len<DocChar>) {
        let Some(cursor) = &mut self.cursor else {
            return;
        };
        cursor.offset += n;
        cursor.anchor = None;
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
        self.reveal_caret();
    }

    /// Put the caret at a place the view decided, with no selection.
    pub(crate) fn set_caret(&mut self, spot: Spot) {
        self.cursor = Some(CursorPosition {
            block_id: spot.0,
            offset: spot.1,
            anchor: None,
        });
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
    }

    /// Where the caret is drawn, from the top of the column: its top and its
    /// bottom, in document pixels.
    pub(crate) fn caret_span(&self) -> Option<(Px<Doc>, Px<Doc>)> {
        let cursor = self.cursor.as_ref()?;
        if self.reading_rank(cursor.block_id).is_none() {
            let laid = self.to_laid(cursor.block_id, cursor.offset);
            return self.band_caret_span(cursor.block_id, laid);
        }
        self.flow_span(cursor.block_id, cursor.offset, self.caret_affinity)
    }

    /// The span of the column the selection covers, from the top of its
    /// first line to the bottom of its last (`CHROME-278`). `None` with no
    /// selection, or when the layout in force carries neither end.
    pub(crate) fn selection_span(&self) -> Option<(Px<Doc>, Px<Doc>)> {
        let (start, end) = self.selection()?;
        let span = |(block, offset): Spot, affinity: Affinity| {
            if self.reading_rank(block).is_none() {
                return self.band_caret_span(block, self.to_laid(block, offset));
            }
            self.flow_span(block, offset, affinity)
        };
        let top = span(start, Affinity::Downstream).map(|(top, _)| top);
        let bottom = span(end, Affinity::Upstream).map(|(_, bottom)| bottom);
        match (top, bottom) {
            (Some(top), Some(bottom)) => Some((top, bottom.max(top))),
            // An end the layout does not carry lies past the column the
            // layout holds, so the span runs to that edge.
            (Some(top), None) => Some((top, self.column.total_height)),
            (None, Some(bottom)) => Some((Px::<Doc>::ZERO, bottom)),
            (None, None) => None,
        }
    }

    /// Where a caret at a document offset of a body block would be drawn,
    /// from the top of the column. `None` for a block the layout in force
    /// does not carry in its flow.
    pub(crate) fn flow_span(
        &self,
        block_id: BlockId,
        offset: Pos<DocChar>,
        affinity: Affinity,
    ) -> Option<(Px<Doc>, Px<Doc>)> {
        let laid = self.to_laid(block_id, offset);
        let run = self.run_of(block_id)?;
        let caret = run.caret_box_at(laid, affinity);
        // A cell block counts from the top of its table, which is the block
        // the flow places (`PROSE-UI-419`).
        let (index, top) = match self.cell_top(block_id) {
            Some((table, top)) => (self.flow_index(&table)?, top),
            None => (self.flow_index(&tree_id(block_id))?, Px::<Doc>::ZERO),
        };
        let (y0, y1) = (
            top + Px::<Doc>::new(caret.y0 as f32),
            top + Px::<Doc>::new(caret.y1 as f32),
        );
        let (page, piece) = self.flow_piece(index, y0)?;
        let body_top = self.shaped.layout.body_top();
        let base = self.column.page_top_y(page) + body_top + piece.top - piece.run_top;
        Some((base + y0, base + y1))
    }

    /// Scroll the least that brings the caret back into the window
    /// (`PROSE-UI-158`). A caret already in it moves nothing.
    pub(crate) fn reveal_caret(&mut self) {
        let aside = self.band_reveal_span().or_else(|| self.note_reveal_span());
        if let Some(span) = aside.or_else(|| self.caret_span()) {
            self.reveal_span(span);
        }
        self.reveal_band_across();
    }

    /// The match the search stands on.
    pub(crate) fn current_match(&self) -> Option<crate::message::FindMatch> {
        self.find_current
            .and_then(|at| self.find_matches.get(at.to_index()?))
            .copied()
    }

    /// Select the match the search stands on, as the panel closes. With no
    /// match, the selection stays (`PROSE-UI-592`).
    pub(crate) fn select_match(&mut self) {
        let Some(hit) = self.current_match() else {
            return;
        };
        self.whole = crate::ui::input::clipboard::Whole::No;
        self.cursor = Some(CursorPosition {
            block_id: hit.block_id,
            offset: hit.range.end,
            anchor: Some((hit.block_id, hit.range.start)),
        });
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
    }

    /// Bring the current match of the search into the window (`FIND-004`).
    /// A match already in it moves nothing. A match in a block the layout in
    /// force does not carry is asked for, and shown once a layout carries it.
    pub(crate) fn reveal_current_match(&mut self) {
        let Some(hit) = self.current_match() else {
            return;
        };
        self.reveal_text(hit.block_id, hit.range.start);
    }

    /// Bring a place of the text into the window. A place already in it
    /// moves nothing.
    pub(crate) fn reveal_text(&mut self, block: BlockId, offset: Pos<DocChar>) {
        match self.flow_span(block, offset, Affinity::Downstream) {
            Some(span) => self.reveal_span(span),
            None => self.reveal_block(block),
        }
    }

    /// Where the caret of the deleted block `gone` goes, among the blocks
    /// `removed` with it (`PROSE-UI-178`). The flow holds no block of a cell,
    /// so the caret goes beside the deleted block the flow holds. It goes
    /// beside the table when the table stays.
    pub(crate) fn beside_deleted(
        &self,
        gone: BlockId,
        removed: &[BlockId],
    ) -> Option<CursorPosition> {
        std::iter::once(&gone)
            .chain(removed)
            .find_map(|block| self.nearest_confirmed(*block))
            .or_else(|| {
                let (table, _, _) = self.shaped.cell_at(&tree_id(gone))?;
                self.nearest_confirmed(block_id(table))
            })
    }

    /// The confirmed position nearest a deleted block. It is the end of the
    /// text block before it, else the start of the one after it.
    fn nearest_confirmed(&self, gone: BlockId) -> Option<CursorPosition> {
        let index = self.flow_index(&crate::logic::outcome::tree_id(gone))?;
        let text = |(_, block): (
            Pos<crate::logic::layout::run::Flow>,
            &crate::logic::layout::place::BlockLayout,
        )| {
            self.shaped.blocks.get(&block.block_id).map(|run| {
                let len = run.data().len();
                (
                    crate::logic::outcome::block_id(block.block_id),
                    len.as_end().as_axis::<DocChar>(),
                )
            })
        };
        let before = self
            .shaped
            .window_blocks()
            .rev()
            .filter(|(at, _)| *at < index)
            .find_map(text);
        let place = match before {
            Some(found) => Some(found),
            None => self
                .shaped
                .window_blocks()
                .filter(|(at, _)| *at > index)
                .find_map(text)
                .map(|(block, _)| (block, Pos::<DocChar>::ZERO)),
        };
        place.map(|(block_id, offset)| CursorPosition {
            block_id,
            offset,
            anchor: None,
        })
    }

    /// Scroll the least that brings a span of the column into the window.
    pub(super) fn reveal_span(&mut self, (top, bottom): (Px<Doc>, Px<Doc>)) {
        let visible = self.viewport.visible_height();
        let scroll = self.viewport.scroll_y;
        let wanted = if top < scroll {
            top
        } else if bottom > scroll + visible {
            bottom - visible
        } else {
            return;
        };
        self.viewport.scroll_y = self.column.clamp_scroll(&self.viewport, wanted);
    }

    /// Put the caret at the start of a document that opens, so the first
    /// letter lands with no press before it (`PROSE-UI-566`). A caret already
    /// placed stays, and the window does not move. No peer sees this caret
    /// until the user moves it or types (`PROSE-UI-586`).
    pub fn start_caret(&mut self) {
        if let (None, Some((first, ..))) = (self.cursor, self.text_ends()) {
            self.place_caret(first, Pos::<DocChar>::ZERO);
            self.caret_told = self.cursor.map_or(Told::Nothing, Told::Opening);
        }
    }

    /// Select the whole document: the anchor at the start of the first block,
    /// the moving end at the end of the last (`PROSE-UI-167`). The window
    /// stays where it is (`PROSE-UI-168`).
    pub fn select_all(&mut self) {
        // A header or a footer holds its own text (`PROSE-UI-619`).
        if let Some(cursor) = self.cursor.filter(|cursor| self.is_band(cursor.block_id)) {
            self.select_around((cursor.block_id, cursor.offset), SelectUnit::Paragraph);
            return;
        }
        let Some((first, last, _)) = self.text_ends() else {
            return;
        };
        // The end lies past any text drafted at the laid end.
        let end = self.block_len(last).as_end();
        self.cursor = Some(CursorPosition {
            block_id: last,
            offset: end,
            anchor: Some((first, Pos::<DocChar>::ZERO)).filter(|anchor| *anchor != (last, end)),
        });
        self.whole = crate::ui::input::clipboard::Whole::Yes;
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
    }

    /// Escape: keep the selection, dismiss the format bar over it and cancel
    /// a drag in flight (`PROSE-UI-164`, `PROSE-UI-165`). A writer who
    /// presses Escape to leave a menu loses nothing. The caret and the window
    /// stay where they are (`PROSE-UI-166`).
    pub fn escape(&mut self) {
        self.bar_dismissed = self.selection();
        self.dragging = None;
        self.drag_pointer = None;
    }

    /// End the dismissal of the format bar once its selection has gone. The
    /// same range selected again then shows the bar, and the panel and the
    /// menu name it (`PROSE-UI-164`).
    pub(crate) fn settle_bar_dismissal(&mut self) {
        if self.bar_dismissed.is_some() && self.bar_dismissed != self.selection() {
            self.bar_dismissed = None;
        }
    }

    /// The place under a canvas point, in document offsets.
    ///
    /// A point on a block without text resolves to the edge on the pointer's
    /// side (`PROSE-UI-032`). That is the end of the text before it, or the
    /// start of the text after it.
    pub(crate) fn place_at(&self, at: Point<Px<View>>) -> Option<Spot> {
        let (block, offset) = self.hit(at)?;
        if matches!(offset, HitOffset::Drawn(_)) || self.run_of(block).is_some() {
            return Some((block, self.doc_of_hit(block, offset)));
        }
        let x_in_page =
            Px::<Doc>::new((at.x - self.column.left(&self.viewport)).get() / self.viewport.scale());
        // Beside a picture, the side is that of its box, which the alignment
        // moves across the page (`PROSE-UI-496`).
        let content = self
            .shaped
            .pictures
            .get(&tree_id(block))
            .map_or(self.shaped.layout.content_width / 2.0, |picture| {
                picture.x + picture.width / 2.0
            });
        let middle = self.shaped.layout.margin_left + content;
        let (side, other) = if x_in_page >= middle {
            (StepDirection::Forward, StepDirection::Backward)
        } else {
            (StepDirection::Backward, StepDirection::Forward)
        };
        let edge = |next: BlockId, side: StepDirection| match side {
            StepDirection::Forward => (next, Pos::<DocChar>::ZERO),
            StepDirection::Backward => (next, self.block_len(next).as_end()),
        };
        self.neighbour(block, side)
            .map(|next| edge(next, side))
            .or_else(|| self.neighbour(block, other).map(|next| edge(next, other)))
    }

    /// The press of a drag: capture its anchor where it landed
    /// (`PROSE-UI-037`).
    pub(crate) fn start_drag(&mut self, anchor: Spot) {
        self.dragging = Some(anchor);
        self.drag_pointer = None;
        self.autoscroll.stop();
    }

    /// The release of a drag: nothing stays armed (`PROSE-UI-163`). Answers
    /// whether a drag was in flight.
    pub(crate) fn end_drag(&mut self) -> bool {
        self.drag_pointer = None;
        self.autoscroll.stop();
        self.dragging.take().is_some()
    }

    /// Extend a drag to the point under the pointer. The anchor is the one
    /// the press captured (`PROSE-UI-161`), and the window does not scroll
    /// (`PROSE-UI-162`). A pointer near an edge arms the autoscroll.
    pub fn update_drag(&mut self, at: Point<Px<View>>) {
        let Some(anchor) = self.dragging else {
            return;
        };
        self.drag_pointer = Some(at);
        // A pointer off the text resolves on the edge line of the canvas.
        let bottom = (self.viewport.height - Px::<View>::new(1.0)).max(Px::<View>::ZERO);
        let edge = Point::new(at.x, at.y.clamp(Px::<View>::ZERO, bottom));
        let Some(focus) = self.place_at(at).or_else(|| self.place_at(edge)) else {
            return;
        };
        if !self.joins(anchor, focus) {
            return;
        }
        self.cursor = Some(CursorPosition {
            block_id: focus.0,
            offset: focus.1,
            anchor: Some(anchor).filter(|anchor| *anchor != focus),
        });
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
    }

    /// The autoscroll speed the last pointer of a drag asks for, in screen
    /// pixels per millisecond, down for a positive one. It is the shared
    /// edge speed (`KINETIC-007`).
    fn autoscroll_speed(&self) -> Option<EdgeSpeed> {
        let at = self.drag_pointer.filter(|_| self.dragging.is_some())?;
        Some(EdgeSpeed::at(at.y, self.viewport.height))
    }

    /// One autoscroll tick, once a frame (`PROSE-UI-038`). A drag held near
    /// an edge scrolls, and then the last pointer is resolved again, so the
    /// selection follows the text being revealed. Answers whether the view
    /// moved. With no drag in flight nothing is armed (`PROSE-UI-163`).
    pub fn tick_autoscroll(&mut self, now: Instant<PageLoad>) -> bool {
        let speed = self.autoscroll_speed().map(|y| (EdgeSpeed::NONE, y));
        let Some(step) = self.autoscroll.tick(speed, now) else {
            return false;
        };
        let before = self.viewport.scroll_y;
        self.scroll_by(step);
        if let Some(at) = self.drag_pointer {
            self.update_drag(at);
        }
        self.viewport.scroll_y != before
    }

    /// The word under a place, or the whole paragraph, as a selection
    /// (`PROSE-UI-155`, `PROSE-UI-171`).
    pub(crate) fn select_around(&mut self, spot: Spot, unit: SelectUnit) {
        let Some(run) = self.run_of(spot.0) else {
            return;
        };
        // The paragraph ends where the document's text does, past any text
        // drafted at the laid end (`PROSE-UI-171`).
        let (start, end) = match unit {
            SelectUnit::Paragraph => (Pos::<DocChar>::ZERO, self.block_len(spot.0).as_end()),
            SelectUnit::Word => {
                let word = run.word_around(self.to_laid(spot.0, spot.1));
                (
                    self.to_doc(spot.0, word.start),
                    self.to_doc(spot.0, word.end),
                )
            }
        };
        self.cursor = Some(CursorPosition {
            block_id: spot.0,
            offset: end,
            anchor: (start != end).then_some((spot.0, start)),
        });
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
    }
}

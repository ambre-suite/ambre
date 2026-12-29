//! The layout the view holds, the window of pages it asks for, and the scroll
//! over them (`features/ambre-spec-prose-viewport.md`).

use super::column;
use super::highlight::{Highlight, HighlightKind, answered_span};
use crate::logic::layout::run::ShapedLayout;
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, Page, TocEntry};
use crate::message::{DocChar, ProseCommand};
use crate::ui::state::ProseUiState;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px, View};
use ambre_draw::kinetic::ScrollStep;
use loro::TreeID;
use std::collections::HashMap;
use std::sync::Arc;

/// The pages asked for beyond those a frame builds, on each side, so a
/// scroll finds its next pages laid out (`PROSE-UI-211`).
pub const WINDOW_SLACK: Len<Page> = Len::<Page>::new(4);

impl ProseUiState {
    /// Take a layout the Logic thread computed.
    ///
    /// A layout older than the one in force is dropped, so a slow
    /// recomputation never repaints over a newer one (`PROSE-UI-016`). A newer
    /// one replaces it, and its version becomes the view's (`PROSE-UI-121`).
    /// The column is rebuilt from it (`PROSE-UI-131`) and the offset clamped
    /// to the new column (`PROSE-UI-025`). The zoom stays (`PROSE-UI-132`,
    /// `PROSE-UI-299`). A layout of another flow, or of the pages again,
    /// keeps the line at the top of the canvas there (`PROSE-UI-359`). Nothing is shaped: the runs came with the
    /// layout (`PROSE-UI-122`).
    ///
    /// Answers whether the layout was taken.
    pub fn apply_layout(&mut self, shaped: impl Into<Arc<ShapedLayout>>) -> bool {
        let shaped = shaped.into();
        if shaped.version <= self.layout_version {
            return false;
        }
        self.layout_version = shaped.version;
        self.keep_cell_seats();
        let shown_before = self.shown_flow();
        // Built on the Logic thread: taking the layout copies nothing and
        // walks no block (`PROSE-UI-205`).
        self.column = column::PageColumn::with_breaks(&shaped.layout, self.page_breaks);
        self.shaped = shaped;
        self.clamp_scroll();
        if self.shown_flow() != shown_before {
            self.settle_flow_anchor();
        }
        // What the draft confirmed is in these runs now.
        self.draft.laid();
        // The Logic thread lays out the document it holds as it answers. With
        // no answer owed, this layout holds each command sent.
        if self.syncs.is_empty() {
            self.kinds = crate::ui::state::KindsShown::Current;
        }
        if self
            .splitting
            .and_then(|split| split.new_block)
            .is_some_and(|new_block| self.shaped.index_of(&tree_id(new_block)).is_some())
        {
            self.splitting = None;
        }
        self.settle_awaited_block();
        self.settle_bands();
        self.settle_note();
        self.settle_picture();
        self.settle_column_edge();
        self.settle_placed();
        // A request lost on a full channel is made again from here.
        self.asked_pages = None;
        if let Some(block) = self.awaited_reveal
            && self.holds(block)
        {
            self.awaited_reveal = None;
            self.asked_block = None;
            if self.shaped.carries(&tree_id(block)) {
                self.reveal_block(block);
            } else {
                self.reveal_caret();
            }
        }
        true
    }

    /// Bring a caret the document placed in `block` into the window, now and
    /// in the layout its command brings (`PROSE-UI-773`).
    pub(super) fn follow_placed(&mut self, block: BlockId) {
        if self.holds(block) {
            self.reveal_caret();
        }
        self.placed_reveal = Some(block);
    }

    /// Follow a caret the document placed, once a layout came. A page the
    /// layout does not carry is asked for.
    fn settle_placed(&mut self) {
        let Some(block) = self.placed_reveal.take() else {
            return;
        };
        if self.cursor.is_none_or(|caret| caret.block_id != block) {
            return;
        }
        if self.holds(block) {
            self.reveal_caret();
        } else {
            self.awaited_reveal = Some(block);
        }
    }

    /// What to ask the Logic thread so the next frames find their pages laid
    /// out (`PROSE-UI-211`, `PROSE-UI-212`). `None` when the layout in force
    /// carries them.
    ///
    /// The host calls it once a frame and sends what it returns. A request
    /// is made once: the same pages are not asked for again until a layout
    /// comes back without them.
    pub fn window_request(&mut self) -> Option<ProseCommand> {
        if let Some(flow) = self.flow_request() {
            return Some(flow);
        }
        if let Some(block) = self.awaited_reveal {
            if self.asked_block == Some(block) {
                return None;
            }
            self.asked_block = Some(block);
            return Some(ProseCommand::ShowBlock { block_id: block });
        }
        let built = self.column.built_pages(&self.viewport)?;
        let carried = self.shaped.pages();
        let built_last = built.last()?;
        if carried.contains(built.start) && carried.contains(built_last) {
            return None;
        }
        let first = built.start - WINDOW_SLACK;
        let last = built_last + WINDOW_SLACK;
        if self.asked_pages == Some((first, last)) {
            return None;
        }
        self.asked_pages = Some((first, last));
        Some(ProseCommand::ShowPages { first, last })
    }

    /// Scroll by a step of the shared model, down for a positive one.
    ///
    /// The column moves by what the gesture asks, up to its ends
    /// (`PROSE-UI-126`). The zoom and the column stay as they were
    /// (`PROSE-UI-127`). Only the model builds a step, so a distance the view
    /// computed itself does not reach the column (`KINETIC-001`).
    pub fn scroll_by(&mut self, step: ScrollStep) {
        let moved = self.viewport.scroll_y + Px::<Doc>::new(step.y().get() / self.viewport.scale());
        let scrolled = self.column.clamp_scroll(&self.viewport, moved);
        // The Go chip sits where its tap landed, so the text moving from
        // under it closes it.
        if scrolled != self.viewport.scroll_y {
            self.go_to = None;
        }
        // The user looks elsewhere, so no later layout moves them back.
        self.placed_reveal = None;
        self.viewport.scroll_y = scrolled;
    }

    /// Move a page wider than the canvas sideways by `dx` screen pixels,
    /// up to its edges (`PROSE-UI-251`). A page that fits stays centred.
    pub fn scroll_across(&mut self, dx: Px<View>) {
        let moved = self.viewport.scroll_x + Px::<Doc>::new(dx.get() / self.viewport.scale());
        self.viewport.scroll_x = self.column.clamp_scroll_x(&self.viewport, moved);
    }

    /// The canvas took a new size. The offset and the zoom stay
    /// (`PROSE-UI-130`): what was at the top of the canvas still is.
    pub fn resize(&mut self, width: Px<View>, height: Px<View>) {
        self.viewport.width = width.max(Px::<View>::ZERO);
        self.viewport.height = height.max(Px::<View>::ZERO);
        // A wider canvas may fit the page again, which centres it.
        self.viewport.scroll_x = self
            .column
            .clamp_scroll_x(&self.viewport, self.viewport.scroll_x);
    }

    /// Bring the heading a table-of-contents entry reads to the top of the
    /// canvas (`PROSE-UI-082`).
    ///
    /// Where this reader looks is theirs alone: the document is not touched
    /// and nothing is sent (`PROSE-UI-083`). An entry whose heading is not in
    /// the layout in force moves nothing.
    pub fn follow_toc_entry(&mut self, entry: &TocEntry) {
        self.reveal_block(entry.block_id);
    }

    /// Scroll so a block's top shows at the top of the canvas.
    ///
    /// A block the layout in force does not carry is asked for, and shown
    /// once a layout carries it (`PROSE-UI-212`).
    pub(crate) fn reveal_block(&mut self, block: BlockId) {
        match self.block_offset(block) {
            Some(offset) => self.viewport.scroll_y = offset,
            None => self.awaited_reveal = Some(block),
        }
    }

    /// Whether the layout in force shows `block`: in the flow, in a cell, in a
    /// band or in a note.
    pub(super) fn holds(&self, block: BlockId) -> bool {
        self.shaped.carries(&tree_id(block)) || self.run_of(block).is_some()
    }

    /// The offset that shows a block's top at the top of the canvas, as far
    /// as the ends of the column let it. `None` for a block the layout in
    /// force does not carry.
    pub(super) fn block_offset(&self, block: BlockId) -> Option<Px<Doc>> {
        let layout = self.block_layout(block)?;
        let top = self.text_corner(layout.page_start).y + layout.y_in_page;
        Some(self.column.clamp_scroll(&self.viewport, top))
    }

    /// Where a block sits in the layout in force.
    pub(super) fn block_layout(
        &self,
        block: BlockId,
    ) -> Option<&crate::logic::layout::place::BlockLayout> {
        let index = self.shaped.index_of(&tree_id(block))?;
        self.shaped.block(index)
    }

    /// The position of a block in the flow of the layout in force.
    pub(crate) fn flow_index(
        &self,
        block: &TreeID,
    ) -> Option<Pos<crate::logic::layout::run::Flow>> {
        self.shaped.index_of(block)
    }

    /// Bring both offsets inside the column (`PROSE-UI-025`, `PROSE-UI-251`).
    pub(crate) fn clamp_scroll(&mut self) {
        self.viewport.scroll_y = self
            .column
            .clamp_scroll(&self.viewport, self.viewport.scroll_y);
        self.viewport.scroll_x = self
            .column
            .clamp_scroll_x(&self.viewport, self.viewport.scroll_x);
    }

    /// Index every inline highlight by the block it sits in, so a paint reads
    /// the highlights of the blocks it draws and no other (`PROSE-UI-020`).
    pub(crate) fn index_highlights(&mut self) {
        let mut marks: HashMap<BlockId, Vec<Highlight>> = HashMap::new();
        let mut push =
            |block: BlockId, kind: HighlightKind, start: Pos<DocChar>, end: Pos<DocChar>| {
                if start < end {
                    marks.entry(block).or_default().push(Highlight {
                        kind,
                        span: answered_span(start, end),
                    });
                }
            };
        for thread in &self.comments {
            if let Some(block) = thread.anchor_block
                && thread.orphaned == crate::message::AnchorState::Anchored
                && thread.resolved == ambre_core::ThreadState::Open
            {
                push(
                    block,
                    HighlightKind::Comment,
                    thread.anchor_start,
                    thread.anchor_end,
                );
            }
        }
        for suggestion in &self.suggestions {
            for span in &suggestion.spans {
                let kind = match span.kind {
                    crate::message::SuggestionKind::Insertion => HighlightKind::Insertion,
                    crate::message::SuggestionKind::Deletion => HighlightKind::Deletion,
                };
                push(span.block_id, kind, span.start, span.end);
            }
        }
        for (block, ranges) in &self.misspelled {
            for range in ranges {
                push(*block, HighlightKind::Misspelled, range.start, range.end);
            }
        }
        let current = self.current_match();
        for found in &self.find_matches {
            push(
                found.block_id,
                if Some(*found) == current {
                    HighlightKind::FindCurrent
                } else {
                    HighlightKind::Find
                },
                found.range.start,
                found.range.end,
            );
        }
        self.highlights = marks;
    }
}

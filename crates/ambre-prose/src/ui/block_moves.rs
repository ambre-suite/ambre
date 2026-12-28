//! The blocks a key moves, and the caret that goes with them
//! (`features/ambre-spec-prose-block-moves.md section 4`).

use ambre_core::index::Pos;
use ambre_core::{Doc, Flag as _, Px};

use crate::logic::layout::run::Flow;
use crate::logic::outcome::tree_id;
use crate::message::{DocChar, MoveStep, ProseCommand};
use crate::ui::band::ReadsOnly;
use crate::ui::caret::Spot;
use crate::ui::state::{ProseUiState, SendResult};
use crate::ui::why_off::Beyond;

/// A move asked for, and where the caret stood then. The next layout shows
/// the caret in its new place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Followed {
    /// The top of the caret, from the top of the column.
    from: Px<Doc>,
}

impl From<Px<Doc>> for Followed {
    fn from(from: Px<Doc>) -> Self {
        Self { from }
    }
}

impl ProseUiState {
    /// Move the block of the caret, or every block the selection touches, by
    /// one place (`PROSE-UI-700`). A selected object goes alone
    /// (`PROSE-UI-706`). A reader moves nothing.
    pub(crate) fn move_blocks(
        &mut self,
        step: MoveStep,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        if self.band.access == ReadsOnly::Reads {
            return;
        }
        let Some((anchor, focus)) = self.held_blocks() else {
            return;
        };
        let sent = send(ProseCommand::MoveSelection {
            anchor,
            focus,
            step,
        });
        if sent.accepted() {
            self.pulled.followed = self.caret_span().map(|(from, _)| Followed { from });
        }
    }

    /// Delete the block of the caret, the selected object, or every block the
    /// selection touches, with the blocks under them (`PROSE-UI-714`).
    pub(crate) fn delete_blocks(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        if self.band.access == ReadsOnly::Reads {
            return;
        }
        let Some((anchor, focus)) = self.held_blocks() else {
            return;
        };
        if send(ProseCommand::DeleteBlocks { anchor, focus }).accepted() {
            self.object_selected = None;
            self.cell_pick = None;
            self.set_caret(anchor);
        }
    }

    /// The two ends of what a command on blocks acts on.
    fn held_blocks(&self) -> Option<(Spot, Spot)> {
        let object = self
            .object_selected
            .map(|object| (object.block(), Pos::<DocChar>::ZERO));
        object.map(|at| (at, at)).or_else(|| self.marks_spots())
    }

    /// Whether a block stands above, then below, the blocks a move takes: a
    /// neighbour under the same parent, as the engine reads it (`PROSE-193`).
    /// A move on its way hides both answers, so a fast second press is sent.
    pub(super) fn beyond_blocks(&self) -> (Beyond, Beyond) {
        let ends = self.held_blocks().and_then(|((a, _), (b, _))| {
            let at = |block| {
                let table = self.cell_place(block).map(|(table, ..)| table);
                self.flow_index(&table.unwrap_or(tree_id(block)))
            };
            let (a, b) = (at(a)?, at(b)?);
            Some((a.min(b), a.max(b)))
        });
        let (None, Some((first, last))) = (self.pulled.followed, ends) else {
            return (Beyond::Block, Beyond::Block);
        };
        // The moved blocks share a parent at the least depth of the range.
        let depth = std::iter::successors(Some(first), |at| Some(at.next()))
            .take_while(|at| *at <= last)
            .map(|at| self.depth_of(at))
            .min()
            .unwrap_or_default();
        let deeper = |at: &Pos<Flow>| self.depth_of(*at) > depth;
        let stands = |at: Option<Pos<Flow>>| {
            let found = at.filter(|at| self.shaped.block(*at).is_some());
            Beyond::from_bool(found.is_none_or(|at| self.depth_of(at) != depth))
        };
        let before = |from: Pos<Flow>| {
            std::iter::successors(from.prev(), |at| at.prev()).find(|at| !deeper(at))
        };
        let top = if deeper(&first) {
            before(first)
        } else {
            Some(first)
        };
        let after =
            std::iter::successors(Some(last.next()), |at| Some(at.next())).find(|at| !deeper(at));
        (stands(top.and_then(before)), stands(after))
    }

    /// A layout was taken: a caret that moved with its block comes back into
    /// the window (`PROSE-UI-701`).
    pub(crate) fn follow_moved(&mut self) {
        let Some(Followed { from }) = self.pulled.followed.take() else {
            return;
        };
        if self.caret_span().is_some_and(|(top, _)| top != from) {
            self.reveal_caret();
        }
    }
}

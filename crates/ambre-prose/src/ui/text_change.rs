//! What the view does with a change of the text the Logic thread tells it
//! (`features/ambre-spec-prose-engine.md section 3.G`).

use crate::logic::document::rebase;
use crate::message::{BlockId, ChangeOrigin, TextStep};
use crate::ui::state::ProseUiState;

impl ProseUiState {
    /// Drop the text commands the Logic thread took. A command it took
    /// as this view drew it confirms its draft entry; one it did not
    /// drops it.
    pub(super) fn take_acked(
        &mut self,
        acked: ambre_core::Seq<crate::message::TextAck>,
        origin: ChangeOrigin,
    ) {
        self.backed.retain(|seq| *seq > acked);
        while self.popped < acked {
            self.popped = self.popped.next();
            self.inflight.pop_front();
            if origin == ChangeOrigin::Local {
                self.draft.confirm(self.popped);
            } else {
                // The document did not do what the view drew, and the change
                // that says so moves the entries after it.
                self.draft.refuse(self.popped);
            }
        }
    }

    /// What a change did to the text.
    ///
    /// This peer's own change moves nothing: the view drew it when it sent
    /// the command. Any other change is first rewritten past the commands
    /// still in flight (`PROSE-UI-182`). It then shifts the draft and both
    /// ends of the selection, but never the anchor of a drag in flight
    /// (`PROSE-UI-028`, `PROSE-UI-152`).
    /// A deleted block drops the draft anchored in it (`PROSE-UI-143`), and
    /// the caret collapses beside it (`PROSE-UI-178`).
    ///
    /// `carry` moves a caret with nothing selected. It says on which side of a
    /// text put in at the caret the caret stays (`PROSE-UI-708`).
    pub(super) fn take_text_change(
        &mut self,
        origin: ChangeOrigin,
        edits: &[TextStep],
        removed: &[BlockId],
        carry: fn(rebase::Place, &[TextStep]) -> rebase::Place,
    ) {
        let start = self.at_start();
        if origin != ChangeOrigin::Local {
            let (inflight, edits) = rebase::transform_all(self.inflight.make_contiguous(), edits);
            self.inflight = inflight.into();
            let first = self.popped.next();
            let numbers = std::iter::successors(Some(first), |seq| Some(seq.next()));
            self.draft
                .follow(numbers.zip(self.inflight.iter().copied()));
            self.carry_told(&edits);
            // The slash moves with the text around it.
            if let Some(menu) = &mut self.slash {
                menu.origin = rebase::through_all(menu.origin, &edits);
            }
            // What a peer puts at the end of a selection stays outside it.
            let ends = self.selection().map(|(head, tail)| {
                let (start, end) = rebase::ends_through_all(head, tail, &edits);
                [(head, start), (tail, end)]
            });
            let through = |place: rebase::Place| {
                let end = ends.iter().flatten().find(|(from, _)| *from == place);
                end.map_or_else(|| carry(place, &edits), |(_, to)| *to)
            };
            if let Some(cursor) = &mut self.cursor {
                (cursor.block_id, cursor.offset) = through((cursor.block_id, cursor.offset));
                if self.dragging.is_none() {
                    cursor.anchor = cursor.anchor.map(through);
                }
            }
        }
        for gone in removed {
            if self
                .slash
                .as_ref()
                .is_some_and(|menu| menu.origin.0 == *gone)
            {
                self.slash = None;
            }
            if self.draft.touches(*gone) {
                self.draft.forget(*gone);
            }
            let Some(cursor) = &mut self.cursor else {
                continue;
            };
            if cursor.anchor.is_some_and(|(block, _)| block == *gone) {
                cursor.anchor = None;
            }
            if cursor.block_id == *gone {
                self.cursor = self.beside_deleted(*gone, removed);
                self.caret_affinity = crate::logic::layout::run::Affinity::Downstream;
                self.x_goal = None;
                self.dragging = None;
            }
        }
        self.follow_start(start);
    }
}

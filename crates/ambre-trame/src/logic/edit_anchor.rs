// ambre-trame/src/logic/edit_anchor.rs
// The open edit session's cell, held by identity (`trame-cell-editing`).
//
// Part of the `TrameState` impl. Submodule of `logic`, so it reaches the private
// fields/helpers of the parent module through the `use super::*` glob.

use super::*;
use crate::message::TrameRefusal;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};

/// One axis of the cell an edit session opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pin<L: Line> {
    /// A materialized line, followed wherever a peer moves it.
    At(Uid),
    /// A line past the used range, `offset` lines after the last materialized
    /// one, or at `offset` itself when the axis had none. A line a peer appends
    /// past `last` moves nothing, so the position holds.
    Past { last: Option<Uid>, offset: Len<L> },
}

impl<L: Line> Pin<L> {
    /// Pin grid position `pos` of `index`.
    fn new(index: &SheetIndex, pos: Pos<L>) -> Self {
        if let Some(id) = L::uid(index, pos) {
            return Self::At(id);
        }
        match L::len(index).last() {
            None => Self::Past {
                last: None,
                offset: pos.len_from(Pos::ZERO),
            },
            Some(last) => Self::Past {
                last: L::uid(index, last),
                offset: pos.len_from(last),
            },
        }
    }

    /// The line's position now, or `None` when a peer deleted it.
    ///
    /// A `Past` line whose `last` was deleted keeps its distance from the end
    /// of the used range. That is exact unless a peer also appended lines.
    fn locate(self, index: &SheetIndex) -> Option<Pos<L>> {
        match self {
            Self::At(id) => L::pos(index, &id),
            Self::Past { last: None, offset } => Some(Pos::ZERO + offset),
            Self::Past {
                last: Some(id),
                offset,
            } => match L::pos(index, &id) {
                Some(p) => Some(p + offset),
                None => (L::len(index).as_end() + offset).prev(),
            },
        }
    }
}

/// The cell an open edit session writes to (`TRAME-UI-160`).
#[derive(Debug, Clone)]
pub(super) struct EditAnchor {
    /// The UI's token for the session, echoed in every event about it.
    session: ambre_bus::Token<crate::EditSession>,
    /// The sheet the session opened on.
    sheet: Id<Sheet>,
    row: Pin<Row>,
    col: Pin<Col>,
    /// The position the UI last heard of, so a move is reported once.
    at: CellPos,
    /// The text the editor opened on, when the cell held another one. The
    /// session then commits nothing (`TRAME-UI-252`).
    stale: Option<String>,
}

impl TrameState {
    /// Open edit session `session` on cell `at` of the active sheet. Writes
    /// nothing (`TRAME-UI-158`).
    pub(super) fn begin_cell_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        at: CellPos,
        seen: Option<String>,
    ) -> TrameOutcome {
        let held = seen
            .as_ref()
            .map(|_| self.edit_text(at, &self.sheet_lines()));
        let stale = seen.filter(|seen| held.as_ref() != Some(seen));
        let told = held
            .filter(|_| stale.is_some())
            .map(|text| TrameEvent::EditSeedStale { session, text });
        self.edit_anchor = Some(EditAnchor {
            session,
            sheet: self.active_sheet.clone(),
            row: Pin::new(&self.index, at.row),
            col: Pin::new(&self.index, at.col),
            at,
            stale,
        });
        TrameOutcome::display_only(told.into_iter().collect())
    }

    /// Refuse the commit of a session that opened on a text its cell no longer
    /// held (`TRAME-UI-252`). The buffer comes from that text, so to write it
    /// would put an old content back. `None` for any other session.
    ///
    /// The grid drew the commit ahead, so it reads its window again. A buffer
    /// left as it opened loses nothing, and the user reads no notice.
    pub(super) fn refuse_stale_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        text: &str,
    ) -> Option<TrameOutcome> {
        let anchor = self
            .edit_anchor
            .take_if(|a| a.stale.is_some() && a.session == session)?;
        let mut display = vec![TrameEvent::DataReset];
        if anchor.stale.as_deref() != Some(text) {
            display.push(TrameEvent::Error {
                refusal: TrameRefusal::CellChanged,
            });
        }
        Some(TrameOutcome::display_only(display))
    }

    /// Close edit session `session` with no write. A no-op for another session.
    pub(super) fn end_cell_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
    ) -> TrameOutcome {
        if self
            .edit_anchor
            .as_ref()
            .is_some_and(|a| a.session == session)
        {
            self.edit_anchor = None;
        }
        TrameOutcome::display_only(vec![])
    }

    /// Commit edit session `session` with `text`, to the cell it opened on
    /// wherever that cell now stands (`TRAME-UI-160`, `TRAME-UI-162`). A session
    /// this state no longer holds writes nothing (`TRAME-UI-176`).
    pub(super) fn commit_cell_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        text: &super::locale::Typed,
    ) -> TrameOutcome {
        let Some(anchor) = self.edit_anchor.take_if(|a| a.session == session) else {
            // Dropped when its cell went, and the UI was told then.
            return TrameOutcome::display_only(vec![]);
        };
        self.on_its_sheet(&anchor, |state| state.write_at_anchor(&anchor, text))
    }

    /// Commit edit session `session` into each of `cells`, on the sheet it
    /// opened on (`TRAME-UI-281`). A session this state no longer holds writes
    /// nothing (`TRAME-UI-176`).
    pub(super) fn fill_cell_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        cells: &[CellPos],
        text: &str,
    ) -> TrameOutcome {
        let Some(anchor) = self.edit_anchor.take_if(|a| a.session == session) else {
            return TrameOutcome::display_only(vec![]);
        };
        let batch = cells.iter().map(|&at| (at, text.to_owned())).collect();
        self.on_its_sheet(&anchor, |state| state.write_cells(batch))
    }

    /// Run `write` with the sheet of `anchor` active, or report it gone.
    fn on_its_sheet(
        &mut self,
        anchor: &EditAnchor,
        write: impl FnOnce(&mut Self) -> TrameOutcome,
    ) -> TrameOutcome {
        if anchor.sheet == self.active_sheet {
            return write(self);
        }
        if !self.all_sheet_ids().contains(&anchor.sheet) {
            let session = anchor.session;
            return TrameOutcome::display_only(vec![TrameEvent::EditTargetGone { session }]);
        }
        // The reader switched tabs before the commit arrived. The text still
        // lands on the session's own sheet, then the reader's tab comes back.
        let reading = std::mem::replace(&mut self.active_sheet, anchor.sheet.clone());
        self.reseed_active_sheet();
        let mut out = write(self);
        self.active_sheet = reading;
        out.display.extend(self.reseed_active_sheet());
        out
    }

    /// Write `text` to the anchored cell of the active sheet, or report it gone.
    fn write_at_anchor(
        &mut self,
        anchor: &EditAnchor,
        typed: &super::locale::Typed,
    ) -> TrameOutcome {
        let Some(at) = self.locate_anchor(anchor) else {
            let session = anchor.session;
            return TrameOutcome::display_only(vec![TrameEvent::EditTargetGone { session }]);
        };
        self.write_typed(at, typed)
    }

    /// Where the anchored cell stands now on the active sheet, or `None` when a
    /// peer deleted its row or its column. The caller checks the sheet.
    fn locate_anchor(&self, anchor: &EditAnchor) -> Option<CellPos> {
        let row = anchor.row.locate(&self.index)?;
        let col = anchor.col.locate(&self.index)?;
        Some(CellPos::new(row, col))
    }

    /// Follow the open session's cell after a merge: report where a peer moved
    /// it, or drop the session when a peer deleted it (`TRAME-UI-176`).
    pub(super) fn follow_edit_anchor(&mut self) -> Option<TrameEvent> {
        let anchor = self.edit_anchor.as_ref()?;
        let session = anchor.session;
        let located = if anchor.sheet == self.active_sheet {
            self.locate_anchor(anchor)
        } else if self.all_sheet_ids().contains(&anchor.sheet) {
            // The reader is on another tab: the cell is not on screen to
            // follow, and the commit locates it on its own sheet.
            return None;
        } else {
            None
        };
        match located {
            None => {
                self.edit_anchor = None;
                Some(TrameEvent::EditTargetGone { session })
            }
            Some(at) if at != anchor.at => {
                if let Some(anchor) = self.edit_anchor.as_mut() {
                    anchor.at = at;
                }
                Some(TrameEvent::EditTargetMoved {
                    session,
                    row: at.row,
                    col: at.col,
                })
            }
            Some(_) => None,
        }
    }
}

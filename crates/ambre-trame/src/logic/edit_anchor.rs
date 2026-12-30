// ambre-trame/src/logic/edit_anchor.rs
// The open edit session's cell, held by identity (`trame-cell-editing`).
//
// Part of the `TrameState` impl. Submodule of `logic`, so it reaches the private
// fields/helpers of the parent module through the `use super::*` glob.

use super::*;
use crate::logic::formula::text::CellText;
use crate::message::{Filled, TrameRefusal};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{IdxVec, Len, Pos};

/// One axis of the cell an edit session opened on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pin<L: Line> {
    /// A materialized line, followed wherever a peer moves it.
    At(Uid),
    /// A line past the used range, `offset` lines after the end of `known`, the
    /// lines the axis had. It keeps them all: a sort can move any one of them
    /// to the end, or the last one away from it.
    Past {
        known: IdxVec<L, Uid>,
        offset: Len<L>,
    },
}

impl<L: Line> Pin<L> {
    /// Pin position `pos` of `order`, the lines of one axis.
    fn of(order: &IdxVec<L, Uid>, pos: Pos<L>) -> Self {
        match order.get(pos) {
            Some(id) => Self::At(*id),
            None => Self::Past {
                known: order.clone(),
                offset: pos.len_from(order.len().as_end()),
            },
        }
    }

    /// The line's position now, or `None` when a peer deleted it.
    fn locate(&self, index: &SheetIndex) -> Option<Pos<L>> {
        match self {
            Self::At(id) => L::pos(index, id),
            Self::Past { known, offset } => Some(end_of(known, index) + *offset),
        }
    }
}

/// The position right after the lines of `known` on `index`, wherever a peer
/// moved them. No line of `known` stands there or below, so a text written
/// there takes none of them (`TRAME-UI-162`). A line a peer appends after them
/// all moves nothing.
pub(super) fn end_of<L: Line>(known: &IdxVec<L, Uid>, index: &SheetIndex) -> Pos<L> {
    let now = |uid: &Uid| L::pos(index, uid);
    let end = L::len(index).last();
    // The last line is still the last one, unless a peer moved it or added some.
    if let Some(last) = known.iter().last().and_then(now)
        && Some(last) == end
    {
        return last.next();
    }
    match known.iter().filter_map(now).max() {
        Some(last) => last.next(),
        None if known.is_empty() => Pos::ZERO,
        // All of them are gone, so the ones there now are lines nobody saw.
        None => L::len(index).as_end(),
    }
}

/// The cell an open edit session writes to (`TRAME-UI-160`).
#[derive(Debug, Clone)]
pub(super) struct EditAnchor {
    /// The UI's token for the session, echoed in every event about it.
    pub(super) session: ambre_bus::Token<crate::EditSession>,
    /// The sheet the session opened on.
    sheet: Id<Sheet>,
    row: Pin<Row>,
    col: Pin<Col>,
    /// The lines of the sheet as the user last saw them, once they left it. A
    /// fill sent right after a tab press names its cells on them.
    left: Option<super::shown_lines::LineOrder>,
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
            row: Pin::of(self.index.rows().lines(), at.row),
            col: Pin::of(self.index.cols().lines(), at.col),
            left: None,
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
        text: &str,
    ) -> TrameOutcome {
        let Some(anchor) = self.edit_anchor.take_if(|a| a.session == session) else {
            // Dropped when its cell went. The text goes back to its author.
            return self.give_text_back(session, text.to_owned());
        };
        self.on_its_sheet(&anchor, text, |state| {
            let at = state.locate_anchor(&anchor)?;
            let typed = state.typed_source(at, CellText::<SourceForm>::new(text.to_owned()));
            Some(state.write_typed(at, &typed))
        })
    }

    /// Commit edit session `session` into each of `cells`, on the sheet it
    /// opened on (`TRAME-UI-281`). A session this state no longer holds writes
    /// nothing (`TRAME-UI-176`).
    pub(super) fn fill_cell_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        cells: &Filled,
        text: &str,
    ) -> TrameOutcome {
        let Some(anchor) = self.edit_anchor.take_if(|a| a.session == session) else {
            return self.give_text_back(session, text.to_owned());
        };
        let away = anchor.sheet != self.active_sheet;
        self.on_its_sheet(&anchor, text, |state| {
            let left = anchor.left.as_ref().map(|order| order.on(&state.index));
            let place = |&at: &CellPos| match &left {
                Some(left) if away => left.cell(at),
                _ => Some(at),
            };
            let cells: Vec<CellPos> = match cells {
                Filled::These(cells) => cells.iter().map(place).collect::<Option<_>>()?,
                // The selection is of the sheet on screen, not of this one.
                Filled::Selection if away => return None,
                Filled::Selection => state.selected_cells(),
            };
            let batch = cells.into_iter().map(|at| (at, text.to_owned()));
            Some(state.write_cells(batch.collect()))
        })
    }

    /// The cell `session` writes to now, on the sheet it opened on.
    pub(super) fn edited_cell(
        &self,
        session: ambre_bus::Token<crate::EditSession>,
    ) -> Option<(Pos<EngineSheet>, CellRect)> {
        let anchor = self.edit_anchor.as_ref().filter(|a| a.session == session)?;
        let lines = self.sheet_lines();
        let index = lines.of(&anchor.sheet, None)?;
        let at = CellPos::new(anchor.row.locate(index)?, anchor.col.locate(index)?);
        let sheet = *self.engine_sheet_by_id.get(&anchor.sheet)?;
        Some((sheet, CellRect::cell(at)))
    }

    /// Whether `session` is open on a sheet the reader left.
    pub(super) fn fills_another_sheet(
        &self,
        session: ambre_bus::Token<crate::EditSession>,
    ) -> bool {
        self.edit_anchor
            .as_ref()
            .is_some_and(|a| a.session == session && a.sheet != self.active_sheet)
    }

    /// Keep the lines the user sees with the open session, before they leave
    /// its sheet.
    pub(super) fn leave_edit_sheet(&mut self) {
        let seen = self.order_on_screen();
        if let Some(anchor) = self
            .edit_anchor
            .as_mut()
            .filter(|a| a.sheet == self.active_sheet)
        {
            anchor.left = seen;
        }
    }

    /// Close edit session `session` and give its text back: its cell is gone,
    /// and no write takes the text (`TRAME-UI-176`). The grid drew the text
    /// ahead, so it reads its window again.
    pub(super) fn give_text_back(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        text: String,
    ) -> TrameOutcome {
        self.edit_anchor.take_if(|a| a.session == session);
        TrameOutcome::display_only(vec![
            TrameEvent::DataReset,
            TrameEvent::EditTargetGone {
                session,
                text: (!text.is_empty()).then_some(text),
            },
        ])
    }

    /// Run `write` with the sheet of `anchor` active. When the sheet is gone,
    /// or `write` finds no cell, `text` goes back to its author.
    fn on_its_sheet(
        &mut self,
        anchor: &EditAnchor,
        text: &str,
        write: impl FnOnce(&mut Self) -> Option<TrameOutcome>,
    ) -> TrameOutcome {
        let gone = |state: &mut Self| state.give_text_back(anchor.session, text.to_owned());
        if anchor.sheet == self.active_sheet {
            return write(self).unwrap_or_else(|| gone(self));
        }
        if !self.all_sheet_ids().contains(&anchor.sheet) {
            return gone(self);
        }
        // The reader switched tabs before the commit arrived. The text still
        // lands on the session's own sheet, then the reader's tab comes back.
        let reading = std::mem::replace(&mut self.active_sheet, anchor.sheet.clone());
        self.reseed_active_sheet();
        let mut out = write(self).unwrap_or_else(|| gone(self));
        self.active_sheet = reading;
        out.display.extend(self.reseed_active_sheet());
        out
    }

    /// Where the anchored cell stands now on the active sheet, or `None` when a
    /// peer deleted its row or its column. The caller checks the sheet.
    fn locate_anchor(&self, anchor: &EditAnchor) -> Option<CellPos> {
        let row = anchor.row.locate(&self.index)?;
        let col = anchor.col.locate(&self.index)?;
        Some(CellPos::new(row, col))
    }

    /// Drop the open session after a merge that deleted its cell, and say so
    /// (`TRAME-UI-176`). The editor itself follows the lines of the sheet
    /// (`TRAME-UI-282`).
    pub(super) fn drop_gone_edit(&mut self) -> Option<TrameEvent> {
        let anchor = self.edit_anchor.as_ref()?;
        let here = anchor.sheet == self.active_sheet;
        let stands = if here {
            self.locate_anchor(anchor).is_some()
        } else {
            // The commit locates the cell on its own sheet.
            self.all_sheet_ids().contains(&anchor.sheet)
        };
        let session = anchor.session;
        (!stands).then(|| {
            self.edit_anchor = None;
            TrameEvent::EditTargetGone {
                session,
                text: None,
            }
        })
    }
}

//! The walk that carries the corners and the ranges of the objects across an
//! edit of the lines, and across the move of a block.
//!
//! Every write joins the step of the edit, uncommitted, so one undo takes back
//! both.

use ambre_core::Point;
use ambre_core::crdt::CrdtName as _;

use super::record::Corner;
use super::write::put_register;
use crate::logic::cells::SheetLines;
use crate::logic::cut::{Step, Writes};
use crate::logic::document::SheetIndex;
use crate::logic::document::schema::{Fields, FloatingKey};
use crate::logic::following::{Carried, FollowingRange};
use crate::logic::formula::identity::{AxisEdit, LineEdit};
use crate::logic::formula::relocate::Relocation;
use crate::logic::formula::types::SheetQualifier;
use crate::logic::{Doc, Px, TrameState};
use crate::message::{CellPos, CellRect};

impl TrameState {
    /// Carry each object of the active sheet, and each chart that reads it,
    /// across `edit`. A corner follows its cell as a rule does, and a range
    /// its lines as a formula does. A range with no line left keeps its text,
    /// so the undo of the delete gives the chart back.
    pub(in crate::logic) fn reanchor_floating(&self, edit: AxisEdit, new: &SheetIndex) {
        for sheet in &self.sheets_by_idx {
            let own = *sheet == self.active_sheet;
            let edited = |q: Option<&SheetQualifier>| match q {
                None => own,
                Some(q) => self.names_active(q),
            };
            for (id, record) in self.floating_records(sheet) {
                let Some(entry) = self.floating_entry(sheet, &id) else {
                    continue;
                };
                if own && let Some(corner) = &record.corner {
                    let after = self.carried_corner(corner, edit, new);
                    if let Some(after) = after {
                        let fields = Fields::new(entry.clone());
                        let _ = put_register(&fields, FloatingKey::Anchor, Some(&after));
                    }
                }
                let range = record.body.into_chart().and_then(|chart| chart.range);
                if let Some(range) = range
                    && let Carried::To(after) = range.carried(&edited, &self.index, new, edit)
                {
                    let _ = Fields::new(entry).insert(FloatingKey::Range, after);
                }
            }
        }
    }

    /// `corner` after `edit`, `None` when nothing of it changes. When the line
    /// of its cell goes, it stands on the line that takes its place.
    pub(super) fn carried_corner(
        &self,
        corner: &Corner,
        edit: AxisEdit,
        new: &SheetIndex,
    ) -> Option<Corner> {
        let cell = match corner.cell.followed(&self.index, new, edit) {
            Carried::Same => return None,
            // A corner past the used range names its row by its number, and
            // the rows around it may exist since. It reads the same, so a
            // write would only race the move of a peer.
            Carried::To(cell) if cell.place(new) == corner.cell.place(new) => return None,
            Carried::To(cell) => {
                return Some(Corner {
                    cell,
                    ..corner.clone()
                });
            }
            Carried::Gone(_) => corner.cell.place(&self.index)?.top_left,
        };
        let (cell, inset) = match edit {
            AxisEdit::Rows(LineEdit::Delete { at, .. }) => (
                CellPos::new(at, cell.col),
                Point::new(corner.inset.x, Px::<Doc>::ZERO),
            ),
            AxisEdit::Cols(LineEdit::Delete { at, .. }) => (
                CellPos::new(cell.row, at),
                Point::new(Px::<Doc>::ZERO, corner.inset.y),
            ),
            _ => (cell, corner.inset),
        };
        Some(Corner {
            cell: FollowingRange::over(CellRect::cell(cell), new),
            inset,
            at: corner.at,
        })
    }

    /// Point each chart whose whole range moves with the block of `by` at
    /// where it lands, as a formula follows it.
    pub(in crate::logic) fn move_chart_ranges(
        &self,
        by: &Relocation<'_>,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        for sheet in &self.sheets_by_idx {
            for (id, record) in self.floating_records(sheet) {
                let range = record.body.into_chart().and_then(|chart| chart.range);
                let after = range.and_then(|range| self.relocated_range(&range, by, lines));
                if let Some((after, entry)) = after.zip(self.floating_entry(sheet, &id)) {
                    writes.add(Step::Put, &entry, FloatingKey::Range.as_str(), after.into());
                }
            }
        }
    }
}

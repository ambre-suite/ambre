//! The walk that carries the corner and the source of each pivot table across
//! an edit of the lines and the move of a block. Every write joins the step
//! of the edit, uncommitted.

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::Id;
use loro::LoroValue;

use super::record::{Corner, FieldName};
use super::write::{encoded, nested, put_corner};
use crate::logic::TrameState;
use crate::logic::cells::SheetLines;
use crate::logic::cut::{Step, Writes};
use crate::logic::document::schema::{Fields, PivotKey};
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::following::Carried;
use crate::logic::formula::identity::AxisEdit;
use crate::logic::formula::relocate::Relocation;
use crate::logic::formula::types::SheetQualifier;
use crate::message::CellPos;

impl TrameState {
    /// Carry the corner and the source of every table across `edit` of the
    /// active sheet.
    pub(in crate::logic) fn reanchor_pivots(&self, edit: AxisEdit, new: &SheetIndex) {
        for sheet in &self.sheets_by_idx {
            let own = *sheet == self.active_sheet;
            let edited = |q: Option<&SheetQualifier>| match q {
                None => own,
                Some(q) => self.names_active(q),
            };
            for (id, record) in self.pivot_records(sheet) {
                if own
                    && let Some(corner) = &record.corner
                    && let Some(after) = self.carried_pivot_corner(corner, edit, new)
                    && let Some((_, entry)) = self.pivot_entry(&id)
                {
                    let _ = put_corner(&Fields::new(entry), &after);
                }
                if let Some(source) = record.source
                    && let Carried::To(after) = source.carried(&edited, &self.index, new, edit)
                {
                    let _ = self.put_pivot_range(&id, after, record.grows);
                }
            }
        }
    }

    /// `corner` after `edit`, `None` when nothing of it changes. When a line
    /// of it goes, the table stands on the line that takes its place.
    fn carried_pivot_corner(
        &self,
        corner: &Corner,
        edit: AxisEdit,
        new: &SheetIndex,
    ) -> Option<Corner> {
        let before = corner.place(&self.index);
        match corner.cell.followed(&self.index, new, edit) {
            Carried::Same => None,
            // It reads the same, so a write would only race the move of a
            // peer.
            Carried::To(cell) if cell.place(new) == corner.cell.place(new) => None,
            Carried::To(cell) => {
                let at = cell.place(new).map_or(before, |rect| rect.top_left);
                Some(Corner { cell, at })
            }
            Carried::Gone(_) => Some(Corner::over(before, new)),
        }
    }

    /// Point each table whose whole source moves with the block of `by` at
    /// where it lands, its columns under the lines of there.
    pub(in crate::logic) fn move_pivot_sources(
        &self,
        by: &Relocation<'_>,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        for sheet in &self.sheets_by_idx {
            for (id, record) in self.pivot_records(sheet) {
                let Some(source) = &record.source else {
                    continue;
                };
                let Some(after) = self.relocated_range(source, by, lines) else {
                    continue;
                };
                let Some((_, entry)) = self.pivot_entry(&id) else {
                    continue;
                };
                writes.add(Step::Put, &entry, PivotKey::Source.as_str(), after.into());
                let Some(from) = lines.of(by.from_sheet, None) else {
                    continue;
                };
                let moved = |uid: Uid| moved_column(uid, by, from).filter(|after| *after != uid);
                let held = Fields::<PivotKey>::new(entry);
                if let Some(map) = nested(&held, PivotKey::Fields) {
                    for (name, field) in &record.fields {
                        if let (Some(column), Some(value)) = (moved(name.column), encoded(field)) {
                            let after = FieldName { column, ..*name };
                            writes.add(Step::Clear, &map, &name.key(), LoroValue::Null);
                            writes.add(Step::Land, &map, &after.key(), value);
                        }
                    }
                }
                if let Some(map) = nested(&held, PivotKey::Values) {
                    for (id, value) in &record.values {
                        let after = moved(value.column).and_then(|column| {
                            encoded(&super::record::ValueRecord { column, ..*value })
                        });
                        if let Some(after) = after {
                            writes.add(Step::Put, &map, Id::as_str(id), after);
                        }
                    }
                }
                if let Some(map) = nested(&held, PivotKey::Filters) {
                    for (column, label) in &record.left_out {
                        if let Some(after) = moved(*column) {
                            let key = super::record::label_key(*column, label);
                            let landed = super::record::label_key(after, label);
                            writes.add(Step::Clear, &map, &key, LoroValue::Null);
                            writes.add(Step::Land, &map, &landed, true.into());
                        }
                    }
                }
            }
        }
    }
}

/// The column the cells of `uid` land in when the block of `by` moves.
fn moved_column(uid: Uid, by: &Relocation<'_>, from: &SheetIndex) -> Option<Uid> {
    let col = from.col_pos(&uid)?;
    let at = CellPos::new(by.from.top_left.row, col);
    if !by.from.contains(at) {
        return None;
    }
    let to = by.to.top_left.col + col.len_from(by.from.top_left.col);
    by.to_index.col_id(to)
}

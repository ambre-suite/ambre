//! What a user does to a pivot table. Each command is one step of the
//! history.

use ambre_core::id::{Id, Pivot, PivotColumn, PivotValue};
use ambre_core::index::Pos;
use loro::LoroResult;

use super::record::{Corner, FieldName, FieldRecord, PIVOTS_MAX, PivotRecord, ValueRecord};
use super::settings::{Figure, Part, Share, Totals};
use super::settle::{Standing, Worked};
use super::source::Grows;
use super::write::{put_field, put_kept, put_source, put_totals, put_value};
use crate::TrameEvent;
use crate::logic::document::schema::{Fields, PivotKey, SheetRoot};
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::following::FollowingRange;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::unwritten::ids_exhausted;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellPos, CellRect, ColumnHolds, LabelKept, PivotArea, PivotField, PivotPlace, PivotSource,
    PivotWrite, SortOrder, TrameRefusal,
};

impl TrameState {
    /// Answer a write to a pivot table. A table a peer deleted takes no
    /// write: the view then hears that it is gone.
    pub(in crate::logic) fn write_pivot(&mut self, write: PivotWrite) -> TrameOutcome {
        let written = match write {
            PivotWrite::Make { source, place } => return self.make_pivot(&source, place),
            PivotWrite::Remove { id } => self.pivot_entry(&id).map_or(Ok(()), |(sheet, _)| {
                self.sheet_map(SheetRoot::Pivots, &sheet)
                    .delete(id.as_str())
            }),
            PivotWrite::Source { id, source } => {
                if let Err(refusal) = self.sound_source(&source) {
                    return refused(refusal);
                }
                let range = self.following(&source);
                self.edit_pivot(&id, |held, _| put_source(held, range, source.grows))
            }
            PivotWrite::MakeRoom { id } => return self.make_room(&id),
            PivotWrite::AddField { id, column, area } => self.add_field(&id, &column, area),
            PivotWrite::MoveField {
                id,
                field,
                area,
                before,
            } => self.edit_pivot(&id, |held, record| {
                let Some(name) = name_of(&field) else {
                    return Ok(());
                };
                let order = order_of(record, name);
                put_ranked_field(held, record, (name, area, order), before.as_ref())
            }),
            PivotWrite::PartOf { id, field, part } => self.edit_pivot(&id, |held, record| {
                let Some(name) = name_of(&field).filter(|name| name.part != part) else {
                    return Ok(());
                };
                let Some(at) = record.fields.iter().find(|(held, _)| *held == name) else {
                    return Ok(());
                };
                put_field(held, name, None)?;
                put_field(held, FieldName { part, ..name }, Some(&at.1))
            }),
            PivotWrite::OrderField { id, field, order } => self.edit_pivot(&id, |held, record| {
                let at = name_of(&field)
                    .and_then(|name| record.fields.iter().find(|(held, _)| *held == name));
                let Some((name, field)) = at else {
                    return Ok(());
                };
                put_field(held, *name, Some(&FieldRecord { order, ..*field }))
            }),
            PivotWrite::RemoveField { id, field } => self.edit_pivot(&id, |held, _| {
                name_of(&field).map_or(Ok(()), |name| put_field(held, name, None))
            }),
            PivotWrite::AddValue { id, column } => return self.add_value(&id, &column),
            PivotWrite::MoveValue { id, value, before } => self.edit_pivot(&id, |held, record| {
                let Some(moved) = value_of(record, &value) else {
                    return Ok(());
                };
                put_ranked_value(held, record, (&value, moved), before.as_ref())
            }),
            PivotWrite::SetValue {
                id,
                value,
                figure,
                share,
            } => self.edit_pivot(&id, |held, record| {
                let Some(at) = value_of(record, &value) else {
                    return Ok(());
                };
                let after = ValueRecord {
                    figure,
                    share,
                    ..at
                };
                put_value(held, &value, Some(&after))
            }),
            PivotWrite::RemoveValue { id, value } => {
                self.edit_pivot(&id, |held, _| put_value(held, &value, None))
            }
            PivotWrite::Keep {
                id,
                column,
                labels,
                kept,
            } => self.edit_pivot(&id, |held, _| {
                let Some(column) = Uid::parse(column.as_str()) else {
                    return Ok(());
                };
                labels
                    .iter()
                    .try_for_each(|label| put_kept(held, column, label, kept))
            }),
            PivotWrite::KeepAll { id, column } => self.edit_pivot(&id, |held, record| {
                let of = |(at, _): &&(Uid, _)| Some(*at) == Uid::parse(column.as_str());
                record
                    .left_out
                    .iter()
                    .filter(of)
                    .try_for_each(|(at, label)| put_kept(held, *at, label, LabelKept::Kept))
            }),
            PivotWrite::Totals { id, totals } => {
                self.edit_pivot(&id, |held, _| put_totals(held, totals))
            }
        };
        if let Err(e) = written {
            tracing::warn!("Trame: a write to a pivot table was refused: {e}");
        }
        self.commit_pivot()
    }

    /// Run `edit` on the map and the settings of the table `id`, when it still
    /// stands.
    fn edit_pivot(
        &self,
        id: &Id<Pivot>,
        edit: impl FnOnce(&Fields<PivotKey>, &PivotRecord) -> LoroResult<()>,
    ) -> LoroResult<()> {
        let Some((sheet, entry)) = self.pivot_entry(id) else {
            return Ok(());
        };
        let records = self.pivot_records(&sheet);
        let Some((_, record)) = records.iter().find(|(held, _)| held == id) else {
            return Ok(());
        };
        edit(&Fields::new(entry), record)
    }

    /// Commit what a command wrote. The tail of the command works the tables
    /// out again and tells the view.
    fn commit_pivot(&mut self) -> TrameOutcome {
        self.doc.commit();
        TrameOutcome {
            display: Vec::new(),
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// Make a table of `source` at `place`, with no field yet. Nothing is
    /// written when it cannot stand (`PIVOT-020`).
    fn make_pivot(&mut self, source: &PivotSource, place: PivotPlace) -> TrameOutcome {
        if let Err(refusal) = self.sound_source(source) {
            return refused(refusal);
        }
        if let PivotPlace::At(sheet, _) = &place
            && self.sheet_map(SheetRoot::Pivots, sheet).len() >= PIVOTS_MAX
        {
            return refused(TrameRefusal::TooManyPivots);
        }
        let Some(uid) = self.mint_uid() else {
            return TrameOutcome::display_only(vec![ids_exhausted()]);
        };
        let (sheet, at) = match place {
            PivotPlace::At(sheet, at) => (sheet, at),
            PivotPlace::NewSheet(name) => match self.add_sheet(&name) {
                Ok(sheet) => {
                    // The new id sorts among the others and moves their
                    // places in the engine.
                    self.reseed_engine();
                    (sheet, CellPos::ORIGIN)
                }
                Err(refused) => return refused,
            },
        };
        let corner = {
            let lines = self.sheet_lines();
            let Some(index) = lines.of(&sheet, None) else {
                return TrameOutcome::display_only(Vec::new());
            };
            Corner::over(at, index)
        };
        let record = PivotRecord {
            source: self.following(source),
            grows: source.grows,
            corner: Some(corner),
            fields: Vec::new(),
            values: Vec::new(),
            left_out: Vec::new(),
            totals: Totals::Shown,
        };
        let id = Id::<Pivot>::mint_from(uid.peer, uid.counter);
        if let Err(e) = self.create_pivot(&sheet, &id, &record) {
            tracing::warn!("Trame: a new pivot table was refused: {e}");
        }
        self.pivots.made = Some(id);
        self.doc.commit();
        let mut outcome = self.activate_sheet(&sheet);
        if outcome.update.is_none() {
            outcome.update = self.flush_delta();
        }
        outcome
    }

    /// Empty the cell of the active sheet that stops the table `id`.
    fn make_room(&mut self, id: &Id<Pivot>) -> TrameOutcome {
        let stopped = self
            .pivots
            .on(ACTIVE_SHEET)
            .find(|table| table.asked().id == *id);
        match stopped.map(Worked::standing) {
            Some(Standing::Blocked(at)) => self.write_cells(vec![(at, String::new())]),
            _ => TrameOutcome::display_only(Vec::new()),
        }
    }

    /// Why `source` gives no table: a column with no title, or no row under
    /// the titles.
    fn sound_source(&self, source: &PivotSource) -> Result<(), TrameRefusal> {
        let lines = self.sheet_lines();
        let on = self
            .engine_sheet_by_id
            .get(&source.sheet)
            .zip(lines.of(&source.sheet, None));
        let Some((sheet, index)) = on else {
            return Err(TrameRefusal::PivotNeedsRows);
        };
        // A title past the last filled column is missing too.
        let mut rect = in_use(source.range, index);
        rect.bottom_right.col = source.range.bottom_right.col;
        let filled = |at| {
            let value = self.engine.value_at(*sheet, index, at);
            value.is_some_and(|value| !super::total::is_empty(&value))
        };
        let title = rect.top_left.row;
        if let Some(col) = rect
            .cols()
            .into_iter()
            .find(|col| !filled(CellPos::new(title, *col)))
        {
            return Err(TrameRefusal::PivotNeedsTitle(CellPos::new(title, col)));
        }
        let under = rect.cells().filter(|at| at.row > title);
        if under.into_iter().any(filled) {
            Ok(())
        } else {
            Err(TrameRefusal::PivotNeedsRows)
        }
    }

    /// The range of `source`, as the document holds it.
    fn following(&self, source: &PivotSource) -> Option<FollowingRange> {
        let lines = self.sheet_lines();
        let index = lines.of(&source.sheet, None)?;
        Some(FollowingRange::on(&source.sheet, source.range, index))
    }

    /// Put `column` after the last field of `area`. A column of dates groups
    /// by month, or by the first part no other field reads.
    fn add_field(
        &self,
        id: &Id<Pivot>,
        column: &Id<PivotColumn>,
        area: PivotArea,
    ) -> LoroResult<()> {
        let holds = self.column_holds(id, column);
        self.edit_pivot(id, |held, record| {
            let Some(column) = Uid::parse(column.as_str()) else {
                return Ok(());
            };
            let free = |part: &Part| {
                let name = FieldName {
                    column,
                    part: *part,
                };
                record.fields.iter().all(|(held, _)| *held != name)
            };
            let parts: &[Part] = match holds {
                ColumnHolds::Dates => &[Part::Month, Part::Quarter, Part::Year, Part::Day],
                _ => &[],
            };
            let part = parts.iter().copied().find(free).unwrap_or_default();
            let name = FieldName { column, part };
            let order = order_of(record, name);
            put_ranked_field(held, record, (name, area, order), None)
        })
    }

    /// Add a figure of `column` after the others: a sum, or a count when the
    /// column holds no number.
    fn add_value(&mut self, id: &Id<Pivot>, column: &Id<PivotColumn>) -> TrameOutcome {
        let Some(at) = Uid::parse(column.as_str()) else {
            return TrameOutcome::display_only(Vec::new());
        };
        let Some(uid) = self.mint_uid() else {
            return TrameOutcome::display_only(vec![ids_exhausted()]);
        };
        let figure = match self.column_holds(id, column) {
            ColumnHolds::Numbers => Figure::Sum,
            ColumnHolds::Texts | ColumnHolds::Dates => Figure::Count,
        };
        let value = Id::<PivotValue>::mint_from(uid.peer, uid.counter);
        let written = self.edit_pivot(id, |held, record| {
            let added = ValueRecord {
                column: at,
                figure,
                share: Share::Off,
                rank: 0.0,
            };
            put_ranked_value(held, record, (&value, added), None)
        });
        if let Err(e) = written {
            tracing::warn!("Trame: a figure of a pivot table was refused: {e}");
        }
        self.commit_pivot()
    }

    /// Write the source of the table `id` as `range`, uncommitted.
    pub(super) fn put_pivot_range(
        &self,
        id: &Id<Pivot>,
        range: FollowingRange,
        grows: Grows,
    ) -> LoroResult<()> {
        self.pivot_entry(id).map_or(Ok(()), |(_, entry)| {
            put_source(&Fields::new(entry), Some(range), grows)
        })
    }
}

impl Corner {
    /// The corner at the cell `at` of `index`.
    pub(super) fn over(at: CellPos, index: &SheetIndex) -> Self {
        Self {
            cell: FollowingRange::over(CellRect::cell(at), index),
            at,
        }
    }

    /// Where it stands in `index` now.
    pub(super) fn place(&self, index: &SheetIndex) -> CellPos {
        self.cell.place(index).map_or(self.at, |rect| rect.top_left)
    }
}

/// `range` as far as the lines of `index` go, its first cell always in.
pub(super) fn in_use(range: CellRect, index: &SheetIndex) -> CellRect {
    let last = index
        .used_range()
        .map_or(range.top_left, |used| used.bottom_right);
    CellRect::spanning(
        range.top_left,
        CellPos::new(
            range.bottom_right.row.min(last.row).max(range.top_left.row),
            range.bottom_right.col.min(last.col).max(range.top_left.col),
        ),
    )
}

fn refused(refusal: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal }])
}

fn name_of(field: &PivotField) -> Option<FieldName> {
    Some(FieldName {
        column: Uid::parse(field.column.as_str())?,
        part: field.part,
    })
}

/// The order of a field, kept when it moves.
fn order_of(record: &PivotRecord, name: FieldName) -> SortOrder {
    let held = record.fields.iter().find(|(held, _)| *held == name);
    held.map_or(SortOrder::default(), |(_, field)| field.order)
}

fn value_of(record: &PivotRecord, id: &Id<PivotValue>) -> Option<ValueRecord> {
    let held = record.values.iter().find(|(held, _)| held == id)?;
    Some(held.1)
}

/// Put a field in its area before `before`, or after the last one.
fn put_ranked_field(
    held: &Fields<PivotKey>,
    record: &PivotRecord,
    (name, area, order): (FieldName, PivotArea, SortOrder),
    before: Option<&PivotField>,
) -> LoroResult<()> {
    let others: Vec<(FieldName, FieldRecord)> = record
        .fields
        .iter()
        .filter(|(held, field)| *held != name && field.area == area)
        .copied()
        .collect();
    let before = before.and_then(name_of);
    let at = others
        .iter()
        .position(|(held, _)| Some(*held) == before)
        .unwrap_or(others.len());
    let ranks: Vec<f64> = others.iter().map(|(_, field)| field.rank).collect();
    let field = |rank| FieldRecord { area, rank, order };
    if let Some(rank) = rank_at(&ranks, at) {
        return put_field(held, name, Some(&field(rank)));
    }
    let mut all: Vec<(FieldName, FieldRecord)> = others;
    all.insert(at, (name, field(0.0)));
    all.iter()
        .enumerate()
        .try_for_each(|(rank, (name, field))| {
            let rank = f64::from(Pos::<Ranked>::from_usize(rank).get());
            put_field(held, *name, Some(&FieldRecord { rank, ..*field }))
        })
}

/// Put a figure before `before`, or after the last one.
fn put_ranked_value(
    held: &Fields<PivotKey>,
    record: &PivotRecord,
    (id, value): (&Id<PivotValue>, ValueRecord),
    before: Option<&Id<PivotValue>>,
) -> LoroResult<()> {
    let mut all: Vec<(Id<PivotValue>, ValueRecord)> = record
        .values
        .iter()
        .filter(|(held, _)| held != id)
        .cloned()
        .collect();
    let at = all
        .iter()
        .position(|(held, _)| Some(held) == before)
        .unwrap_or(all.len());
    let ranks: Vec<f64> = all.iter().map(|(_, value)| value.rank).collect();
    if let Some(rank) = rank_at(&ranks, at) {
        return put_value(held, id, Some(&ValueRecord { rank, ..value }));
    }
    all.insert(at, (id.clone(), value));
    all.iter().enumerate().try_for_each(|(rank, (id, value))| {
        let rank = f64::from(Pos::<Ranked>::from_usize(rank).get());
        put_value(held, id, Some(&ValueRecord { rank, ..*value }))
    })
}

/// The places in one list of a table.
#[derive(Debug, PartialEq, Eq)]
enum Ranked {}

impl ambre_core::index::Axis for Ranked {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Ranked");
}

/// A rank between the two around `at`, so a move writes one entry. `None`
/// when no number stands between them: the whole list is then ranked again.
fn rank_at(ranks: &[f64], at: usize) -> Option<f64> {
    let before = at.checked_sub(1).and_then(|before| ranks.get(before));
    match (before, ranks.get(at)) {
        (None, None) => Some(0.0),
        (Some(before), None) => Some(before + 1.0),
        (None, Some(after)) => Some(after - 1.0),
        (Some(before), Some(after)) => {
            Some(f64::midpoint(*before, *after)).filter(|rank| before < rank && rank < after)
        }
    }
}

//! The pivot tables of a workbook file, into the document
//! (`2-Trame/features/ambre-spec-trame-pivot-tables.md`, section 3).
//!
//! A table of another program lives on when Ambre works out the figures the
//! file shows, each in its cell. One that comes out another way lands as these
//! figures: an import never changes a number a person can see in the file.

use ambre_bus::interop::{Occurrences, Outcome};
use ambre_core::Count;
use ambre_core::id::{Id, Pivot, PivotValue, Sheet};
use ambre_core::index::Pos;
use ambre_xlsx::book::{BookCell, BookContent, BookPivot, QUOTE_PREFIX};
use ambre_xlsx::pivot as file;
use ambre_xlsx::report::XlsxConstruct;
use loro::LoroResult;

use super::label::Label;
use super::live::Pace;
use super::record::{Corner, FieldName, FieldRecord, PIVOTS_MAX, PivotRecord, ValueRecord};
use super::settings::{Figure, LabelKey, Part, Share, Totals};
use super::settle::{Standing, Worked};
use super::source::Grows;
use super::table::PivotCell;
use crate::logic::cells::SheetLines;
use crate::logic::document::Uid;
use crate::logic::following::FollowingRange;
use crate::logic::formula::types::CellValue;
use crate::logic::hash::HashMap;
use crate::logic::xlsx::ImportedCell;
use crate::logic::xlsx_rules::clipped;
use crate::logic::{SheetRoot, TrameState};
use crate::message::{CellPos, PivotArea, SortOrder, TrameConstruct, TrameReport};

/// A pivot table of a file, the sheet it stands on and the one it reads.
#[derive(Debug)]
pub(in crate::logic) struct ImportedPivot {
    pub(in crate::logic) on: Id<Sheet>,
    /// `None` when the file has no such sheet.
    pub(in crate::logic) source: Option<Id<Sheet>>,
    pub(in crate::logic) held: BookPivot,
    /// Its figures as cells, for a table that cannot live on.
    pub(in crate::logic) cells: Vec<ImportedCell>,
}

impl TrameState {
    /// Write the settings of `pivots`, once every cell of the file stands.
    /// Answers the ones whose figures have to land as cells. A table of
    /// another program is worked out here to the end: nothing else says
    /// whether it gives the figures of the file.
    pub(in crate::logic) fn land_pivots(
        &mut self,
        pivots: Vec<ImportedPivot>,
        report: &mut TrameReport,
    ) -> Vec<ImportedPivot> {
        let (mut landed, mut left) = (Vec::new(), Vec::new());
        for pivot in pivots {
            match self.land(&pivot) {
                Some(id) => landed.push((id, pivot)),
                None => left.push(pivot),
            }
        }
        self.doc.commit();
        let is_own = |pivot: &ImportedPivot| pivot.held.pivot.origin == file::PivotOrigin::Ambre;
        if !landed.is_empty() {
            let indices = self.engine_indices();
            self.engine.compute_all_dirty(&indices);
            let own = landed.iter().all(|(_, pivot)| is_own(pivot));
            self.settle_undrawn(if own { Pace::Slice } else { Pace::Whole });
        }
        let (kept, others): (Vec<_>, Vec<_>) = landed.into_iter().partition(|(id, pivot)| {
            let mut tables = self.pivots.tables.iter();
            let table = tables.find(|table| table.asked().id == *id);
            is_own(pivot) || table.is_some_and(|table| shows_the_same(table, &pivot.held))
        });
        for (id, pivot) in others {
            let map = self.sheet_map(SheetRoot::Pivots, &pivot.on);
            if let Err(e) = map.delete(id.as_str()) {
                tracing::warn!("Trame: a pivot table of the file did not leave: {e}");
            }
            left.push(pivot);
        }
        self.doc.commit();
        for (outcome, count) in [
            (Outcome::Carried, kept.len()),
            (Outcome::Approximated, left.len()),
        ] {
            report.record_count(
                TrameConstruct::Excel(XlsxConstruct::PivotTable),
                outcome,
                Count::<Occurrences>::of(count),
            );
        }
        left
    }

    /// Write the settings of one table. `None` for one that names cells the
    /// workbook lacks.
    fn land(&mut self, pivot: &ImportedPivot) -> Option<Id<Pivot>> {
        if self.sheet_map(SheetRoot::Pivots, &pivot.on).len() >= PIVOTS_MAX {
            return None;
        }
        let uid = self.mint_uid()?;
        let mut values = Vec::with_capacity(pivot.held.pivot.values.len());
        for _ in &pivot.held.pivot.values {
            let uid = self.mint_uid()?;
            values.push(Id::<PivotValue>::mint_from(uid.peer, uid.counter));
        }
        let record = self.imported_pivot(pivot, values, &self.sheet_lines())?;
        let id = Id::<Pivot>::mint_from(uid.peer, uid.counter);
        let written: LoroResult<()> = self.create_pivot(&pivot.on, &id, &record);
        if let Err(e) = written {
            tracing::warn!("Trame: a pivot table of the file was refused: {e}");
            return None;
        }
        Some(id)
    }

    fn imported_pivot(
        &self,
        ImportedPivot {
            on, source, held, ..
        }: &ImportedPivot,
        ids: Vec<Id<PivotValue>>,
        lines: &SheetLines<'_>,
    ) -> Option<PivotRecord> {
        let pivot = &held.pivot;
        let source = source.as_ref()?;
        let index = lines.of(source, None)?;
        let range = clipped(pivot.source.range)?;
        let column = |at: Pos<file::PivotCol>| -> Option<Uid> {
            index.col_id(range.cols().into_iter().nth(at.to_usize())?)
        };
        let ranked = |fields: &[file::PivotField], area| -> Option<Vec<(FieldName, FieldRecord)>> {
            let ranks = (0u32..).map(f64::from);
            fields
                .iter()
                .zip(ranks)
                .map(|(field, rank)| {
                    let name = FieldName {
                        column: column(field.column)?,
                        part: part_of(field.part),
                    };
                    let order = match field.order {
                        file::LabelOrder::Ascending => SortOrder::Ascending,
                        file::LabelOrder::Descending => SortOrder::Descending,
                    };
                    Some((name, FieldRecord { area, rank, order }))
                })
                .collect()
        };
        let mut fields = ranked(&pivot.rows, PivotArea::Rows)?;
        fields.extend(ranked(&pivot.across, PivotArea::Columns)?);
        let values = ids
            .into_iter()
            .zip(&pivot.values)
            .zip((0u32..).map(f64::from));
        let values = values.map(|((id, value), rank)| {
            let record = ValueRecord {
                column: column(value.column)?,
                figure: figure_of(value.figure),
                share: match value.share {
                    file::Shares::Off => Share::Off,
                    file::Shares::OfTotal => Share::OfTotal,
                },
                rank,
            };
            Some((id, record))
        });
        let left_out = pivot.left_out.iter();
        let left_out = left_out.map(|(at, label)| Some((column(*at)?, key_of(label))));
        let corner = clipped(pivot.shown)?.top_left;
        Some(PivotRecord {
            source: Some(FollowingRange::on(source, range, index)),
            grows: match pivot.source.grown {
                file::Grown::No => Grows::No,
                file::Grown::Under => Grows::Under,
            },
            corner: Some(Corner::over(corner, lines.of(on, None)?)),
            fields,
            values: values.collect::<Option<_>>()?,
            left_out: left_out.collect::<Option<_>>()?,
            totals: match pivot.totals {
                file::PivotTotals::Shown => Totals::Shown,
                file::PivotTotals::Hidden => Totals::Hidden,
            },
        })
    }
}

const fn part_of(part: file::PivotPart) -> Part {
    match part {
        file::PivotPart::Whole => Part::Whole,
        file::PivotPart::Year => Part::Year,
        file::PivotPart::Quarter => Part::Quarter,
        file::PivotPart::Month => Part::Month,
        file::PivotPart::Day => Part::Day,
    }
}

const fn figure_of(figure: file::FileFigure) -> Figure {
    match figure {
        file::FileFigure::Sum => Figure::Sum,
        file::FileFigure::Count => Figure::Count,
        file::FileFigure::Average => Figure::Average,
        file::FileFigure::Smallest => Figure::Smallest,
        file::FileFigure::Largest => Figure::Largest,
    }
}

/// The key of a label a file leaves out, folded as a cell of the source is.
fn key_of(label: &file::PivotLabel) -> LabelKey {
    match label {
        file::PivotLabel::Number(n) => Label::Number(*n).key(),
        file::PivotLabel::Text(text) => Label::Text(text.clone()).key(),
        file::PivotLabel::Boolean(b) => LabelKey::Boolean(*b),
        file::PivotLabel::Error(error) => LabelKey::Error(error.clone()),
        file::PivotLabel::Empty => LabelKey::Empty,
    }
}

/// Whether `table` stands over the cells the file shows, with the same figures
/// and the same labels. The words of a title are those of another program.
fn shows_the_same(table: &Worked, held: &BookPivot) -> bool {
    let shown = clipped(held.pivot.shown);
    let (Standing::Over(rect), Some(shown), Some(worked)) =
        (table.standing(), shown, table.shown())
    else {
        return false;
    };
    let cells: HashMap<CellPos, &BookCell> = held
        .figures
        .iter()
        .map(|cell| {
            let at = CellPos::new(Pos::new(cell.at.row.get()), Pos::new(cell.at.col.get()));
            (at, cell)
        })
        .collect();
    rect == shown
        && rect.cells().all(|at| {
            let cell = worked.cell(
                at.row.len_from(rect.top_left.row),
                at.col.len_from(rect.top_left.col),
            );
            let file = cells
                .get(&at)
                .map_or(Held::Other, |cell| Held::of(&cell.content));
            match &cell {
                PivotCell::Value { value, .. } => file.is(value.get()),
                PivotCell::Label { label, .. } => file.is(&label.value()),
                PivotCell::Blank => !matches!(file, Held::Number(_)),
                PivotCell::Title { .. } | PivotCell::Figure(_) | PivotCell::Total => true,
            }
        })
}

/// What a cell of the file holds.
enum Held<'a> {
    Number(f64),
    Text(&'a str),
    /// Nothing, a truth value or an error.
    Other,
}

impl<'a> Held<'a> {
    fn of(content: &'a BookContent) -> Self {
        let BookContent::Literal(raw) = content else {
            return Self::Other;
        };
        if let Some(text) = raw.strip_prefix(QUOTE_PREFIX) {
            return Self::Text(text);
        }
        match raw.parse::<f64>() {
            Ok(n) if n.is_finite() => Self::Number(n),
            _ if matches!(raw.as_str(), "" | "TRUE" | "FALSE") => Self::Other,
            _ => Self::Text(raw),
        }
    }

    /// Whether the cell shows `value`. A sum taken in another order differs in
    /// its last digits.
    fn is(&self, value: &CellValue) -> bool {
        match (self, value) {
            (Self::Number(a), CellValue::Number(b)) => {
                (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
            }
            (Self::Text(a), CellValue::Text(b)) => a.to_lowercase() == b.to_lowercase(),
            (Self::Number(_), _) | (_, CellValue::Number(_) | CellValue::Text(_)) => false,
            // Each program has its own word for an empty label or an error.
            _ => true,
        }
    }
}

/// The tests of the pivot tables of a file.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "landing_tests.rs"]
mod tests;

//! The cells of a pivot table as a file holds them.
//!
//! A file names no reader, so its words are in the language of the workbook,
//! as its numbers are (`LOCALE-020`).

use ambre_bus::CellRect;
use ambre_bus::interop::Outcome;
use ambre_commands::Locale;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{IdxVec, Pos};
use ambre_xlsx::book::BookPivot;
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::pivot::{
    Added, FileFigure, FilePivot, FileSource, Grown, LabelOrder, OwnStyle, PivotField, PivotLabel,
    PivotOrigin, PivotPart, PivotTotals, PivotValue, Shares,
};
use ambre_xlsx::report::XlsxConstruct;

use super::settings::{Field, FieldArea, Figure, LabelKey, Part, Share, Totals};
use super::settle::Worked;
use super::source::Grows;

use crate::logic::TrameState;
use crate::logic::document::SheetIndex;
use crate::logic::formula::types::{CellId, CellValue, EngineSheet};
use crate::logic::print::light_header;
use crate::logic::styles::StyleRecord;
use crate::logic::xlsx_export::excel_ref;
use crate::message::{CellGround, CellPos, SortOrder, TrameConstruct, TrameReport};

/// A cell of a table as a workbook file writes it.
#[derive(Debug)]
pub(in crate::logic) struct FileCell {
    pub(in crate::logic) at: CellPos,
    pub(in crate::logic) value: CellValue,
    pub(in crate::logic) style: StyleRecord,
    /// What the table added to the style the cell stores. `None` for a cell
    /// that stores none.
    pub(in crate::logic) added: Option<Vec<Added>>,
}

impl TrameState {
    /// The language of the words of a file.
    pub(in crate::logic) fn file_language(&self) -> Locale {
        match self.document_locale().as_str() {
            Some(tag) if tag.split('-').next() == Some("fr") => Locale::Fr,
            _ => Locale::En,
        }
    }

    /// Every cell the tables of `sheet` show, over the style `held` stores.
    /// A stopped table shows the error of its corner alone.
    pub(in crate::logic) fn pivot_file_cells(
        &self,
        sheet: Pos<EngineSheet>,
        index: &SheetIndex,
        held: impl Fn(CellPos) -> StyleRecord,
    ) -> Vec<FileCell> {
        let language = self.file_language();
        let header = light_header();
        let is_stored = |at: CellPos| {
            index
                .resolve(at)
                .is_some_and(|(row, col)| self.engine.is_filled(CellId::bound(sheet, row, col)))
        };
        self.engine
            .placed
            .rects(sheet)
            .flat_map(|rect| rect.cells())
            .filter(|at| !is_stored(*at))
            .filter_map(|at| {
                let value = self.engine.placed.at(sheet, at)?;
                let own = held(at);
                let mut style = own.clone();
                let Some(face) = self.pivot_face(sheet, at, &style.style, language) else {
                    return Some(FileCell {
                        at,
                        value,
                        style,
                        added: None,
                    });
                };
                style.bold = style.bold.max(face.weight);
                style.style = face.style;
                if face.ground == CellGround::Header && style.style.bg.is_none() {
                    style.style.bg = Some(header);
                }
                let value = face.word.map_or(value, CellValue::Text);
                let added = (own != StyleRecord::default()).then(|| added(&own, &style));
                Some(FileCell {
                    at,
                    value,
                    style,
                    added,
                })
            })
            .collect()
    }

    /// The settings of the tables of `sheet`, whose cells the file holds as
    /// `cells`. `name_of` gives the name of a sheet in the file. A table whose
    /// source is gone leaves its error alone.
    pub(in crate::logic) fn exported_pivots(
        &self,
        sheet: Pos<EngineSheet>,
        cells: &[FileCell],
        name_of: impl Fn(&Id<Sheet>) -> String,
        report: &mut TrameReport,
    ) -> Vec<BookPivot> {
        let mut pivots = Vec::new();
        for table in self.pivots.on(sheet) {
            let pivot = self.exported_pivot(table, cells, &name_of);
            if pivot.is_none() {
                report.record(
                    TrameConstruct::Excel(XlsxConstruct::PivotTable),
                    Outcome::Approximated,
                );
            }
            pivots.extend(pivot.map(|pivot| BookPivot {
                pivot,
                figures: Vec::new(),
            }));
        }
        pivots
    }

    fn exported_pivot(
        &self,
        table: &Worked,
        cells: &[FileCell],
        name_of: &impl Fn(&Id<Sheet>) -> String,
    ) -> Option<FilePivot> {
        let asked = table.asked();
        let source = asked.source?;
        let settings = &asked.settings;
        let shown = table
            .covers()
            .unwrap_or_else(|| CellRect::cell(asked.corner));
        let language = self.file_language();
        let mut counted = source.rect;
        counted.bottom_right.row = counted.bottom_right.row.max(table.last());
        let fields = |fields: &IdxVec<FieldArea, Field>| fields.iter().map(file_field).collect();
        let values = settings.measures.iter().map(|measure| PivotValue {
            column: Pos::new(measure.column.get()),
            figure: match measure.figure {
                Figure::Sum => FileFigure::Sum,
                Figure::Count => FileFigure::Count,
                Figure::Average => FileFigure::Average,
                Figure::Smallest => FileFigure::Smallest,
                Figure::Largest => FileFigure::Largest,
            },
            share: match measure.share {
                Share::Off => Shares::Off,
                Share::OfTotal => Shares::OfTotal,
            },
            title: table
                .shown()
                .map(|shown| shown.named_figure(*measure, language))
                .unwrap_or_default(),
        });
        let left_out = settings.filters.iter().flat_map(|filter| {
            // A set has no order, and one workbook writes one file.
            let mut labels: Vec<&LabelKey> = filter.left_out.iter().collect();
            labels.sort_unstable();
            let column = Pos::new(filter.column.get());
            labels
                .into_iter()
                .map(move |label| (column, file_label(label)))
        });
        let styled = cells.iter().filter(|cell| shown.contains(cell.at));
        Some(FilePivot {
            shown: file_range(shown)?,
            source: FileSource {
                sheet: name_of(self.sheets_by_idx.get(source.sheet.to_usize())?),
                range: file_range(source.rect)?,
                counted: file_range(counted)?,
                grown: match source.grows {
                    Grows::No => Grown::No,
                    Grows::Under => Grown::Under,
                },
            },
            rows: fields(&settings.rows),
            across: fields(&settings.columns),
            values: values.collect(),
            left_out: left_out.collect(),
            totals: match settings.totals {
                Totals::Shown => PivotTotals::Shown,
                Totals::Hidden => PivotTotals::Hidden,
            },
            origin: PivotOrigin::Ambre,
            styled: styled
                .filter_map(|cell| {
                    Some(OwnStyle {
                        at: excel_ref(cell.at)?,
                        added: cell.added.clone()?,
                    })
                })
                .collect(),
        })
    }
}

fn file_field(field: &Field) -> PivotField {
    PivotField {
        column: Pos::new(field.column.get()),
        part: match field.part {
            Part::Whole => PivotPart::Whole,
            Part::Year => PivotPart::Year,
            Part::Quarter => PivotPart::Quarter,
            Part::Month => PivotPart::Month,
            Part::Day => PivotPart::Day,
        },
        order: match field.order {
            SortOrder::Ascending => LabelOrder::Ascending,
            SortOrder::Descending => LabelOrder::Descending,
        },
    }
}

fn file_label(label: &LabelKey) -> PivotLabel {
    match label {
        LabelKey::Number(bits) => PivotLabel::Number(f64::from_bits(*bits)),
        LabelKey::Text(text) => PivotLabel::Text(text.clone()),
        LabelKey::Boolean(b) => PivotLabel::Boolean(*b),
        LabelKey::Error(error) => PivotLabel::Error(error.clone()),
        LabelKey::Empty => PivotLabel::Empty,
    }
}

fn file_range(rect: CellRect) -> Option<CellRange> {
    Some(CellRange::spanning(
        excel_ref(rect.top_left)?,
        excel_ref(rect.bottom_right)?,
    ))
}

/// What a table shows over `own`, the style of the user, to give `style`.
fn added(own: &StyleRecord, style: &StyleRecord) -> Vec<Added> {
    let (a, b) = (&own.style, &style.style);
    let parts = [
        (Added::Bold, own.bold != style.bold),
        (Added::Fill, a.bg != b.bg),
        (
            Added::Format,
            (&a.format, a.decimals, a.grouping, &a.currency)
                != (&b.format, b.decimals, b.grouping, &b.currency),
        ),
        (Added::Align, a.h_align != b.h_align),
        (Added::Wrap, a.wrap != b.wrap),
        (Added::Line, a.borders != b.borders),
    ];
    let parts = parts.into_iter().filter(|(_, differs)| *differs);
    parts.map(|(part, _)| part).collect()
}

/// The unit tests of the cells of a file.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "files_tests.rs"]
mod tests;

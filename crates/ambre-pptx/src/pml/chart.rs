//! The charts of a deck: the frame on the slide, the chart part it names and
//! the workbook PowerPoint opens to edit the values.

use std::iter;

use ambre_chart::{FileCell, FileCells, FileChart};
use ambre_chart_codec::drawingml;
use ambre_core::index::Pos;
use ambre_core::{Count, NarrowCount, Validated};
use ambre_xlsx::Workbook;
use ambre_xlsx::cellref::{CellRef, Col, Row};
use ambre_xlsx::model::{Cell, Content, Sheet, SheetName, StyleId, Value};

use crate::PptxError;
use crate::opc::{PackageWriter, PartName, RelId, RelKind, RelTarget};
use crate::pml::names::{part, rel};

const CHART_TYPE: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
const WORKBOOK_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// The one sheet of an embedded workbook.
const SHEET: &str = "Sheet1";

/// The charts a deck holds so far, each named by its number.
pub(super) enum WrittenCharts {}

impl NarrowCount for WrittenCharts {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WrittenDeckCharts");
}

/// Add the part of `chart` and its workbook, related to the slide `source`.
/// Answers the id the frame names it by.
pub(super) fn add_chart(
    w: &mut PackageWriter,
    source: &PartName,
    charts: &mut Count<WrittenCharts>,
    chart: &FileChart,
) -> Result<RelId, PptxError> {
    *charts = charts.incremented();
    let number = charts.get();
    let name = part(&format!("/ppt/charts/chart{number}.xml"))?;
    let (chart, workbook) = with_workbook(chart)?;
    let written = ambre_xlsx::write(&workbook).map_err(|_| PptxError::ChartValues)?;
    let embedded = part(&format!(
        "/ppt/embeddings/Microsoft_Excel_Sheet{number}.xlsx"
    ))?;
    let id = w.relate(&name, rel!("package"), RelTarget::Part(embedded.clone()));
    w.part(embedded, Some(WORKBOOK_TYPE), written.bytes.into_role());
    w.part(
        name.clone(),
        Some(CHART_TYPE),
        drawingml::write(&chart, Some(&id)),
    );
    Ok(w.relate(source, rel!("chart"), RelTarget::Part(name)))
}

/// `chart` citing the cells of a workbook that holds its values and nothing
/// else (`CHART-035`): one column per series, after the labels they share.
fn with_workbook(chart: &FileChart) -> Result<(FileChart, Workbook), PptxError> {
    let mut chart = chart.clone();
    let mut sheet = Columns::default();
    for series in &mut chart.series {
        series.across.range = sheet.place(None, &series.across.cells);
        let name = series.name.cells.first().cloned();
        series.values.range = sheet.place(Some(name.clone()), &series.values.cells);
        series.name = FileCells {
            range: name.as_ref().and_then(|_| sheet.head_of_last()),
            cells: name.into_iter().collect(),
        };
    }
    let name = Validated::<SheetName>::parse(SHEET.to_owned());
    let mut held = Sheet::named(name.map_err(|_| PptxError::ChartValues)?);
    held.cells = sheet.cells;
    held.cells.sort_by_key(|cell| cell.at);
    let workbook = Workbook {
        sheets: vec![held],
        ..Workbook::default()
    };
    Ok((chart, workbook))
}

/// The columns of the workbook, as the series fill them.
#[derive(Default)]
struct Columns {
    cells: Vec<Cell>,
    /// The next free column.
    next: Pos<Col>,
    /// The labels written last, and the range that holds them.
    shared: Option<(Vec<FileCell>, Validated<ambre_chart::CitedRange>)>,
}

impl Columns {
    /// Write `cells` in a column of their own, under `head`. Labels, which
    /// have no head, take the column of the same labels before them.
    fn place(
        &mut self,
        head: Option<Option<FileCell>>,
        cells: &[FileCell],
    ) -> Option<Validated<ambre_chart::CitedRange>> {
        if cells.is_empty() {
            return None;
        }
        if let (None, Some((labels, range))) = (&head, &self.shared)
            && labels == cells
        {
            return Some(range.clone());
        }
        let col = self.next;
        let is_shared = head.is_none();
        let column = iter::once(head.flatten()).chain(cells.iter().cloned().map(Some));
        let mut last = CellRef::new(Pos::new(0), col)?;
        for (row, cell) in column.enumerate() {
            last = CellRef::new(Pos::<Row>::from_index(row)?, col)?;
            let value = match cell {
                None | Some(FileCell::Empty) => continue,
                Some(FileCell::Number(number)) => Value::Number(number.get()),
                Some(FileCell::Text(text)) => Value::Text(text.as_str().to_owned()),
            };
            self.cells.push(Cell {
                at: last,
                content: Content::Value(value),
                style: StyleId::DEFAULT,
            });
        }
        self.next = Pos::new(col.get().saturating_add(1));
        let first = CellRef::new(Pos::new(1), col)?;
        let range = Validated::new(format!("{SHEET}!{}:{}", fixed(first), fixed(last)));
        if is_shared {
            self.shared = Some((cells.to_vec(), range.clone()));
        }
        Some(range)
    }

    /// The cell above the column written last.
    fn head_of_last(&self) -> Option<Validated<ambre_chart::CitedRange>> {
        let col = Pos::new(self.next.get().checked_sub(1)?);
        let head = CellRef::new(Pos::new(0), col)?;
        Some(Validated::new(format!("{SHEET}!{}", fixed(head))))
    }
}

/// `at` as an absolute reference, `$B$2`.
fn fixed(at: CellRef) -> String {
    let text = at.to_string();
    let digits = text
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(text.len());
    let (col, row) = text.split_at(digits);
    format!("${col}${row}")
}

#[cfg(test)]
#[path = "chart_tests.rs"]
mod tests;

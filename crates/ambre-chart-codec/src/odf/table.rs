//! The copy of the values a chart document keeps, in its `local-table`.

use ambre_chart::{ChartLoss, FileCell, FileCells};
use ambre_core::{Bounded, Validated};
use ambre_opc::dom::{Element, Ns};

use crate::losses::Losses;
use crate::reading::MAX_POINTS;

/// The name a chart gives its own table, and the start of each address that
/// cites it.
pub(super) const LOCAL: &str = "local-table";

/// The most columns the table keeps, past the series of any chart.
const MAX_COLUMNS: usize = 1_024;

/// One column: the cell of the head, then the values.
#[derive(Clone, Default)]
struct Column {
    /// The ranges its cells stand for, as the file notes them.
    notes: Vec<String>,
    head: Option<FileCell>,
    cells: Vec<FileCell>,
}

/// The table, by column.
#[derive(Default)]
pub(super) struct LocalTable {
    columns: Vec<Column>,
}

impl LocalTable {
    /// The table of `chart`. A chart with none answers an empty one.
    pub(super) fn of(chart: &Element, losses: &mut Losses) -> Self {
        let mut table = Self::default();
        let Some(element) = chart.child(Ns::Table, "table") else {
            return table;
        };
        let head = element.child(Ns::Table, "table-header-rows");
        if let Some(row) = head.and_then(|rows| rows.child(Ns::Table, "table-row")) {
            table.row(row, |column, cell| column.head = Some(cell));
        }
        let body = element.child(Ns::Table, "table-rows").unwrap_or(element);
        let rows = body.elements().filter(|e| e.is(Ns::Table, "table-row"));
        let mut length: usize = 0;
        for row in rows {
            if length == MAX_POINTS {
                losses.meet(ChartLoss::LongSeries);
                break;
            }
            table.row(row, |column, cell| {
                column.cells.resize(length, FileCell::Empty);
                column.cells.push(cell);
            });
            length = length.saturating_add(1);
        }
        for column in &mut table.columns {
            column.cells.resize(length, FileCell::Empty);
        }
        table
    }

    fn row(&mut self, row: &Element, mut put: impl FnMut(&mut Column, FileCell)) {
        let mut at: usize = 0;
        for cell in row.elements().filter(|e| e.is(Ns::Table, "table-cell")) {
            let repeats = cell.attr_in(Ns::Table, "number-columns-repeated");
            let repeats = repeats.and_then(|count| count.parse().ok()).unwrap_or(1);
            let value = value_of(cell);
            let end = at.saturating_add(repeats).min(MAX_COLUMNS);
            if self.columns.len() < end {
                self.columns.resize(end, Column::default());
            }
            for column in self.columns.iter_mut().take(end).skip(at) {
                put(column, value.clone());
            }
            let note = cell
                .path(Ns::Draw, &["g"])
                .and_then(|group| group.child(Ns::Svg, "desc"));
            if let (Some(note), Some(column)) = (note, self.columns.get_mut(at)) {
                column.notes.push(note.text());
            }
            at = end;
        }
    }

    /// The values at the address `cited`, or those of the column `at` when
    /// the table does not say what each column stands for.
    pub(super) fn values(&self, cited: Option<&str>, at: usize) -> FileCells {
        let Some(cited) = cited.filter(|cited| !cited.is_empty()) else {
            return FileCells::default();
        };
        FileCells {
            range: cited_range(cited),
            cells: self
                .column(cited, at)
                .map(|column| column.cells.clone())
                .unwrap_or_default(),
        }
    }

    /// The name at the address `cited`, as [`Self::values`] finds it.
    pub(super) fn name(&self, cited: Option<&str>, at: usize) -> FileCells {
        let Some(cited) = cited.filter(|cited| !cited.is_empty()) else {
            return FileCells::default();
        };
        let head = self
            .column(cited, at)
            .and_then(|column| column.head.clone());
        FileCells {
            range: cited_range(cited),
            cells: head.into_iter().collect(),
        }
    }

    fn column(&self, cited: &str, at: usize) -> Option<&Column> {
        if let Some(own) = own_column(cited) {
            return self.columns.get(own);
        }
        let noted = |column: &&Column| column.notes.iter().any(|note| note == cited);
        self.columns
            .iter()
            .find(noted)
            .or_else(|| self.columns.get(at))
    }
}

/// The range `cited` names, or `None` for one of the chart's own table.
fn cited_range(cited: &str) -> Option<Validated<ambre_chart::CitedRange>> {
    own_column(cited).is_none().then(|| Validated::new(cited))
}

/// The column an address of the chart's own table names: 1 for
/// `local-table.$B$2:.$B$9`.
fn own_column(cited: &str) -> Option<usize> {
    let cell = cited.strip_prefix(LOCAL)?.strip_prefix('.')?;
    let letters = cell.trim_start_matches('$').bytes();
    let number = letters
        .take_while(u8::is_ascii_uppercase)
        .try_fold(0_usize, |sum, letter| {
            sum.checked_mul(26)?
                .checked_add(usize::from(letter - b'A') + 1)
        })?;
    number.checked_sub(1)
}

/// The letters of the column `at`.
pub(super) fn letters_of(at: usize) -> String {
    let mut left = at + 1;
    let mut letters = Vec::new();
    while left > 0 {
        let digit = (left - 1) % 26;
        letters.push(char::from(b'A' + digit as u8));
        left = (left - 1) / 26;
    }
    letters.iter().rev().collect()
}

fn value_of(cell: &Element) -> FileCell {
    let is_text = matches!(cell.attr_in(Ns::Office, "value-type"), Some("string"));
    if !is_text && let Some(number) = cell.attr_in(Ns::Office, "value") {
        // LibreOffice writes `NaN` for an empty cell.
        return match number.parse::<f64>().ok().and_then(Bounded::new) {
            Some(number) => FileCell::Number(number),
            None => FileCell::Empty,
        };
    }
    let words = paragraphs(cell);
    if words.is_empty() {
        FileCell::Empty
    } else {
        FileCell::Text(Validated::new(words))
    }
}

/// The paragraphs of `element`, on one line.
pub(super) fn paragraphs(element: &Element) -> String {
    let lines = element.elements().filter(|e| e.is(Ns::Text, "p"));
    lines.map(Element::text).collect::<Vec<_>>().join(" ")
}

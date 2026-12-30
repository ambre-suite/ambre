//! The form state of the table of values of a chart on the board
//! (`TOILE-UI-609`, `CHROME-693`).
//!
//! The document holds the cells, and the form holds the one text the user is
//! typing. A text leaves as one write, when the user leaves its cell. A block
//! copied from a sheet fills the table from the cell it is pasted in. The view
//! is `chrome::chart_table`.

use ambre_chart::{FileCell, LabelDays, SeriesIn};
use ambre_client_core::CellFloat;
use ambre_client_core::number_pattern::DateParts;
use ambre_commands::trf;
use ambre_core::hash::HashMap;
use ambre_core::id::{ChartLine, Element, Id};
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Flag as _, Validated};

use super::chart_panel::ShownChart;
use crate::message::{BoardChart, ChartWrite, TableCell, TableLine, chart_cell_text, lines_beside};

/// The rows the table shows before the user asks for more.
const FIRST_ROWS: Len<TableLine> = Len::new(20);
/// The columns the table shows before the user asks for more.
const FIRST_COLUMNS: Len<TableLine> = Len::new(12);
/// The rows one press adds.
const MORE_ROWS: Len<TableLine> = Len::new(100);
/// The columns one press adds.
const MORE_COLUMNS: Len<TableLine> = Len::new(20);

/// The symbols a sheet writes beside an amount.
const SYMBOLS: [char; 6] = ['$', '\u{20ac}', '\u{a3}', '\u{a5}', '\u{20b9}', '\u{20bd}'];

ambre_core::define_flag! {
    /// Whether the last paste held more than the table takes.
    pub enum Cut {
        No,
        Yes,
    }

    /// Whether the chart holds lines the table does not show.
    pub enum Hidden {
        No,
        Yes,
    }
}

/// One cell, as its field shows it.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    text: String,
    /// What a screen reader calls the field.
    name: String,
}

/// The text the user is typing in a cell.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    at: TableCell,
    text: String,
}

/// The table on show, and the text being typed in it.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    chart: Option<ShownChart>,
    shown: HashMap<TableCell, Shown>,
    draft: Option<Draft>,
    rows: Len<TableLine>,
    columns: Len<TableLine>,
    cut: Cut,
}

impl Default for State {
    fn default() -> Self {
        Self {
            chart: None,
            shown: HashMap::default(),
            draft: None,
            rows: FIRST_ROWS,
            columns: FIRST_COLUMNS,
            cut: Cut::No,
        }
    }
}

/// What happened to the table.
#[derive(Clone, Debug)]
pub enum Msg {
    /// The board says which chart is selected and what it holds.
    Listed(Option<ShownChart>),
    /// The text of a cell changed under the keys of the user.
    Typed(TableCell, String),
    /// The user left a cell.
    Left(TableCell),
    /// The user pressed Enter in a cell.
    Entered(TableCell),
    /// The user gave up what they typed.
    Escaped,
    /// The user pasted a text in a cell.
    Pasted(TableCell, String),
    /// The user asked for the lines the table leaves out.
    More,
}

/// What the view does for the table.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Write to this chart.
    Write(Id<Element>, ChartWrite),
    /// Put the keys in this cell.
    Go(TableCell),
}

impl State {
    /// The rows on show, in order.
    #[must_use]
    pub fn rows(&self) -> Vec<Id<ChartLine>> {
        self.lines(|chart| &chart.rows, self.rows)
    }

    /// The columns on show, in order.
    #[must_use]
    pub fn columns(&self) -> Vec<Id<ChartLine>> {
        self.lines(|chart| &chart.columns, self.columns)
    }

    fn lines(
        &self,
        of: fn(&BoardChart) -> &Vec<Id<ChartLine>>,
        most: Len<TableLine>,
    ) -> Vec<Id<ChartLine>> {
        let chart = self.chart.as_ref();
        chart.map_or_else(Vec::new, |shown| {
            let lines = of(&shown.chart).iter();
            lines.take(most.to_usize()).cloned().collect()
        })
    }

    /// The text of the field of `cell`: what the user types, or what the
    /// chart holds.
    #[must_use]
    pub fn text(&self, cell: &TableCell) -> &str {
        match &self.draft {
            Some(draft) if draft.at == *cell => &draft.text,
            _ => self.held(cell),
        }
    }

    /// What a screen reader calls the field of `cell`.
    #[must_use]
    pub fn name(&self, cell: &TableCell) -> &str {
        self.shown.get(cell).map_or("", |shown| &shown.name)
    }

    #[must_use]
    pub const fn cut(&self) -> Cut {
        self.cut
    }

    #[must_use]
    pub fn hidden(&self) -> Hidden {
        let all = self.chart.as_ref().map_or((0, 0), |shown| {
            (shown.chart.rows.len(), shown.chart.columns.len())
        });
        Hidden::from_bool(all.0 > self.rows.to_usize() || all.1 > self.columns.to_usize())
    }

    /// The text the chart holds in `cell`.
    fn held(&self, cell: &TableCell) -> &str {
        self.shown.get(cell).map_or("", |shown| &shown.text)
    }

    /// Apply `msg`. What the view does for it, in order.
    pub fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::Listed(chart) => {
                let same = match (&self.chart, &chart) {
                    (Some(before), Some(now)) => before.id == now.id,
                    _ => false,
                };
                // Another chart takes the table: the text goes to its own.
                let asks = if same { Vec::new() } else { self.settle() };
                if !same {
                    *self = Self::default();
                }
                self.chart = chart;
                self.read();
                // A line a peer took away takes the text with it.
                self.draft
                    .take_if(|draft| !self.shown.contains_key(&draft.at));
                asks
            }
            Msg::Typed(at, text) => {
                self.draft = Some(Draft { at, text });
                Vec::new()
            }
            Msg::Left(at) => {
                if self.draft.as_ref().is_some_and(|draft| draft.at == at) {
                    self.settle()
                } else {
                    Vec::new()
                }
            }
            Msg::Entered(at) => {
                let mut asks = self.settle();
                asks.extend(self.under(&at).map(Ask::Go));
                asks
            }
            Msg::Escaped => {
                self.draft = None;
                Vec::new()
            }
            Msg::Pasted(at, text) => self.paste(at, &text),
            Msg::More => {
                self.rows += MORE_ROWS;
                self.columns += MORE_COLUMNS;
                self.read();
                Vec::new()
            }
        }
    }

    /// Send the text being typed, when the chart does not hold it.
    fn settle(&mut self) -> Vec<Ask> {
        let (Some(draft), Some(shown)) = (self.draft.take(), &self.chart) else {
            return Vec::new();
        };
        let rank = |lines: &[Id<ChartLine>], line| lines.iter().position(|held| held == line);
        let chart = &shown.chart;
        let spot = (
            rank(&chart.rows, &draft.at.row),
            rank(&chart.columns, &draft.at.column),
        );
        let (Some(row), Some(column)) = spot else {
            return Vec::new();
        };
        let cell = read_cell(
            &draft.text,
            chart,
            Pos::from_usize(row),
            Pos::from_usize(column),
        );
        let held = chart.cells.get(row).and_then(|row| row.get(column));
        // `1.0` typed over 1 says nothing new, and nor does a text left as it
        // was: a figure shows fewer digits than it holds.
        if held == Some(&cell) || draft.text.trim() == self.held(&draft.at) {
            return Vec::new();
        }
        self.keep(&draft);
        self.fill(draft.at, vec![vec![cell]])
    }

    /// Show `draft` as held until the board answers, so the field never
    /// shows the text before it.
    fn keep(&mut self, draft: &Draft) {
        if let Some(shown) = self.shown.get_mut(&draft.at) {
            draft.text.trim().clone_into(&mut shown.text);
        }
    }

    fn fill(&self, at: TableCell, cells: Vec<Vec<FileCell>>) -> Vec<Ask> {
        self.chart
            .iter()
            .map(|shown| {
                let write = ChartWrite::Fill {
                    at: at.clone(),
                    cells: cells.clone(),
                };
                Ask::Write(shown.id.clone(), write)
            })
            .collect()
    }

    /// Fill the table with a block of cells. A text of one cell asks for
    /// nothing: the field takes it as typed.
    fn paste(&mut self, at: TableCell, text: &str) -> Vec<Ask> {
        self.cut = Cut::No;
        let Some(shown) = &self.chart else {
            return Vec::new();
        };
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let block = text.strip_suffix('\n').unwrap_or(&text);
        if !block.contains(['\n', '\t']) {
            return Vec::new();
        }
        let chart = &shown.chart;
        let rank = |lines: &[Id<ChartLine>], line| lines.iter().position(|held| held == line);
        let (Some(top), Some(left)) =
            (rank(&chart.rows, &at.row), rank(&chart.columns, &at.column))
        else {
            return Vec::new();
        };
        let rows = lines_beside(Len::ONE).to_usize().saturating_sub(top);
        let cells: Vec<Vec<_>> = block
            .split('\n')
            .take(rows)
            .enumerate()
            .map(|(down, line)| {
                let cells = line.split('\t').enumerate();
                cells
                    .map(|(across, text)| {
                        let row = Pos::from_usize(top + down);
                        read_cell(text, chart, row, Pos::from_usize(left + across))
                    })
                    .collect()
            })
            .collect();
        let widest = cells.iter().map(Vec::len).max().unwrap_or(0);
        let height = chart.rows.len().max(top + cells.len());
        let room = lines_beside(Len::of(height)).to_usize();
        self.cut = Cut::from_bool(block.split('\n').count() > rows || left + widest > room);
        self.draft = None;
        self.fill(at, cells)
    }

    /// The cell under `at`, among the rows on show.
    fn under(&self, at: &TableCell) -> Option<TableCell> {
        let rows = self.rows();
        let next = rows.iter().skip_while(|row| **row != at.row).nth(1)?;
        Some(TableCell {
            row: next.clone(),
            column: at.column.clone(),
        })
    }

    /// Read the cells on show off the chart.
    fn read(&mut self) {
        self.shown.clear();
        let Some(chart) = self.chart.as_ref().map(|shown| shown.chart.clone()) else {
            return;
        };
        let (rows, columns) = (self.rows(), self.columns());
        // A label shows as the axis of the chart does: a day as a date.
        let days = chart.choices.formats.across.as_ref();
        let days = days.filter(|_| chart.days == LabelDays::Days);
        let text = |cell: Option<&FileCell>, row, column| {
            let code =
                days.filter(|_| is_label(&chart, Pos::from_usize(row), Pos::from_usize(column)));
            cell.and_then(|cell| chart_cell_text(cell, code, &chart.forms))
                .map_or_else(String::new, Validated::into_string)
        };
        let heads: Vec<_> = columns
            .iter()
            .enumerate()
            .map(|(at, _)| text(chart.cells.first().and_then(|row| row.get(at)), 0, at))
            .collect();
        for (down, (row, cells)) in rows.iter().zip(&chart.cells).enumerate() {
            let head = text(cells.first(), down, 0);
            for (across, column) in columns.iter().enumerate() {
                let line = |head: &str, at: usize| match head {
                    "" => (at + 1).to_string(),
                    head => head.to_owned(),
                };
                let name = match (down, across) {
                    (0, 0) => ambre_commands::tr!("Corner of the table").to_owned(),
                    (0, _) => trf!("Name of column {number}", number = across + 1),
                    (_, 0) => trf!("Name of row {number}", number = down + 1),
                    _ => trf!(
                        "Row {row}, column {column}",
                        row = line(&head, down),
                        column = line(heads.get(across).map_or("", String::as_str), across)
                    ),
                };
                let cell = TableCell {
                    row: row.clone(),
                    column: column.clone(),
                };
                let text = text(cells.get(across), down, across);
                self.shown.insert(cell, Shown { text, name });
            }
        }
    }
}

/// Whether the cell in these places names a place of the chart.
fn is_label(chart: &BoardChart, row: Pos<TableLine>, column: Pos<TableLine>) -> bool {
    let first = Pos::default();
    match chart.series_in {
        SeriesIn::Columns => column == first && row > first,
        SeriesIn::Rows => row == first && column > first,
    }
}

/// The cell a text typed or pasted in these places makes. A number may stand
/// beside a percent sign or the symbol of a currency, as a sheet shows it. A
/// date is a day among labels that are days.
fn read_cell(
    text: &str,
    chart: &BoardChart,
    row: Pos<TableLine>,
    column: Pos<TableLine>,
) -> FileCell {
    let (text, forms) = (text.trim(), &chart.forms);
    if text.is_empty() {
        return FileCell::Empty;
    }
    if chart.days == LabelDays::Days
        && is_label(chart, row, column)
        && let Some(day) = forms.typed_date(text).and_then(DateParts::of_typed)
        && let Some(day) = Bounded::<CellFloat>::new(day.serial().get() as f64)
    {
        return FileCell::Number(day);
    }
    let number = |text: &str| forms.canonical(text)?.parse::<f64>().ok();
    let read = number(text)
        .or_else(|| Some(number(text.strip_suffix('%')?)? / 100.0))
        .or_else(|| {
            number(
                text.strip_prefix(SYMBOLS)
                    .or_else(|| text.strip_suffix(SYMBOLS))?,
            )
        });
    match read.and_then(Bounded::<CellFloat>::new) {
        Some(value) => FileCell::Number(value),
        None => FileCell::Text(Validated::new(text.to_owned())),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chart_table_form_state_tests.rs"]
mod tests;

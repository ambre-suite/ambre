//! The chart of a file as one block of cells, and back.
//!
//! A file gives each series ranges of its own. Trame stores one range, whose
//! lines are the series, so that an insert or a sort carries them together.

use ambre_chart::{CitedRange, FileAcross, FileCell, FileCells, FileChart, FileSeries, SeriesLook};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Validated};

use super::chart::{
    BlockEnd, BookBody, BookChart, BookObject, BookSeries, ChartBlock, SeriesAlong,
};
use crate::cellref::{CellRange, CellRef};
use crate::floating::{Anchor, Floating, FloatingKind, Tie};
use crate::model::{Cell, Content, NumberFormat, Sheet, Value, Workbook};

/// The most lines a block spans: Trame reads no series past them.
const LINES_MAX: u32 = 255;

/// The most values the copy of one series holds.
const COPIED_MAX: usize = 100_000;

/// Whether a block holds every range of its chart as the file states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fit {
    Whole,
    /// A series, a name or a label stands outside, or changed length.
    Nearest,
}

/// A range that is one line of its sheet.
#[derive(Clone, Copy)]
struct Strip {
    /// The place of the line: its column when the series are columns.
    line: u32,
    first: u32,
    last: u32,
}

impl SeriesAlong {
    /// The place of `at` across the lines, and along them.
    const fn split(self, at: CellRef) -> (u32, u32) {
        match self {
            Self::Columns => (at.col.get(), at.row.get()),
            Self::Rows => (at.row.get(), at.col.get()),
        }
    }

    /// The cell at `along` the line `line`.
    fn cell(self, line: u32, along: u32) -> Option<CellRef> {
        match self {
            Self::Columns => CellRef::new(Pos::new(along), Pos::new(line)),
            Self::Rows => CellRef::new(Pos::new(line), Pos::new(along)),
        }
    }

    /// `range` as one line, `None` when it holds several.
    fn strip(self, range: CellRange) -> Option<Strip> {
        let (line, first) = self.split(range.first());
        let (end, last) = self.split(range.last());
        (line == end).then_some(Strip { line, first, last })
    }
}

/// The sheet and the cells `cells` cites, its sheet in lower case. `None` for
/// a list of ranges, a defined name or another workbook.
fn cited(cells: &FileCells) -> Option<(String, CellRange)> {
    let (sheet, range) = cells.range.as_ref()?.as_str().rsplit_once('!')?;
    let sheet = match sheet.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        Some(quoted) => quoted.replace("''", "'"),
        None => sheet.to_owned(),
    };
    let range = CellRange::parse(&range.replace('$', ""))?;
    Some((sheet.to_lowercase(), range))
}

/// One series whose values stand in the sheet of the block.
struct Placed<'c> {
    strip: Strip,
    series: &'c FileSeries,
}

/// The block of `chart`, the series it shows, and how well it holds them.
/// `None` for a chart whose values stand in no cell of `workbook`.
fn block_of(chart: &FileChart, workbook: &Workbook) -> Option<(ChartBlock, Vec<BookSeries>, Fit)> {
    let values: Vec<_> = chart
        .series
        .iter()
        .map(|series| (series, cited(&series.values)))
        .collect();
    let folded = values
        .iter()
        .find_map(|(_, cited)| Some(cited.as_ref()?.0.clone()))?;
    let sheet = workbook
        .sheets
        .iter()
        .find(|sheet| sheet.name.as_str().to_lowercase() == folded)?;
    let on_sheet = |cells: &FileCells| cited(cells).filter(|(on, _)| *on == folded);
    let along = direction(
        values
            .iter()
            .filter_map(|(_, cited)| Some(cited.as_ref()?.1)),
    );

    let mut placed: Vec<Placed<'_>> = Vec::new();
    for (series, _) in &values {
        let strip = on_sheet(&series.values).and_then(|(_, range)| along.strip(range));
        let Some(strip) = strip else { continue };
        // Two series on one line are one line of the block.
        if !placed.iter().any(|held| held.strip.line == strip.line) {
            placed.push(Placed { strip, series });
        }
    }
    let first = placed.iter().map(|held| held.strip.first).min()?;
    let last = placed.iter().map(|held| held.strip.last).max()?;
    let mut start = placed.iter().map(|held| held.strip.line).min()?;
    let labels = labels(chart, along, &on_sheet)
        .filter(|labels| labels.first == first && labels.line < start)
        .filter(|labels| start - labels.line <= LINES_MAX);
    let end = labels.map_or(start, |labels| labels.line + 1);
    placed.retain(|held| held.strip.line - end < LINES_MAX);
    let stop = placed.iter().map(|held| held.strip.line).max()?;
    if let Some(labels) = labels {
        start = labels.line;
    }

    let named = |held: &Placed<'_>| {
        let name = on_sheet(&held.series.name).and_then(|(_, range)| along.strip(range));
        name.is_some_and(|name| {
            name.line == held.strip.line && name.last.checked_add(1) == Some(first)
        })
    };
    let names = placed.iter().any(named);
    let head = if names { first - 1 } else { first };

    let whole = placed.len() == chart.series.len()
        && placed.iter().all(|held| {
            (held.strip.first, held.strip.last) == (first, last)
                && (held.series.name.is_empty() || named(held))
        })
        && placed.iter().all(|held| {
            let across = &held.series.across;
            across.is_empty()
                || labels.is_some_and(|labels| {
                    let own = on_sheet(across).map(|(_, range)| along.split(range.last()));
                    own.is_some_and(|(line, _)| line == labels.line)
                })
        });
    let range = CellRange::spanning(along.cell(start, head)?, along.cell(stop, last)?);
    let end_of = |names| {
        if names {
            BlockEnd::Names
        } else {
            BlockEnd::Values
        }
    };
    let block = ChartBlock {
        sheet: sheet.name.as_str().to_owned(),
        range,
        along,
        names: end_of(names),
        labels: end_of(labels.is_some()),
    };
    let series = placed
        .iter()
        .filter_map(|held| {
            Some(BookSeries {
                first: along.cell(held.strip.line, first)?,
                look: held.series.look,
            })
        })
        .collect();
    Some((block, series, if whole { Fit::Whole } else { Fit::Nearest }))
}

/// Whether the series whose values stand in `ranges` are columns or rows. One
/// value per series says nothing, and the places of the series then tell.
fn direction(ranges: impl Iterator<Item = CellRange>) -> SeriesAlong {
    let mut single: Option<CellRef> = None;
    let mut rows = false;
    for range in ranges {
        let (first, last) = (range.first(), range.last());
        if first.row != last.row {
            return SeriesAlong::Columns;
        }
        if first.col != last.col {
            return SeriesAlong::Rows;
        }
        let held = *single.get_or_insert(first);
        rows |= held.col == first.col && held.row != first.row;
    }
    if rows {
        SeriesAlong::Rows
    } else {
        SeriesAlong::Columns
    }
}

/// The line of the labels: the nearest one to the series, for labels on
/// several levels.
fn labels(
    chart: &FileChart,
    along: SeriesAlong,
    on_sheet: &impl Fn(&FileCells) -> Option<(String, CellRange)>,
) -> Option<Strip> {
    let (_, range) = chart
        .series
        .iter()
        .find_map(|series| on_sheet(&series.across))?;
    let (line, last) = along.split(range.last());
    let (_, first) = along.split(range.first());
    Some(Strip { line, first, last })
}

/// `object` of the sheet `on` as the book holds it, showing `body`.
pub(super) fn object_of(object: &Floating, on: &Sheet, body: BookBody) -> BookObject {
    let (corner, tie) = match object.anchor {
        Anchor::Corner { from, .. } => (from, Tie::Moves),
        Anchor::Between { from, tie, .. } => (from, tie),
        Anchor::Page { at, .. } => (on.corner_at(at), Tie::Stays),
    };
    BookObject {
        corner,
        size: on.size_of(&object.anchor),
        tie,
        description: object.description.clone(),
        body,
    }
}

/// `chart` as the book holds it. `None` for one that reads no cell of
/// `workbook`.
pub(super) fn chart_of(chart: &FileChart, workbook: &Workbook) -> Option<(BookChart, Fit)> {
    let (block, series, fit) = block_of(chart, workbook)?;
    let places = match chart.across {
        FileAcross::Dates => Some(FileAcross::Dates),
        // Trame would space days at their intervals, and this axis does not.
        FileAcross::Labels if labels_are_days(&block, &series, workbook) => {
            Some(FileAcross::Labels)
        }
        FileAcross::Labels | FileAcross::Numbers => None,
    };
    let chart = BookChart {
        block: Some(block),
        series,
        choices: ambre_chart::ChartChoices {
            look: chart.look.clone(),
            formats: chart.formats.clone(),
            places,
        },
        solid: chart.solid,
    };
    Some((chart, fit))
}

/// Whether the first label of `block` is a day.
fn labels_are_days(block: &ChartBlock, series: &[BookSeries], workbook: &Workbook) -> bool {
    if block.labels == BlockEnd::Values {
        return false;
    }
    let day = || {
        let (_, along) = block.along.split(series.first()?.first);
        let (line, _) = block.along.split(block.range.first());
        let sheet = workbook
            .sheets
            .iter()
            .find(|s| s.name.as_str() == block.sheet)?;
        let cell = cell_at(sheet, block.along.cell(line, along)?)?;
        let style = workbook.styles.get(cell.style.slot().to_index()?)?;
        Some(matches!(
            style.format,
            NumberFormat::Date | NumberFormat::Custom(_)
        ))
    };
    day().unwrap_or(false)
}

/// `object` of the sheet `on`, as the writer takes it, drawn by `kind`.
pub(super) fn floating_of(object: &BookObject, on: &Sheet, kind: FloatingKind) -> Floating {
    let at = on.place_of(object.corner);
    let from = on.corner_at(at);
    let size = object.size;
    let anchor = match object.tie {
        Tie::Moves => Anchor::Corner { from, size },
        Tie::MovesAndSizes => Anchor::Between {
            from,
            to: on.corner_at(ambre_core::Point::new(
                at.x + size.width,
                at.y + size.height,
            )),
            tie: Tie::MovesAndSizes,
        },
        Tie::Stays => Anchor::Page { at, size },
    };
    Floating {
        anchor,
        description: object.description.clone(),
        kind,
    }
}

/// `chart` as a file holds it. `source` is the sheet its block names.
pub(super) fn file_chart(chart: &BookChart, source: Option<&Sheet>) -> FileChart {
    let block = chart.block.as_ref().zip(source);
    let series = chart.series.iter().filter_map(|series| {
        let (block, sheet) = block?;
        file_series(block, sheet, series.first, series.look)
    });
    FileChart {
        look: chart.choices.look.clone(),
        across: chart.choices.places.unwrap_or_default(),
        formats: chart.choices.formats.clone(),
        solid: chart.solid,
        series: series.collect(),
    }
}

/// The series of `block` whose first value is `first`.
fn file_series(
    block: &ChartBlock,
    sheet: &Sheet,
    first: CellRef,
    look: SeriesLook,
) -> Option<FileSeries> {
    let along = block.along;
    let (line, start) = along.split(first);
    let (labels, head) = along.split(block.range.first());
    let (_, stop) = along.split(block.range.last());
    let cells = |line, from, to| -> Option<FileCells> {
        let range = CellRange::spanning(along.cell(line, from)?, along.cell(line, to)?);
        let copied = (from..=to)
            .take(COPIED_MAX)
            .map(|at| copy_of(along.cell(line, at).and_then(|at| cell_at(sheet, at))));
        Some(FileCells {
            range: Some(citation(sheet, range)),
            cells: copied.collect(),
        })
    };
    Some(FileSeries {
        name: match block.names {
            BlockEnd::Names => cells(line, head, head)?,
            BlockEnd::Values => FileCells::default(),
        },
        across: match block.labels {
            BlockEnd::Names => cells(labels, start, stop)?,
            BlockEnd::Values => FileCells::default(),
        },
        values: cells(line, start, stop)?,
        look,
    })
}

/// `range` of `sheet` as Excel cites it, every corner anchored.
fn citation(sheet: &Sheet, range: CellRange) -> Validated<CitedRange> {
    let corner = |at: CellRef| {
        let cell = at.to_string();
        let split = cell.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        let (col, row) = cell.split_at(split);
        format!("${col}${row}")
    };
    let name = sheet.name.as_str().replace('\'', "''");
    let first = corner(range.first());
    Validated::new(if range.is_single() {
        format!("'{name}'!{first}")
    } else {
        format!("'{name}'!{first}:{}", corner(range.last()))
    })
}

/// The cell `at` of a sheet, whose cells stand in order.
fn cell_at(sheet: &Sheet, at: CellRef) -> Option<&Cell> {
    let place = sheet.cells.binary_search_by_key(&at, |cell| cell.at).ok()?;
    sheet.cells.get(place)
}

/// The value a chart keeps of `cell`.
fn copy_of(cell: Option<&Cell>) -> FileCell {
    let value = match cell.map(|cell| &cell.content) {
        Some(Content::Value(value)) => value,
        Some(Content::Formula { cached, .. } | Content::TrameFormula { cached, .. }) => cached,
        None => return FileCell::Empty,
    };
    match value {
        Value::Number(number) => Bounded::new(*number).map_or(FileCell::Empty, FileCell::Number),
        Value::Text(text) => FileCell::Text(Validated::new(text.clone())),
        _ => FileCell::Empty,
    }
}

#[cfg(test)]
#[path = "block_tests.rs"]
mod tests;

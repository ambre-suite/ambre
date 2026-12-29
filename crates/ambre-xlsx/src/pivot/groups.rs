//! What the source of a written table holds: its titles, the labels of each
//! field and the groups of its rows. A program that opens the file works the
//! table out again. It asks for the list all the same.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use ambre_core::index::{Axis, Len, Pos};

use super::model::{
    FilePivot, LabelOrder, PivotCol, PivotField, PivotLabel, PivotPart, PivotTotals,
};
use crate::cellref::{CellRange, CellRef, Col, Row};
use crate::model::{Content, NumberFormat, StyleId, Value, Workbook};

/// The cells a table reads, by place.
pub(crate) struct SourceCells<'a> {
    range: CellRange,
    cells: HashMap<CellRef, (&'a Value, StyleId)>,
    workbook: &'a Workbook,
}

impl<'a> SourceCells<'a> {
    /// The source of `pivot`, `None` when its sheet is not in `workbook`.
    fn of(workbook: &'a Workbook, pivot: &FilePivot) -> Option<Self> {
        let range = pivot.source.counted;
        let mut sheets = workbook.sheets.iter();
        let sheet = sheets.find(|sheet| sheet.name.as_str() == pivot.source.sheet)?;
        let inside = |at: CellRef| {
            (range.first().row..=range.last().row).contains(&at.row)
                && (range.first().col..=range.last().col).contains(&at.col)
        };
        let cells = sheet
            .cells
            .iter()
            .filter(|cell| inside(cell.at))
            .map(|cell| {
                let value = match &cell.content {
                    Content::Value(value) => value,
                    Content::Formula { cached, .. } | Content::TrameFormula { cached, .. } => {
                        cached
                    }
                };
                (cell.at, (value, cell.style))
            })
            .collect();
        Some(Self {
            range,
            cells,
            workbook,
        })
    }

    fn at(&self, row: Pos<Row>, column: Pos<PivotCol>) -> Option<(&'a Value, StyleId)> {
        let col = self.range.first().col + Len::<Col>::new(column.get());
        self.cells.get(&CellRef { row, col }).copied()
    }

    fn label(&self, row: Pos<Row>, column: Pos<PivotCol>) -> PivotLabel {
        match self.at(row, column) {
            None | Some((Value::Empty, _)) => PivotLabel::Empty,
            Some((Value::Text(text), _)) if text.is_empty() => PivotLabel::Empty,
            Some((Value::Text(text), _)) => PivotLabel::Text(text.clone()),
            Some((Value::Number(n), _)) => PivotLabel::Number(*n),
            Some((Value::Boolean(b), _)) => PivotLabel::Boolean(*b),
            Some((Value::Error(error), _)) => PivotLabel::Error(error.code().to_owned()),
        }
    }

    /// The titles, one for each column of the source. `None` when a column has
    /// none, or when two share one: no other program takes such a source.
    fn titles(&self) -> Option<Vec<String>> {
        let columns = self.range.last().col.len_from(self.range.first().col).get() + 1;
        let mut held = BTreeSet::new();
        (0..columns)
            .map(|column| {
                let title = match self.label(self.range.first().row, Pos::new(column)) {
                    PivotLabel::Text(text) if !text.trim().is_empty() => text,
                    PivotLabel::Number(n) => n.to_string(),
                    _ => return None,
                };
                held.insert(title.to_lowercase()).then_some(title)
            })
            .collect()
    }

    /// The rows under the titles.
    fn rows(&self) -> impl Iterator<Item = Pos<Row>> + use<> {
        let (first, last) = (self.range.first().row, self.range.last().row);
        (first.get() + 1..=last.get()).map(Pos::new)
    }

    /// Whether a cell of `column` shows a date. A file spells a date apart
    /// from a number, so a label of one names no cell of the other.
    fn holds_dates(&self, column: Pos<PivotCol>) -> bool {
        self.rows().any(|row| {
            let style = self.at(row, column).map(|(_, style)| style.slot());
            let style = style.and_then(|slot| self.workbook.styles.get(slot.to_usize()));
            style.is_some_and(|style| {
                matches!(
                    style.format,
                    NumberFormat::Date | NumberFormat::Time | NumberFormat::Custom(_)
                )
            })
        })
    }
}

/// The labels of one column of the source, as the table lists them.
pub(crate) struct Labels {
    pub(crate) column: Pos<PivotCol>,
    pub(crate) order: LabelOrder,
    /// Each label once, in the order the table shows them.
    pub(crate) list: Vec<Labelled>,
}

/// One label, and whether its rows count.
pub(crate) struct Labelled {
    pub(crate) label: PivotLabel,
    pub(crate) kept: Kept,
}

/// Whether the rows of a label count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kept {
    Yes,
    LeftOut,
}

/// The labels of one column, counted from the first one the table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum LabelAt {}

impl Axis for LabelAt {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("XlsxPivotLabelAt");
}

/// The places of the labels of one line of a table, the outer field first.
pub(crate) type Line = Vec<Pos<LabelAt>>;

/// A table another program lays out as Ambre does.
pub(crate) struct Groups {
    pub(crate) titles: Vec<String>,
    /// The columns that group or filter the rows.
    pub(crate) labels: Vec<Labels>,
    /// The inner groups of the rows and of the columns, in order.
    pub(crate) down: Vec<Line>,
    pub(crate) across: Vec<Line>,
}

impl Groups {
    /// The groups of `pivot`. `None` for a table that Excel would lay out
    /// another way: a cell that reads a figure by its place would then read
    /// another one. The figures of such a table leave alone.
    pub(crate) fn of(
        workbook: &Workbook,
        on: &[crate::model::Cell],
        pivot: &FilePivot,
    ) -> Option<Self> {
        let source = SourceCells::of(workbook, pivot)?;
        let titles = source.titles()?;
        let fields = || pivot.rows.iter().chain(&pivot.across);
        let whole = fields().all(|field| field.part == PivotPart::Whole);
        // Two figures under a field of the columns take one line more there.
        let one_header = pivot.across.is_empty() || pivot.values.len() == 1;
        if pivot.rows.is_empty() || pivot.values.is_empty() || !whole || !one_header {
            return None;
        }
        let mut names: BTreeSet<String> = titles.iter().map(|title| title.to_lowercase()).collect();
        let mut named = pivot.values.iter().map(|value| value.title.to_lowercase());
        if !named.all(|name| !name.is_empty() && names.insert(name)) {
            return None;
        }
        let mut columns: Vec<(Pos<PivotCol>, LabelOrder)> =
            fields().map(|field| (field.column, field.order)).collect();
        for (column, label) in &pivot.left_out {
            if matches!(label, PivotLabel::Error(_)) || source.holds_dates(*column) {
                return None;
            }
            if columns.iter().all(|(held, _)| held != column) {
                columns.push((*column, LabelOrder::Ascending));
            }
        }
        if !has_room(
            on,
            pivot,
            columns.len() - pivot.rows.len() - pivot.across.len(),
        ) {
            return None;
        }
        let labels: Vec<Labels> = columns
            .into_iter()
            .map(|(column, order)| labels_of(&source, pivot, column, order))
            .collect();
        let lines = |fields: &[PivotField]| lines_of(&source, &labels, fields);
        let groups = Self {
            titles,
            down: lines(&pivot.rows),
            across: lines(&pivot.across),
            labels,
        };
        groups.stands_over(pivot).then_some(groups)
    }

    /// Whether the table covers the cells `pivot` shows. A stopped one shows
    /// its error alone.
    fn stands_over(&self, pivot: &FilePivot) -> bool {
        let totals = usize::from(pivot.totals == PivotTotals::Shown);
        let down: usize = steps(&self.down).map(|(_, own)| own.len()).sum();
        let across = if pivot.across.is_empty() {
            pivot.values.len()
        } else {
            self.across.len() + totals
        };
        let (first, last) = (pivot.shown.first(), pivot.shown.last());
        let held = |len: u32| len as usize + 1;
        held(last.row.len_from(first.row).get()) == pivot.across.len() + 1 + down + totals
            && held(last.col.len_from(first.col).get()) == pivot.rows.len() + across
    }

    /// The labels of `column`.
    pub(crate) fn of_column(&self, column: Pos<PivotCol>) -> Option<&Labels> {
        self.labels.iter().find(|labels| labels.column == column)
    }
}

/// Each of `lines` in two parts: the labels it shares with the one before, then
/// its own.
pub(crate) fn steps(lines: &[Line]) -> impl Iterator<Item = (&[Pos<LabelAt>], &[Pos<LabelAt>])> {
    lines.iter().enumerate().map(|(at, line)| {
        let before = at.checked_sub(1).and_then(|at| lines.get(at));
        let same = before.map_or(0, |before| {
            before.iter().zip(line).take_while(|(a, b)| a == b).count()
        });
        line.split_at(same)
    })
}

/// Whether `filters` lines and a blank one fit over the table with no cell of
/// `on` in their way. Another program shows there the filters of the columns
/// that group nothing.
fn has_room(on: &[crate::model::Cell], pivot: &FilePivot, filters: usize) -> bool {
    if filters == 0 {
        return true;
    }
    let corner = pivot.shown.first();
    let Some(top) = corner.row.to_usize().checked_sub(filters + 1) else {
        return false;
    };
    !on.iter().any(|cell| {
        (top..corner.row.to_usize()).contains(&cell.at.row.to_usize())
            && (corner.col..=corner.col.next()).contains(&cell.at.col)
    })
}

fn labels_of(
    source: &SourceCells<'_>,
    pivot: &FilePivot,
    column: Pos<PivotCol>,
    order: LabelOrder,
) -> Labels {
    let mut list: Vec<PivotLabel> = Vec::new();
    let mut held = BTreeSet::new();
    for row in source.rows() {
        let label = source.label(row, column);
        if held.insert(key(&label)) {
            list.push(label);
        }
    }
    list.sort_by(|a, b| compare(a, b, order));
    let is_out = |label: &PivotLabel| {
        let mut out = pivot.left_out.iter().filter(|(of, _)| *of == column);
        out.any(|(_, out)| key(out) == key(label))
    };
    Labels {
        column,
        order,
        list: list
            .into_iter()
            .map(|label| Labelled {
                kept: if is_out(&label) {
                    Kept::LeftOut
                } else {
                    Kept::Yes
                },
                label,
            })
            .collect(),
    }
}

/// The groups of `fields` that hold a row that counts, in order.
fn lines_of(source: &SourceCells<'_>, labels: &[Labels], fields: &[PivotField]) -> Vec<Line> {
    if fields.is_empty() {
        return Vec::new();
    }
    let places: Vec<HashMap<String, Pos<LabelAt>>> = labels
        .iter()
        .map(|labels| {
            let list = labels.list.iter().enumerate();
            list.filter(|(_, one)| one.kept == Kept::Yes)
                .map(|(at, one)| (key(&one.label), Pos::from_usize(at)))
                .collect()
        })
        .collect();
    let mut lines = BTreeSet::new();
    for row in source.rows() {
        // One place for each column. A row with none in one of them is out.
        let held: Option<Line> = labels
            .iter()
            .zip(&places)
            .map(|(labels, places)| places.get(&key(&source.label(row, labels.column))).copied())
            .collect();
        let Some(held) = held else {
            continue;
        };
        let place = |field: &PivotField| {
            let at = labels.iter().position(|one| one.column == field.column)?;
            held.get(at).copied()
        };
        if let Some(line) = fields.iter().map(place).collect::<Option<Line>>() {
            lines.insert(line);
        }
    }
    lines.into_iter().collect()
}

/// What two cells of one group share.
fn key(label: &PivotLabel) -> String {
    match label {
        PivotLabel::Number(n) => format!("n{n:.14e}"),
        PivotLabel::Text(text) => format!("t{}", text.to_lowercase()),
        PivotLabel::Boolean(b) => format!("b{b}"),
        PivotLabel::Error(error) => format!("e{error}"),
        PivotLabel::Empty => String::new(),
    }
}

/// The empty label comes last in both orders.
pub(super) fn compare(a: &PivotLabel, b: &PivotLabel, order: LabelOrder) -> Ordering {
    let kind = |label: &PivotLabel| match label {
        PivotLabel::Number(_) => 0,
        PivotLabel::Text(_) => 1,
        PivotLabel::Boolean(_) => 2,
        PivotLabel::Error(_) => 3,
        PivotLabel::Empty => 4,
    };
    let last = |label: &PivotLabel| *label == PivotLabel::Empty;
    let up = match (a, b) {
        (PivotLabel::Number(a), PivotLabel::Number(b)) => a.total_cmp(b),
        _ => kind(a).cmp(&kind(b)).then_with(|| key(a).cmp(&key(b))),
    };
    last(a).cmp(&last(b)).then(match order {
        LabelOrder::Ascending => up,
        LabelOrder::Descending => up.reverse(),
    })
}

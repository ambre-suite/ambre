//! The table a pass gives. It holds the groups and their totals, and works
//! out a cell when a reader asks for it. So a table of many columns costs what
//! its source holds, never what it covers.

use ambre_core::index::{Axis, IdxVec, Len, Pos};

use super::label::Label;
use super::pass::{Area, Group, Totals as GroupTotals};
use super::settings::{
    Field, FieldArea, Figure, Measure, Measured, Part, Settings, Share, SourceCol, SourceRow,
    Totals,
};
use super::total::share;
use crate::logic::formula::types::CellValue;

/// The rows of a pivot table, counted from its corner.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum TableRow {}

impl Axis for TableRow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TableRow");
}

/// The columns of a pivot table, counted from its corner.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum TableCol {}

impl Axis for TableCol {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TableCol");
}

/// The cells a figure could not count: they hold no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) struct LeftOut {
    /// The first of them, row by row.
    pub(in crate::logic) row: Pos<SourceRow>,
    pub(in crate::logic) column: Pos<SourceCol>,
    /// How many there are past it.
    pub(in crate::logic) more: Len<SourceRow>,
}

/// What one cell of the table holds. The words come later, in the language of
/// each reader.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::logic) enum PivotCell {
    Blank,
    /// The title of a column of the source, over its labels.
    Title {
        column: Pos<SourceCol>,
        part: Part,
    },
    /// The title of a figure.
    Figure(Measure),
    Label {
        label: Label,
        column: Pos<SourceCol>,
        part: Part,
    },
    /// The word over or beside a total.
    Total,
    Value {
        value: CellShown,
        measure: Measure,
    },
}

/// A figure, compared as its cell shows it.
#[derive(Debug, Clone)]
pub(in crate::logic) struct CellShown(CellValue);

impl CellShown {
    pub(in crate::logic) const fn get(&self) -> &CellValue {
        &self.0
    }
}

impl PartialEq for CellShown {
    fn eq(&self, other: &Self) -> bool {
        self.0.is_same(&other.0)
    }
}

/// How a cell of the table looks under the styles of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum Look {
    Body,
    /// The line of a group with others inside it, or the column of a total.
    Strong,
    Header,
    /// The line of the total.
    Total,
}

/// One line under the headers.
#[derive(Debug, Clone, Copy)]
struct Line {
    group: Pos<Group>,
    /// The field that names it, `None` for the line of the total.
    depth: Option<Pos<FieldArea>>,
}

/// One column of figures, before each measure splits it.
#[derive(Debug)]
struct Column {
    group: Pos<Group>,
    /// The labels over it, the outer first. Empty for the total.
    labels: IdxVec<FieldArea, Label>,
}

/// A pivot table, worked out.
#[derive(Debug)]
pub(in crate::logic) struct PivotTable {
    settings: Settings,
    rows: Area,
    totals: GroupTotals,
    lines: IdxVec<TableRow, Line>,
    columns: Vec<Column>,
    left_out: Option<LeftOut>,
}

impl PivotTable {
    pub(super) fn new(
        settings: Settings,
        rows: Area,
        columns: Area,
        totals: GroupTotals,
        left_out: Option<LeftOut>,
    ) -> Self {
        let shown = settings.totals == Totals::Shown;
        let mut lines = IdxVec::new();
        walk(&rows, |group, depth| {
            lines.push(Line {
                group,
                depth: Some(depth),
            });
        });
        let has_total = if settings.rows.is_empty() {
            !settings.measures.is_empty()
        } else {
            shown
        };
        if has_total {
            lines.push(Line {
                group: Area::ALL,
                depth: None,
            });
        }
        let all = Column {
            group: Area::ALL,
            labels: IdxVec::new(),
        };
        let columns = if settings.columns.is_empty() {
            vec![all]
        } else {
            let mut inner = inner_columns(&columns);
            inner.extend(shown.then_some(all));
            inner
        };
        Self {
            settings,
            rows,
            totals,
            lines,
            columns,
            left_out,
        }
    }

    /// The cells it left out of its figures, for the panel to name.
    pub(in crate::logic) const fn left_out(&self) -> Option<LeftOut> {
        self.left_out
    }

    /// The rows it covers. A table with no setting covers none.
    pub(in crate::logic) fn height(&self) -> Len<TableRow> {
        if self.settings.is_empty() {
            return Len::ZERO;
        }
        self.headers() + self.lines.len()
    }

    /// The columns it covers.
    pub(in crate::logic) fn width(&self) -> Len<TableCol> {
        if self.settings.is_empty() {
            return Len::ZERO;
        }
        let figures = self.columns.len().saturating_mul(self.split());
        // The titles of the columns stand side by side over the figures.
        let titles = match self.named_once() {
            Some(_) => self.settings.columns.as_slice().len(),
            None => 0,
        };
        self.leads() + Len::of(figures.max(titles))
    }

    /// The figure the corner names, for a table of one figure under a field of
    /// the columns. Its name over each column would say one thing many times.
    fn named_once(&self) -> Option<Measure> {
        match self.settings.measures.as_slice() {
            [measure] if !self.settings.columns.is_empty() => Some(*measure),
            _ => None,
        }
    }

    /// The rows of titles: one for each field of the columns, and one more.
    /// That one names several figures under the labels, and one figure over
    /// them, so the first line of figures never moves.
    fn headers(&self) -> Len<TableRow> {
        Len::of(self.settings.columns.as_slice().len() + 1)
    }

    /// The lines over the inner labels of the columns that name no column: the
    /// one of the corner, and the outer labels. Only for a table whose corner
    /// names its one figure, as no other line then stands over the figures.
    pub(in crate::logic) fn over_labels(&self) -> Len<TableRow> {
        match self.named_once() {
            Some(_) => Len::of(self.settings.columns.as_slice().len()),
            None => Len::ZERO,
        }
    }

    /// The columns of labels, one for each field of the rows.
    fn leads(&self) -> Len<TableCol> {
        Len::of(self.settings.rows.as_slice().len().max(1))
    }

    /// The columns each group of columns takes, one for each figure.
    fn split(&self) -> usize {
        self.settings.measures.as_slice().len().max(1)
    }

    /// How the cell at `row`, `column` looks.
    pub(in crate::logic) fn look(&self, row: Pos<TableRow>, column: Pos<TableCol>) -> Look {
        let Some(line) = self.line(row) else {
            return Look::Header;
        };
        let over_others = line.depth != self.settings.rows.len().last();
        let in_total_column = !self.settings.columns.is_empty()
            && self
                .figure_at(column)
                .is_some_and(|(of, _)| of.labels.is_empty());
        match line.depth {
            None => Look::Total,
            Some(_) if over_others || in_total_column => Look::Strong,
            Some(_) => Look::Body,
        }
    }

    /// What the cell at `row`, `column` holds. Outside the table, nothing.
    pub(in crate::logic) fn cell(&self, row: Pos<TableRow>, column: Pos<TableCol>) -> PivotCell {
        if row.len_from(Pos::ZERO) >= self.height() || column.len_from(Pos::ZERO) >= self.width() {
            return PivotCell::Blank;
        }
        match self.line(row) {
            None => self.header(row, column),
            Some(line) if column < self.leads().as_end() => self.lead(line, column),
            Some(line) => self.figure(line, column),
        }
    }

    /// The line at `row`, `None` for a row of titles.
    fn line(&self, row: Pos<TableRow>) -> Option<Line> {
        self.lines.get(row.checked_sub(self.headers())?).copied()
    }

    /// The group of columns at `column` and the figure in it. `None` over the
    /// labels of the rows.
    fn figure_at(&self, column: Pos<TableCol>) -> Option<(&Column, Pos<Measured>)> {
        let at = column.checked_sub(self.leads())?.to_index()?;
        let of = self.columns.get(at / self.split())?;
        Some((of, Pos::from_usize(at % self.split())))
    }

    /// The titles of a table whose corner names its one figure. As in Excel,
    /// the titles of the columns stand beside the corner, over the labels.
    fn header_named_once(
        &self,
        measure: Measure,
        row: Pos<TableRow>,
        column: Pos<TableCol>,
    ) -> PivotCell {
        let Some(row) = row.checked_sub(Len::<TableRow>::ONE) else {
            return match column.checked_sub(self.leads()) {
                Some(over) => self.settings.columns.get(over.over_field()).map(title),
                None => (column == Pos::ZERO).then_some(PivotCell::Figure(measure)),
            }
            .unwrap_or(PivotCell::Blank);
        };
        let fields = &self.settings.columns;
        if column < self.leads().as_end() {
            let last = Some(row.over_field()) == fields.len().last();
            let field = self.settings.rows.get(column.over_field());
            return field.filter(|_| last).map_or(PivotCell::Blank, title);
        }
        match (fields.get(row.over_field()), self.figure_at(column)) {
            (Some(field), Some((of, _))) => label_over(field, of, row),
            _ => PivotCell::Blank,
        }
    }

    fn header(&self, row: Pos<TableRow>, column: Pos<TableCol>) -> PivotCell {
        if let Some(measure) = self.named_once() {
            return self.header_named_once(measure, row, column);
        }
        let across = self.settings.columns.get(row.over_field());
        match (across, self.figure_at(column)) {
            // The first cell of the row names the field of the columns.
            (Some(field), None) if column == Pos::ZERO => title(field),
            (Some(_), None) => PivotCell::Blank,
            (Some(field), Some((of, Pos::ZERO))) => label_over(field, of, row),
            (Some(_), Some(_)) => PivotCell::Blank,
            (None, None) => self
                .settings
                .rows
                .get(column.over_field())
                .map_or(PivotCell::Blank, title),
            (None, Some((_, measure))) => self
                .settings
                .measures
                .get(measure)
                .map_or(PivotCell::Blank, |measure| PivotCell::Figure(*measure)),
        }
    }

    /// The label of `line`, in the column of its field.
    fn lead(&self, line: Line, column: Pos<TableCol>) -> PivotCell {
        let Some(depth) = line.depth else {
            return if column == Pos::ZERO {
                PivotCell::Total
            } else {
                PivotCell::Blank
            };
        };
        if column.over_field() != depth {
            return PivotCell::Blank;
        }
        label_of(&self.rows, line.group, depth).map_or(PivotCell::Blank, |(label, field)| {
            PivotCell::Label {
                label: label.clone(),
                column: field.column,
                part: field.part,
            }
        })
    }

    fn figure(&self, line: Line, column: Pos<TableCol>) -> PivotCell {
        let outer = line.depth.is_some() && line.depth != self.settings.rows.len().last();
        if outer && self.settings.totals == Totals::Hidden {
            return PivotCell::Blank;
        }
        self.figure_at(column)
            .and_then(|(of, at)| {
                let measure = self.settings.measures.get(at)?;
                let whole = |group| self.value(group, at, measure.figure);
                let value = whole((line.group, of.group))?;
                let value = match measure.share {
                    Share::Off => value,
                    Share::OfTotal => share(value, whole((Area::ALL, Area::ALL)))?,
                };
                Some(PivotCell::Value {
                    value: CellShown(value),
                    measure: *measure,
                })
            })
            .unwrap_or(PivotCell::Blank)
    }

    fn value(
        &self,
        groups: (Pos<Group>, Pos<Group>),
        at: Pos<Measured>,
        figure: Figure,
    ) -> Option<CellValue> {
        self.totals.get(&groups)?.get(at)?.figure(figure)
    }
}

/// The title of the column `field` reads.
const fn title(field: &Field) -> PivotCell {
    PivotCell::Title {
        column: field.column,
        part: field.part,
    }
}

/// What stands over `of` on the line `row` of the labels of `field`. The first
/// line names a total.
fn label_over(field: &Field, of: &Column, row: Pos<TableRow>) -> PivotCell {
    match of.labels.get(row.over_field()) {
        Some(label) => PivotCell::Label {
            label: label.clone(),
            column: field.column,
            part: field.part,
        },
        None if row == Pos::ZERO => PivotCell::Total,
        None => PivotCell::Blank,
    }
}

/// A row of titles or a column of labels names one field.
trait OverField {
    fn over_field(&self) -> Pos<FieldArea>;
}

impl OverField for Pos<TableRow> {
    fn over_field(&self) -> Pos<FieldArea> {
        Pos::from_usize(self.to_usize())
    }
}

impl OverField for Pos<TableCol> {
    fn over_field(&self) -> Pos<FieldArea> {
        Pos::from_usize(self.to_usize())
    }
}

/// The label of `group`, whose field stands at `depth`, and what it reads of
/// its column.
fn label_of(area: &Area, group: Pos<Group>, depth: Pos<FieldArea>) -> Option<(&Label, Field)> {
    let field = area.fields.get(depth)?;
    let label = field.labels.get(area.nodes.get(group)?.label?)?;
    Some((label, field.field))
}

/// Walk the groups of `area` from the outer to the inner, each before the
/// ones inside it.
fn walk(area: &Area, mut each: impl FnMut(Pos<Group>, Pos<FieldArea>)) {
    let inner = |group: Pos<Group>, depth: Pos<FieldArea>| {
        area.nodes
            .get(group)
            .into_iter()
            .flat_map(move |node| node.inner.iter().rev().map(move |inner| (*inner, depth)))
    };
    let mut left: Vec<(Pos<Group>, Pos<FieldArea>)> = inner(Area::ALL, Pos::ZERO).collect();
    while let Some((group, depth)) = left.pop() {
        each(group, depth);
        left.extend(inner(group, depth.next()));
    }
}

/// The inner groups of the columns, each with the labels over it.
fn inner_columns(area: &Area) -> Vec<Column> {
    let last = area.fields.len().last();
    let mut over: Vec<Label> = Vec::new();
    let mut columns = Vec::new();
    walk(area, |group, depth| {
        let Some((label, _)) = label_of(area, group, depth) else {
            return;
        };
        over.truncate(depth.to_usize());
        over.push(label.clone());
        if Some(depth) == last {
            columns.push(Column {
                group,
                labels: over.clone().into(),
            });
        }
    });
    columns
}

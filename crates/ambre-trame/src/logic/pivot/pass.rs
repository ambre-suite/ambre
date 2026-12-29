//! The walk over the source of a pivot table, a few rows at a time.
//!
//! A pass reads each row once. The row falls in one group of rows and one
//! group of columns. Its cells feed the figures of the two, and of every group
//! around them. The caller gives the rows of each step, so a long
//! source never holds a keystroke.

use std::borrow::Cow;

use ambre_core::index::{Axis, IdxVec, Len, Pos, Span};

use super::label::{Label, LabelKey, Rank, filter_key};
use super::settings::{
    Field, FieldArea, Figure, Measure, Measured, Settings, SourceCol, SourceRow,
};
use super::table::{LeftOut, PivotTable};
use super::total::{Total, is_empty};
use crate::logic::formula::types::CellValue;
use crate::logic::hash::HashMap;

/// The cells a pivot table reads.
pub(in crate::logic) trait Source {
    /// The rows under the titles.
    fn rows(&self) -> Len<SourceRow>;
    /// Whether a cell of the row is filled, in any column of the source. A
    /// row with none is no row of it.
    fn is_filled(&self, row: Pos<SourceRow>) -> bool;
    /// The value of a cell, `None` for an empty one.
    fn value(&self, row: Pos<SourceRow>, column: Pos<SourceCol>) -> Option<Cow<'_, CellValue>>;
}

/// Whether a step reached the end of the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum Progress {
    More,
    Done,
}

/// The distinct labels of one field, in the order the rows name them.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Named {}

impl Axis for Named {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Named");
}

/// The groups of one area, the one around them all first.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Group {}

impl Axis for Group {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Group");
}

/// One field and the labels it met.
#[derive(Debug)]
pub(super) struct FieldLabels {
    pub(super) field: Field,
    known: HashMap<LabelKey, Pos<Named>>,
    pub(super) labels: IdxVec<Named, Label>,
}

/// One group: the label it adds to the group around it.
#[derive(Debug, Default)]
pub(super) struct Node {
    /// The label, in the labels of the field of its depth. `None` for the
    /// group around them all.
    pub(super) label: Option<Pos<Named>>,
    pub(super) inner: Vec<Pos<Group>>,
}

/// The groups the fields of one area make.
#[derive(Debug)]
pub(super) struct Area {
    pub(super) fields: IdxVec<FieldArea, FieldLabels>,
    pub(super) nodes: IdxVec<Group, Node>,
    known: HashMap<(Pos<Group>, Pos<Named>), Pos<Group>>,
}

impl Area {
    /// The group around them all.
    pub(super) const ALL: Pos<Group> = Pos::ZERO;

    fn new(fields: &IdxVec<FieldArea, Field>) -> Self {
        Self {
            fields: fields
                .iter()
                .map(|field| FieldLabels {
                    field: *field,
                    known: HashMap::default(),
                    labels: IdxVec::new(),
                })
                .collect(),
            nodes: vec![Node::default()].into(),
            known: HashMap::default(),
        }
    }

    /// The groups of `row`, from the one around them all to the inner one.
    fn path(&mut self, source: &impl Source, row: Pos<SourceRow>, path: &mut Vec<Pos<Group>>) {
        path.clear();
        path.push(Self::ALL);
        let mut around = Self::ALL;
        for field in self.fields.iter_mut() {
            let label = Label::of(
                source.value(row, field.field.column).as_deref(),
                field.field.part,
            );
            let named = *field
                .known
                .entry(label.key())
                .or_insert_with(|| field.labels.push(label));
            around = *self.known.entry((around, named)).or_insert_with(|| {
                let group = self.nodes.push(Node {
                    label: Some(named),
                    inner: Vec::new(),
                });
                if let Some(node) = self.nodes.get_mut(around) {
                    node.inner.push(group);
                }
                group
            });
            path.push(around);
        }
    }

    /// Put the groups in the order of their labels.
    fn sort(&mut self) {
        let mut rows = vec![(Self::ALL, Pos::<FieldArea>::ZERO)];
        let places: IdxVec<FieldArea, IdxVec<Named, Pos<Named>>> =
            self.fields.iter().map(FieldLabels::places).collect();
        while let Some((group, depth)) = rows.pop() {
            let (Some(places), Some(node)) = (places.get(depth), self.nodes.get(group)) else {
                continue;
            };
            let mut inner = node.inner.clone();
            inner.sort_by_key(|inner| {
                self.nodes
                    .get(*inner)
                    .and_then(|node| node.label)
                    .and_then(|label| places.get(label))
            });
            rows.extend(inner.iter().map(|group| (*group, depth.next())));
            if let Some(node) = self.nodes.get_mut(group) {
                node.inner = inner;
            }
        }
    }
}

impl FieldLabels {
    /// The place of each label among the sorted ones.
    fn places(&self) -> IdxVec<Named, Pos<Named>> {
        let ranks: IdxVec<Named, Rank> = self.labels.iter().map(Rank::of).collect();
        let mut sorted: Vec<(Pos<Named>, &Rank)> = ranks.iter_enumerated().collect();
        sorted.sort_by(|(_, a), (_, b)| a.cmp(b, self.field.order));
        let mut places: IdxVec<Named, Pos<Named>> =
            ranks.positions().into_iter().map(|_| Pos::ZERO).collect();
        for (place, (label, _)) in sorted.into_iter().enumerate() {
            if let Some(slot) = places.get_mut(label) {
                *slot = Pos::from_usize(place);
            }
        }
        places
    }
}

/// The totals of each pair of groups that holds a row.
pub(super) type Totals = HashMap<(Pos<Group>, Pos<Group>), IdxVec<Measured, Total>>;

/// A pass over one source, from its first row to its last.
#[derive(Debug)]
pub(in crate::logic) struct Pass {
    settings: Settings,
    next: Pos<SourceRow>,
    rows: Area,
    columns: Area,
    totals: Totals,
    left_out: Option<LeftOut>,
}

impl Pass {
    pub(in crate::logic) fn new(settings: Settings) -> Self {
        Self {
            next: Pos::ZERO,
            rows: Area::new(&settings.rows),
            columns: Area::new(&settings.columns),
            totals: Totals::default(),
            left_out: None,
            settings,
        }
    }

    /// The first row the next step reads.
    pub(super) const fn next_row(&self) -> Pos<SourceRow> {
        self.next
    }

    /// Read `rows` rows more. The source must not change between two steps:
    /// a change starts a new pass.
    pub(in crate::logic) fn step(
        &mut self,
        source: &impl Source,
        rows: Len<SourceRow>,
    ) -> Progress {
        let end = source.rows().as_end();
        let last = (self.next + rows).min(end);
        let (mut across, mut down) = (Vec::new(), Vec::new());
        for row in Span::new(self.next, last) {
            if !source.is_filled(row) || !self.keeps(source, row) {
                continue;
            }
            self.rows.path(source, row, &mut down);
            self.columns.path(source, row, &mut across);
            // The figures show for the inner columns and for all of them. The
            // groups between the two have no column of their own.
            let inner = across.last().copied().unwrap_or(Area::ALL);
            for down in &down {
                self.feed(source, row, (*down, inner));
                if inner != Area::ALL {
                    self.feed(source, row, (*down, Area::ALL));
                }
            }
            self.note_left_out(source, row);
        }
        self.next = last;
        if last < end {
            Progress::More
        } else {
            Progress::Done
        }
    }

    /// The table, once a step answered [`Progress::Done`].
    pub(in crate::logic) fn finish(mut self) -> PivotTable {
        self.rows.sort();
        self.columns.sort();
        PivotTable::new(
            self.settings,
            self.rows,
            self.columns,
            self.totals,
            self.left_out,
        )
    }

    /// Whether no filter leaves `row` out.
    fn keeps(&self, source: &impl Source, row: Pos<SourceRow>) -> bool {
        self.settings.filters.iter().all(|filter| {
            filter.left_out.is_empty()
                || !filter
                    .left_out
                    .contains(&filter_key(source.value(row, filter.column).as_deref()))
        })
    }

    fn feed(&mut self, source: &impl Source, row: Pos<SourceRow>, at: (Pos<Group>, Pos<Group>)) {
        let measures = &self.settings.measures;
        let totals = self
            .totals
            .entry(at)
            .or_insert_with(|| measures.iter().map(|_| Total::default()).collect());
        for (measure, total) in measures.iter().zip(totals.iter_mut()) {
            if let Some(value) = source.value(row, measure.column) {
                total.feed(&value);
            }
        }
    }

    /// Note each cell of `row` that a figure asks a number of and that holds
    /// something else.
    fn note_left_out(&mut self, source: &impl Source, row: Pos<SourceRow>) {
        let measures = &self.settings.measures;
        let asks = |measure: &&Measure| measure.figure != Figure::Count;
        for (at, measure) in measures.iter().filter(asks).enumerate() {
            // Two figures of one column read one cell.
            let seen = measures
                .iter()
                .filter(asks)
                .take(at)
                .any(|before| before.column == measure.column);
            let other = source.value(row, measure.column).is_some_and(|value| {
                !is_empty(&value) && !matches!(*value, CellValue::Number(_) | CellValue::Error(_))
            });
            if other && !seen {
                self.left_out = Some(match self.left_out.take() {
                    None => LeftOut {
                        row,
                        column: measure.column,
                        more: Len::ZERO,
                    },
                    Some(first) => LeftOut {
                        more: first.more + Len::new(1),
                        ..first
                    },
                });
            }
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "pass_tests.rs"]
mod tests;

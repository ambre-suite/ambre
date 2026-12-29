//! What a pivot table is asked for: the columns that group the rows of the
//! source, the figures, and the labels left out.

use ambre_core::index::{Axis, IdxVec, Pos};

use crate::logic::hash::HashSet;
use crate::message::SortOrder;
pub(in crate::logic) use crate::message::{
    PivotFigure as Figure, PivotLabel as LabelKey, PivotPart as Part, PivotShare as Share,
    PivotTotals as Totals,
};

/// The columns of a source, counted from its first one.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum SourceCol {}

impl Axis for SourceCol {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SourceCol");
}

/// The rows of a source, counted from the one under its titles.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum SourceRow {}

impl Axis for SourceRow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SourceRow");
}

/// The fields of one area, the outer group first.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum FieldArea {}

impl Axis for FieldArea {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FieldArea");
}

/// The figures of a pivot table, the first one on the left.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum Measured {}

impl Axis for Measured {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Measured");
}

/// One column that groups the rows of the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) struct Field {
    pub(in crate::logic) column: Pos<SourceCol>,
    pub(in crate::logic) part: Part,
    pub(in crate::logic) order: SortOrder,
}

/// One figure of each group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) struct Measure {
    pub(in crate::logic) column: Pos<SourceCol>,
    pub(in crate::logic) figure: Figure,
    pub(in crate::logic) share: Share,
}

/// The labels a pivot table leaves out of one column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::logic) struct Filter {
    pub(in crate::logic) column: Pos<SourceCol>,
    pub(in crate::logic) left_out: HashSet<LabelKey>,
}

/// The settings of a pivot table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::logic) struct Settings {
    pub(in crate::logic) rows: IdxVec<FieldArea, Field>,
    pub(in crate::logic) columns: IdxVec<FieldArea, Field>,
    pub(in crate::logic) measures: IdxVec<Measured, Measure>,
    pub(in crate::logic) filters: Vec<Filter>,
    pub(in crate::logic) totals: Totals,
}

impl Settings {
    /// Whether nothing is asked for yet.
    pub(in crate::logic) fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.columns.is_empty() && self.measures.is_empty()
    }
}

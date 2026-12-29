//! What a formula reads in a cell of a pivot table.
//!
//! A title shows in the language of the reader, and a formula reads one value
//! on every device. So a formula reads the English words.

use std::rc::Rc;

use ambre_bus::{Col, Row};
use ambre_core::index::{Len, Pos};

use super::settings::{Figure, Measure, Part, Share, SourceCol};
use super::table::{PivotCell, PivotTable};
use crate::logic::formula::placed::WorkedOut;
use crate::logic::formula::types::{CellValue, FormulaError};

/// A table and the titles of its source.
#[derive(Debug, Clone)]
pub(in crate::logic) struct Shown {
    pub(in crate::logic) table: Rc<PivotTable>,
    /// The title of each column of the source.
    pub(in crate::logic) titles: Rc<[String]>,
}

impl Shown {
    pub(in crate::logic) fn cell(&self, down: Len<Row>, right: Len<Col>) -> PivotCell {
        self.table.cell(Pos::new(down.get()), Pos::new(right.get()))
    }

    pub(in crate::logic) fn title(&self, column: Pos<SourceCol>) -> &str {
        self.titles
            .get(column.to_usize())
            .map_or("", String::as_str)
    }
}

impl WorkedOut for Shown {
    fn value(&self, down: Len<Row>, right: Len<Col>) -> CellValue {
        match self.cell(down, right) {
            PivotCell::Blank => CellValue::Empty,
            PivotCell::Title { column, part } => {
                let title = self.title(column);
                CellValue::Text(match part {
                    Part::Whole => title.to_owned(),
                    Part::Year => format!("{title} (year)"),
                    Part::Quarter => format!("{title} (quarter)"),
                    Part::Month => format!("{title} (month)"),
                    Part::Day => format!("{title} (day)"),
                })
            }
            PivotCell::Figure(measure) => CellValue::Text(self.figure(measure)),
            PivotCell::Label { label, .. } => label.value(),
            PivotCell::Total => CellValue::Text("Total".to_owned()),
            PivotCell::Value { value, .. } => value.get().clone(),
        }
    }
}

impl Shown {
    /// Whether each cell of `other` holds what the same one of this table
    /// does.
    pub(super) fn same_cells(&self, other: &Self) -> bool {
        let (rows, columns) = (self.table.height(), self.table.width());
        rows == other.table.height()
            && columns == other.table.width()
            && self.titles == other.titles
            && rows.span().into_iter().all(|row| {
                columns
                    .span()
                    .into_iter()
                    .all(|column| self.table.cell(row, column) == other.table.cell(row, column))
            })
    }

    fn figure(&self, measure: Measure) -> String {
        let title = self.title(measure.column);
        let figure = match measure.figure {
            Figure::Sum => "Sum",
            Figure::Count => "Count",
            Figure::Average => "Average",
            Figure::Smallest => "Smallest",
            Figure::Largest => "Largest",
        };
        match measure.share {
            Share::Off => format!("{figure} of {title}"),
            Share::OfTotal => format!("{figure} of {title} (share)"),
        }
    }
}

/// The error in the corner of a table that cannot stand.
#[derive(Debug)]
pub(super) struct Corner {
    pub(super) error: FormulaError,
}

impl WorkedOut for Corner {
    fn value(&self, _down: Len<Row>, _right: Len<Col>) -> CellValue {
        CellValue::Error(self.error.clone())
    }
}

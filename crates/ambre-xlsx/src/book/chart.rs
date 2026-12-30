//! An object over the cells as the book holds it. A chart is one block of cells, and the lines of it the
//! chart shows (`1-Foundations/ambre-spec-charts.md` section 3, the files).

use ambre_chart::{ChartChoices, SeriesLook, Solid};
use ambre_core::index::Pos;
use ambre_core::{Doc, Px, Size};
use serde::{Deserialize, Serialize};

use crate::cellref::{CellRange, CellRef};
use crate::floating::{Corner, Tie};
use crate::picture::MediaSlot;

/// An object over the cells of a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookObject {
    pub corner: Corner,
    pub size: Size<Px<Doc>>,
    pub tie: Tie,
    pub description: String,
    pub body: BookBody,
}

/// What an object over the cells shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BookBody {
    Chart(Box<BookChart>),
    /// A picture, by the place of its file in the book.
    Picture(Pos<MediaSlot>),
}

/// A chart over the cells of a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookChart {
    /// `None` for a chart that reads no cell, which an export alone writes.
    pub block: Option<ChartBlock>,
    /// The series the chart shows, in its order.
    pub series: Vec<BookSeries>,
    pub choices: ChartChoices,
    pub solid: Option<Solid>,
}

/// The cells a chart reads, names and labels included.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartBlock {
    /// The name of the sheet, as the book holds it.
    pub sheet: String,
    pub range: CellRange,
    pub along: SeriesAlong,
    /// What the first cell of each series holds.
    pub names: BlockEnd,
    /// What the first line beside the series holds.
    pub labels: BlockEnd,
}

/// Which lines of a block are its series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeriesAlong {
    Columns,
    Rows,
}

/// What an end line of a block holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockEnd {
    Values,
    Names,
}

/// One series of a chart.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BookSeries {
    /// Its first value.
    pub first: CellRef,
    pub look: SeriesLook,
}

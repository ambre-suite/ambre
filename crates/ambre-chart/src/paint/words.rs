//! The words of a chart, which the application writes.

use ambre_client_core::CellFloat;
use ambre_core::{Bounded, Validated};

use crate::look::ChartText;

/// What a figure is, so that the application picks its format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FigureOf {
    /// A tick or a label of the main axis.
    Main,
    /// A tick or a label of the second axis.
    Second,
    /// A tick of the X of a scatter.
    Across,
    /// A share of one: `0.25` reads as 25 %.
    Share,
}

/// The words of a chart, in the language and the format of the reader.
pub trait ChartWords {
    /// `value` as the reader sees it.
    fn figure(&self, value: Bounded<CellFloat>, of: FigureOf) -> Validated<ChartText>;

    /// The name of the slice that pools the smallest ones.
    fn pooled(&self) -> Validated<ChartText>;
}

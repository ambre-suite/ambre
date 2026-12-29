//! The values of a chart brought down to what its pixels can show
//! (`ambre-spec-charts.md` section 1.2).

/// A chart ready for the painter.
mod drawing;
pub use drawing::{Blank, Crowding, Drawing, DrawnSeries, Mark, PeakAt, PlaceLabel};

/// The one door of the reduction, with the labels and the peaks.
mod entry;
pub use entry::reduce;

/// The charts whose series share their places.
mod places;

/// The sums of a stack.
mod levels;

/// The points a line or an edge keeps.
mod line;

/// The bars, the slices and the dots a chart keeps.
mod marks;
pub use marks::PLACES_OF_A_PIE;

/// The reductions, against the values they start from.
#[cfg(test)]
#[path = "reduce_tests.rs"]
mod tests;

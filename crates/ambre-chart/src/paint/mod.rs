//! The one painter of a chart (`CHART-025`).
//!
//! [`Laid::of`] places every shape and every text once. [`Laid::paint`] then
//! hands them to a surface, and reads the colours there, so a change of theme
//! lays nothing out again. The pointer reads the same shapes ([`Laid::hit`]).

/// The colours of a chart, read at the paint.
mod inks;
pub use inks::ChartInks;

/// The words of a chart, which the application writes.
mod words;
pub use words::{ChartWords, FigureOf};

/// The shapes of a chart, and how they take their colour.
mod shapes;

/// A chart laid out at one size.
mod laid;
pub use laid::{Hit, Laid};

/// One chart alone as a picture.
mod picture;
pub use picture::ChartPage;

/// What a chart says of the mark under the pointer.
mod tip;
pub use tip::{MarkTip, MarkWords};

/// The texts of a chart, shaped on the faces of the application.
mod text;
pub use text::Shaper;

/// The title, the legend, and the room they leave.
mod surround;

/// The axes of a plot: the ticks, the labels and the grid.
mod axes;

/// The marks of a plot: bars, lines, areas and dots.
mod plot;

/// The slices of a pie and of a doughnut.
mod disc;

/// The painter, on the recording surface.
#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;

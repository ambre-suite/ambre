//! The chart part of Excel and PowerPoint (ISO/IEC 29500-1, 21.2).

/// The part, read into the model.
mod read;
pub use read::read;

/// The kinds of the plot, joined into one kind of Ambre.
mod groups;

/// The axes of the plot.
mod axes;

/// One series: its cells, its colour and its marks.
mod series;

/// The names the reader and the writer share.
mod names;

/// The part, written from the model.
mod write;
pub use write::write;

/// The series and the axes of a written part.
mod write_plot;

/// The tests of the codec.
#[cfg(test)]
#[path = "drawingml_tests.rs"]
mod tests;

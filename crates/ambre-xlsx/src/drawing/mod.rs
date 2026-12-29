//! The drawing part of a sheet and the chart parts it cites
//! (ISO/IEC 29500-1, 20.5).

/// The charts of a drawing, read into the model.
mod read;
pub(crate) use read::read;

/// The drawing and its charts, written from the model.
mod write;
pub(crate) use write::write;

/// The lengths of a drawing.
mod length;

/// The turn a drawing states for a picture.
mod turn;

/// The tests of the drawing.
#[cfg(test)]
#[path = "drawing_tests.rs"]
mod tests;

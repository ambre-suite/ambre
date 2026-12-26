//! The chart parts of the office files
//! (`1-Foundations/ambre-spec-charts.md` section 3, the files).
//!
//! Excel and PowerPoint hold one chart part, in DrawingML, so one codec reads
//! and writes it for both. A chart Ambre does not draw is named, and nothing
//! of it is kept (`CHART-034`).

#![forbid(unsafe_code)]

/// The chart part of Excel and PowerPoint.
pub mod drawingml;

/// What a read answers.
mod reading;
pub use reading::{Reading, ThemeColour};

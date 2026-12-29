//! The objects that float over the cells of a sheet: the charts and the
//! pictures (`trame-schema`).
//!
//! One map per object under a minted id, one key per field, so two peers that
//! change two fields keep both (`CHART-005`). A chart stores its range and no
//! value (`CHART-002`).

/// The walk that carries the corners and the ranges across an edit.
mod carry;
/// A chart cut or copied, until a paste.
mod clip;
/// What a user does to an object.
mod commands;
/// The charts of a file, both ways.
mod files;
/// The lines of a range as the series and the places of a chart.
mod lines;
/// The files and the samples of the pictures.
pub(crate) mod media;
/// One chart as a picture.
mod picture;
/// The place of an object among the lines of now.
mod place;
/// The object as the document holds it, and its read.
mod record;
/// The values a chart reads.
mod values;
/// What the view hears of the objects of the active sheet.
mod views;
/// The writes of a record, uncommitted.
mod write;

pub(in crate::logic) use files::ImportedChart;
pub(in crate::logic) use media::{NewPlace, PictureFlow};
pub(in crate::logic) use picture::picture_written;
#[cfg(test)]
pub(in crate::logic) use record::{Body, Corner};
pub(in crate::logic) use views::ToldFloating;

/// The unit tests of the objects of a sheet.
#[cfg(test)]
#[path = "floating_tests.rs"]
pub(in crate::logic) mod tests;

/// The objects of a sheet under any program of edits.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod convergence_tests;

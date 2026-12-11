//! The reader: an OpenDocument spreadsheet into a [`Workbook`](crate::Workbook) and its
//! [`Report`](crate::Report), the same pair the xlsx reader answers.
//!
//! The styles part and the settings read as trees. The content part
//! streams. Its style declarations read as trees, and its tables cell by
//! cell. So a large sheet costs its cells and never a tree of its XML.

/// The attributes of an element and the cell being built.
mod cell;
/// The walk of the content part.
mod content;
/// The shapes a table holds.
mod drawing;
/// The package, its named parts and its settings.
mod package;

pub(crate) use package::read;

/// The tests of the OpenDocument reader.
#[cfg(test)]
mod tests;

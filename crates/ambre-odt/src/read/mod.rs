//! The reader: the parts of an OpenDocument text into the Word model and its
//! report (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! The reader walks `content.xml` once, as a tree, with the styles of
//! `content.xml` and `styles.xml` resolved beside it. It names each construct
//! the model has no form for, in the words the Word reader uses. So an
//! OpenDocument file and its Word twin meet the same mapping and the same
//! report. It keeps the text under an element it does not recognise. It never reads a macro, and fetches no address a link or a
//! picture names.

mod blocks;
/// The blocks of the body: paragraphs, headings and lists.
/// The edges of a table cell.
mod borders;
/// The frames, tables and master pages.
mod frames;
/// The runs of a paragraph.
mod inlines;
/// The parts the reader walks and the bounds of the walk.
mod parts;
/// The reader and the styles and scopes it holds.
mod state;
/// The styles, their chains, the tracked changes and the list styles.
mod styles;
/// The attribute values of the format.
mod values;

pub use parts::{Parts, Pictures, read_parts};
pub(crate) use values::points;

/// How a style name spells a colon, the one character of a model id that an
/// `NCName` holds no room for.
pub(crate) const COLON: &str = "_3a_";

/// The tests of the reader.
#[cfg(test)]
mod tests;

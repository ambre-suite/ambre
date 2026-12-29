//! The writer: a [`WordDocument`](crate::WordDocument) into a `.docx` package.
//!
//! The writer writes every construct the model holds, so it loses nothing
//! and reports nothing. An approximation happens in the mapping from an
//! application's form, which names it. The writer numbers every id again
//! first (`WordDocument::renumbered`). So the same document writes the same
//! file, and a reader reads the renumbered document back.

/// The context of the walk and the blocks it writes.
mod context;
/// The runs of a paragraph.
mod inlines;
/// The package and its fixed parts.
mod package;
/// The sections of the body and their settings.
mod sections;
/// The list each numbered style names.
mod style_lists;
/// The styles and the numbering.
pub(crate) mod styles;
/// The section properties and the values the format spells.
mod values;

pub use package::write;

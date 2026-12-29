//! The reader: a `.docx` package into a [`WordDocument`](crate::WordDocument) and its report.
//!
//! The reader walks each part once, as a tree. It follows the relationships
//! of the main part and of each part it reads, and no address outside the
//! package. It never reads the bytes of a macro project. The report names
//! each construct the model has no form for, approximated or dropped. The
//! reader keeps the text under an element it does not recognise.

/// The blocks of a part.
mod blocks;
/// The place of a floating picture, and the text beside it.
mod floating;
/// The runs of a paragraph.
mod inlines;
/// The package and its parts.
mod package;
/// The notes and the comments.
mod parts;
/// The sections of the body, with their settings.
mod sections;
/// The reader and what it resolves.
mod state;
/// The styles and the numbering.
mod styles;
/// The look of a table, flattened to each cell.
mod table_look;
/// The tab stops of a paragraph and of its styles.
mod tabs;
/// The attribute values of the format.
mod values;

pub use package::{Decoded, read};

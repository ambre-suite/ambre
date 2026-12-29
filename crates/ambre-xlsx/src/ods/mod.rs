//! The OpenDocument spreadsheet codec: an `.ods` file read into the same
//! [`Workbook`](crate::Workbook) an xlsx file reads into, and written back
//! (`2-Trame/features/ambre-spec-trame-import-export.md`, section 3).
//!
//! The codec shares the model, the report and the formula translation of
//! the xlsx codec. A spreadsheet read from either format reaches Trame
//! through one map, so the two cannot drift. Each format
//! difference sits here: the package (`ambre_opc::odf`), the formula
//! dialect ([`formula`]), the number styles ([`number`]) and the cell
//! styles ([`styles`]).

/// The formula dialect of OpenDocument.
mod formula;
/// The frames of the charts, written.
mod frames;
/// The number styles.
mod number;
/// The pivot tables, read and written.
mod pivot;
/// The reader of an `.ods` package.
mod read;
/// The cell styles.
mod styles;
/// The small owned tree of a styles or settings part.
mod tree;
/// The turn of a frame.
mod turn;
/// The text escaping and the lengths both directions share.
mod values;
/// The writer of an `.ods` package.
mod write;

pub(crate) use read::read;
pub(crate) use write::write;

use tree::{Node, subtree, tree};
use values::{escaped, length_pt, length_px, push_escaped};

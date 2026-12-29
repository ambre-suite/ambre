//! Import and export through the intermediate form
//! (`features/ambre-spec-prose-import-export.md section 3`).
//!
//! This module holds the intermediate form and the readers and writers over
//! it. None of them sees the document: no item here names a `LoroDoc` or the
//! engine. So a reader cannot emit a command (`PROSE-IO-009`), and a writer
//! cannot read the document (`PROSE-IO-045`). A reader and a writer meet in
//! [`ProseIr`] alone (`PROSE-IO-044`). The walk that fills the form and the
//! builder that drains it sit apart, in `apply`, the one child that sees the
//! document.
//!
//! The form holds the constructs a landed format reads or writes. A field
//! joins it with the first reader or writer that needs it.

/// The two halves of a conversion that see the document.
mod apply;
/// The read and the write of a file through the form, and the stops they read as.
mod form;
/// The HTML import and export.
pub mod html;
/// The Markdown import and export.
pub mod markdown;
/// The Word import and export.
pub mod word;
pub(crate) use form::{form_unreadable, read_form, refusal_stops, stopped, written_file};
/// The constructs a conversion lost, counted for the report.
mod warnings;
pub use warnings::Warnings;

// The engine reaches the two halves through this module.
pub(in crate::logic) use apply::{
    ImportAnnotations, ImportOp, ImportStyles, ImportWriter, Walk, form_align, form_wrap,
    image_align,
};

// The form lives in its own crate, which the Office module links too.
pub use ambre_prose_form::{
    Banding, IrBlock, IrChange, IrComment, IrFootnote, IrListStyle, IrLook, IrMeta, IrOrderedStyle,
    IrReply, IrRun, IrSuggestion, IrTableCell, IrTableRow, IrThread, Merging, OwnStyle, Paging,
    ProseIr, Referencing,
};

/// The tests of the conversion warnings.
#[cfg(test)]
mod tests;

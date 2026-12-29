//! Prose's intermediate form: a document in flight between a format and the
//! block tree (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! The form lives in a crate of its own so that the Office converter module
//! can link it. A module links no application crate. So the Word mapping,
//! behind the `word` feature, runs in the module and never in the Main
//! instance, whose download is held to its ceiling. Prose re-exports every
//! item at its old path, and its readers, writers, walk and builder meet the
//! form there.

/// The form as postcard bytes.
mod bytes;
/// The blocks a paste writes, in the bytes this application's own copy writes.
pub mod clip;
/// The document tree of the form: its blocks, its threads and its pictures.
mod ir;
/// The kinds the intermediate form names.
mod kinds;
/// Whether a link may reach the host, and the longest target a writer keeps.
pub mod link;
/// What a mapping carried and lost.
mod report;
/// A run of text and the look it carries.
mod run;
/// The Word reader's header and footer: a band read as its one line.
#[cfg(feature = "word")]
mod word_band;
/// The Word reader's drop caps: a framed letter joined to the paragraph after it.
#[cfg(feature = "word")]
mod word_drop_cap;
/// The Word reader's paragraph format: what a paragraph keeps of its styles.
#[cfg(feature = "word")]
mod word_format;
/// The Word list each item of a run stands in.
#[cfg(feature = "word")]
mod word_lists;
/// The Word reader: a document read into the form.
#[cfg(feature = "word")]
pub mod word_read;
/// The sections of a document, between the form and the Word model.
#[cfg(feature = "word")]
mod word_section;
/// The Word reader's tables: a table and its grid read into the form.
#[cfg(feature = "word")]
mod word_table;
/// The Word writer: the form written as a document.
#[cfg(feature = "word")]
pub mod word_write;
/// The rules of the session's time zone, which the Word mapping reads.
#[cfg(feature = "word")]
pub mod zone;

pub use ambre_docx::WordConstruct;
pub use ambre_docx::drop_cap::letter as drop_cap_letter;
pub use ambre_docx::model::{
    CellBorder, CellEdge, DropCap, DropCapLines, DropCapPosition, FieldKind, ImageBytes,
    ImageFormat, LIST_STEP, MAX_DROP_CAP_DISTANCE, MAX_TAB_STOPS, MarkerText, RowRole, RowSplit,
    TabAlignment, TabLeader, TabStop, TablePlace, TableRules,
};
/// The model of a named style of a file, as the Word model holds it.
pub mod style_model;
pub use bytes::{FormBytes, FormDecodeError, decode, encode};
pub use ir::{
    Banding, IrBand, IrBandPart, IrBlock, IrChange, IrComment, IrFootnote, IrImage, IrImageAlign,
    IrImageBytes, IrImageWrap, IrListStyle, IrMeta, IrOrderedStyle, IrReply, IrSection,
    IrSectionBands, IrStyles, IrSuggestion, IrTableCell, IrTableRow, IrThread, Merging, OwnStyle,
    Paging, ProseIr, Referencing,
};
pub use kinds::{
    CodeLang, DroppedElement, EmptyCodeLang, FootnoteCall, HeadingLevel, HeadingLevelCode,
    InlineCode, MarkKey, OrderedStyle, OrderedStyleCode, StoredLevel, Subscript, SuggestionKind,
    Superscript, TimeZone, TimeZoneName, TodoMark, UnsupportedFeature,
};
pub use report::{FormConstruct, FormEntry, FormOccurrences, FormOutcome, FormReport};
pub use run::{IrLook, IrRun};

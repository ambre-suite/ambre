//! Trame (spreadsheet) command surface (UI Thread -> Logic thread).
//!
//! The full `TrameCommand` vocabulary plus its parameter value types, carried by
//! move inside `AppCommand::Trame` of the Logic runtime. Value types (styles,
//! clipboard, feature payloads) live in the sibling modules and arrive via glob.

/// The CSV separator and its refusal live with the converter module that reads
/// and writes CSV, and the vocabulary names them from there.
pub use ambre_convert::{CsvDelimiter, DelimiterByte};
pub use interop::{
    ChartPicture, CsvImport, FreezeIntent, FrozenPane, MergeLines, PageMargins, PageOrientation,
    PageSetup, PageSetupPatch, PaperSize, PdfExport, PictureTarget, PrintFit, PrintRange, TitleRow,
    TrameExport, TrameImport, TrameInterop, WorkbookImport, export_stopped,
};
pub use names::{
    DefinedName, Formulas, GoTo, InvalidDefinedName, NameEntry, NamePlace, SheetName, SheetNameKey,
    SheetNameRefusal,
};

/// How the bus classes a command: mutation, traffic and converter family.
mod classify;
/// The `Debug` form of a command, with the document content redacted.
mod debug;
/// The import, export and page-setup payloads of a command.
mod interop;
/// The defined name and the sheet name a command carries.
mod names;
/// The writes of a range protection.
mod protection;
/// The session token of a cell edit and the band kind of a selection.
mod selection;
/// The size a user types for the lines of the selection.
mod size;
/// The command vocabulary of Trame and its parameter types.
mod vocabulary;

pub use protection::{
    DocumentMember, ProtectionEntry, ProtectionHold, ProtectionTerms, ProtectionWrite,
    SheetProtections,
};
pub use selection::{EditSession, Filled, Selected, SelectionKind, inserted_lines};
pub use size::{LineSize, SizeRefusal};
pub use vocabulary::{EndOf, Toward, TrameCommand};

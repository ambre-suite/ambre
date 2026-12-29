//! The import, export and page-setup payloads of a command (`INTEROP-001`).

use crate::message::*;
use ambre_convert::CsvDelimiter;
use ambre_core::id::Id;
use ambre_core::id::Sheet;
use ambre_core::index::{Len, Pos};

/// The shared import and export command, over what Trame reads and writes
/// (`INTEROP-001`).
pub type TrameInterop = ambre_bus::interop::InteropRequest<TrameImport, TrameExport>;

/// A file to bring into the workbook, by format.
#[derive(Clone, Debug)]
pub enum TrameImport {
    Csv(CsvImport),
    /// An Excel workbook: each of its sheets lands as a new sheet of the
    /// workbook (`trame-import-export`).
    Xlsx(WorkbookImport),
    /// An OpenDocument spreadsheet, which lands as the same workbook from
    /// Excel would (`TRAME-IO-029`).
    Ods(WorkbookImport),
}

impl TrameImport {
    /// The import of a file whose bytes carry `sniffed`, for the one picker
    /// of Import... (`CHROME-299`). Bytes of no known package read as CSV,
    /// the plain text format of Trame, into a new sheet.
    #[must_use]
    pub fn of(
        data: ambre_core::Payload<ambre_client_core::FileBytes>,
        sniffed: Option<ambre_client_core::interop::FileFormat>,
    ) -> Self {
        use ambre_client_core::interop::FileFormat;
        match sniffed {
            Some(FileFormat::Xlsx) => Self::Xlsx(WorkbookImport { data }),
            Some(FileFormat::Ods) => Self::Ods(WorkbookImport { data }),
            _ => Self::Csv(CsvImport {
                data,
                delimiter: None,
                header: HeaderRow::Absent,
                target_sheet_id: None,
                start_row: Pos::<Row>::ZERO,
                start_col: Pos::<Col>::ZERO,
            }),
        }
    }
}

/// An office workbook to bring into the workbook, its format named by the
/// variant that carries it (`trame-import-export`).
#[derive(Clone, Debug)]
pub struct WorkbookImport {
    pub data: ambre_core::Payload<ambre_client_core::FileBytes>,
}

/// A CSV file to bring into the workbook (`trame-import-export`).
///
/// Each field becomes a literal cell, with no formula reindexing: the source
/// is external. The import writes into the named sheet from `start`,
/// extending the used range as needed, or into a fresh sheet.
#[derive(Clone, Debug)]
pub struct CsvImport {
    pub data: ambre_core::Payload<ambre_client_core::FileBytes>,
    /// Field separator; `None` auto-detects it: comma, semicolon or tab.
    pub delimiter: Option<CsvDelimiter>,
    /// A first record that is a header row is skipped.
    pub header: HeaderRow,
    /// Target sheet; `None` creates a new "CSV Import" sheet.
    pub target_sheet_id: Option<Id<Sheet>>,
    pub start_row: Pos<Row>,
    pub start_col: Pos<Col>,
}

/// What a PDF export of the active sheet prints, and how it cuts it into
/// pages (`features/ambre-spec-trame-pdf-export.md section 3`). The paper,
/// the orientation and the margins come from the stored page setup
/// (`TRAME-IO-022`). `page` overrides each for this export alone
/// (`TRAME-IO-100`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PdfExport {
    /// The cells the file holds.
    pub range: PrintRange,
    /// The scale the cells print at.
    pub fit: PrintFit,
    /// Whether the first row of the range heads every page.
    pub title_row: TitleRow,
    /// The fields of the page format this export alone overrides. A field
    /// left `None` prints as the sheet stores it (`TRAME-IO-100`). An
    /// override writes nothing to the document (`TRAME-IO-031`).
    pub page: PageSetupPatch,
    /// The language of the words a chart adds to its cells.
    pub language: ambre_commands::Locale,
}

/// The page format of one sheet: the paper, its orientation and the four
/// margins (`features/ambre-spec-trame-pdf-export.md section 3`).
///
/// The sheet stores it in `page_setup_{sheet}`, one key per field
/// (`ambre-spec-trame-schema.md section 3`). A sheet that stores none prints
/// on the default: A4, portrait, 12.7 mm on each edge (`TRAME-IO-084`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PageSetup {
    /// The sheet of paper, named by its standard size.
    pub paper: PaperSize,
    /// Which edge of the paper is the top of the page.
    pub orientation: PageOrientation,
    /// The blank band on each edge of the page.
    pub margins: PageMargins,
}

/// A standard size of paper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaperSize {
    /// 210 mm by 297 mm.
    #[default]
    A4,
    /// 297 mm by 420 mm.
    A3,
    /// 8.5 in by 11 in.
    Letter,
    /// 8.5 in by 14 in.
    Legal,
}

impl PaperSize {
    /// Every size, in the order a menu lists them.
    pub const ALL: [Self; 4] = [Self::A4, Self::A3, Self::Letter, Self::Legal];

    /// The paper a sheet that stores none prints on: Letter where the
    /// document locale's region prints on it, A4 otherwise (`TRAME-IO-084`).
    /// Every peer reads one locale register, so every peer prints one paper.
    #[must_use]
    pub fn of_locale(locale: &ambre_client_core::DocumentLocale) -> Self {
        if locale.uses_letter_paper() {
            Self::Letter
        } else {
            Self::A4
        }
    }

    /// The word `page_setup_{sheet}` stores for the size.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::A4 => "a4",
            Self::A3 => "a3",
            Self::Letter => "letter",
            Self::Legal => "legal",
        }
    }
}

/// Which edge of the paper is the top of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageOrientation {
    /// The short edge is the top.
    #[default]
    Portrait,
    /// The long edge is the top.
    Landscape,
}

impl PageOrientation {
    /// Both orientations.
    pub const ALL: [Self; 2] = [Self::Portrait, Self::Landscape];

    /// The word `page_setup_{sheet}` stores for the orientation.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }
}

/// The blank band on each edge of a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageMargins {
    pub top: ambre_core::PrintLength<ambre_core::Mm>,
    pub right: ambre_core::PrintLength<ambre_core::Mm>,
    pub bottom: ambre_core::PrintLength<ambre_core::Mm>,
    pub left: ambre_core::PrintLength<ambre_core::Mm>,
}

impl PageMargins {
    /// The same band on the four edges.
    #[must_use]
    pub const fn even(band: ambre_core::PrintLength<ambre_core::Mm>) -> Self {
        Self {
            top: band,
            right: band,
            bottom: band,
            left: band,
        }
    }

    /// Half an inch on each edge: the default.
    pub const NORMAL: Self = Self::even(ambre_core::PrintLength::new(12.7));
    /// A quarter of an inch on each edge.
    pub const NARROW: Self = Self::even(ambre_core::PrintLength::new(6.35));
    /// One inch on each edge.
    pub const WIDE: Self = Self::even(ambre_core::PrintLength::new(25.4));
}

impl Default for PageMargins {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// A change to a sheet's page setup: each field set to `Some` replaces the
/// stored one, and each `None` leaves it as it is.
///
/// A patch writes the fields it changes alone. Two peers that change two
/// different fields at once therefore keep both changes (`TRAME-IO-086`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PageSetupPatch {
    pub paper: Option<PaperSize>,
    pub orientation: Option<PageOrientation>,
    pub margins: Option<PageMargins>,
}

/// The leading rows and columns of a sheet that stay on screen while the
/// rest scrolls (`TRAME-UI-029`). Both counts start at the first line of
/// their axis. Zero on an axis freezes nothing there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrozenPane {
    /// The rows frozen at the top.
    pub rows: Len<Row>,
    /// The columns frozen at the left.
    pub cols: Len<Col>,
}

impl FrozenPane {
    /// No row and no column frozen.
    pub const NONE: Self = Self {
        rows: Len::new(0),
        cols: Len::new(0),
    };

    /// Whether the pane freezes no row and no column.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.rows.is_zero() && self.cols.is_zero()
    }
}

/// The lines a [`TrameCommand::MergeSelectionLines`] joins, each into a
/// block of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeLines {
    /// Each row of the rectangle: merge horizontally.
    Rows,
    /// Each column of the rectangle: merge vertically.
    Cols,
}

/// What a [`TrameCommand::Freeze`] does, against the active cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreezeIntent {
    /// Freeze every row down to the active cell's row, that row included.
    RowsThroughActive,
    /// Freeze every column up to the active cell's column, that column
    /// included.
    ColsThroughActive,
    /// Freeze no row and no column.
    Clear,
}

/// The cells a PDF export prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintRange {
    /// The used range of the sheet, from the first cell.
    #[default]
    UsedRange,
    /// The live selection, cut to the used range.
    Selection,
}

/// The scale a PDF export prints the cells at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintFit {
    /// The cells print at their size on screen at zoom 1.
    #[default]
    ActualSize,
    /// The cells shrink until every column of the range fits one page width.
    /// A range narrower than the page keeps its size.
    Width,
}

/// Whether the first row of the range repeats on each page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleRow {
    /// Each page prints its own rows alone.
    #[default]
    Off,
    /// Each page that starts below the first row prints that row above its
    /// own rows.
    Repeated,
}

/// One chart as a picture (`CHART-048`).
#[derive(Clone, Debug)]
pub struct ChartPicture {
    /// The chart, on the active sheet.
    pub chart: Id<ambre_core::id::Floating>,
    pub to: PictureTarget,
    /// The language of the words a chart adds to its cells.
    pub language: ambre_commands::Locale,
}

/// Where a picture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureTarget {
    /// The copy the view asked for. The browser waits for its bytes.
    Clipboard(ambre_bus::CopyTicket),
    /// A file of its own.
    File,
}

/// What a refused export answers: the reason, and the end of the copy that
/// waits for a picture (`UI-THREAD-095`).
#[must_use]
pub fn export_stopped(
    to: Option<PictureTarget>,
    cause: ambre_core::StopCause,
) -> Vec<super::super::TrameEvent> {
    use super::super::TrameEvent;
    use ambre_bus::interop::{Direction, InteropAnswer, InteropError};
    let error = InteropError::Stopped(cause);
    let mut events = vec![TrameEvent::Interop(InteropAnswer::failed(
        Direction::Export,
        error,
    ))];
    if let Some(PictureTarget::Clipboard(ticket)) = to {
        events.push(TrameEvent::Picture(ticket, None));
    }
    events
}

/// A format the workbook leaves in.
#[derive(Clone, Debug)]
pub enum TrameExport {
    /// A sheet, or a sub-range of it, as CSV. Cells leave by their displayed
    /// value, formula results included. `sheet_id` of `None` is the active
    /// sheet, which the Logic thread resolves itself, so a toolbar button
    /// needs no view state. `delimiter` defaults to the comma, and `range` of
    /// `None` is the whole used range.
    Csv {
        sheet_id: Option<Id<Sheet>>,
        delimiter: Option<CsvDelimiter>,
        range: Option<CellRect>,
    },
    /// The whole workbook as an Excel file: every sheet, hidden ones
    /// included, each formula at its place (`trame-import-export`).
    Xlsx,
    /// The whole workbook as an OpenDocument spreadsheet, as the Excel
    /// export writes it (`trame-import-export`).
    Ods,
    /// The active sheet as a PDF, cut into pages at row and column edges
    /// (`features/ambre-spec-trame-pdf-export.md`). Served through the PDF
    /// converter module, one page per slice of the Logic thread.
    Pdf(PdfExport),
    /// One chart alone, as a PNG. Served through the PDF converter module.
    Picture(ChartPicture),
    /// The whole workbook as a native `.ambre` file (`ambre-spec-docfile.md`).
    /// Served by the Logic thread: the container's header carries the
    /// document's identity, which only the registry knows. It drops nothing,
    /// the payload **is** the document (`DOCFILE-001`). It is also plaintext,
    /// which the surface that offers it must say (`DOCFILE-009`).
    Ambre,
    /// The native file **sealed under `passphrase`** (`ambre-spec-docfile.md
    /// section 5`). The Logic thread writes the plaintext container and the
    /// Sync worker seals it (`ARCH-004`). A failure leaves no file: a partial
    /// seal is not a file the user can open.
    AmbreSealed {
        /// The passphrase the user typed for this file, and not the account's:
        /// nothing on this path can reach a session (`DOCFILE-014`).
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
}

impl TrameCommand {
    /// Bring a CSV file into the workbook.
    #[must_use]
    pub const fn import_csv(import: CsvImport) -> Self {
        Self::Interop(ambre_bus::interop::InteropRequest::Import(
            TrameImport::Csv(import),
        ))
    }

    /// Write the workbook out as `format`.
    #[must_use]
    pub const fn export(format: TrameExport) -> Self {
        Self::Interop(ambre_bus::interop::InteropRequest::Export(format))
    }
}

//! The conversion the Logic thread asks of a module, one variant per format
//! and direction.

use ambre_client_core::FileBytes;
use ambre_core::{ConverterFamily, FrontierBytes, Payload, SnapshotBytes};
use ambre_draw::list::PrintDocument;
use ambre_prose_form::FormBytes;
use serde::{Deserialize, Serialize};

use crate::{CsvDelimiter, CsvRoom, DeckBytes, WorkbookBytes, jpeg, raster, spelling};

/// One conversion the Logic thread asks of a module. Each conversion names
/// its family, and only that family's module serves it ([`Conversion::family`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Conversion {
    /// Read the records of a CSV file that fit `room`
    /// (`trame-import-export`). The read goes on past the room only to
    /// count what it leaves out.
    ReadCsv {
        data: Payload<FileBytes>,
        delimiter: CsvDelimiter,
        room: CsvRoom,
    },
    /// Write records as a CSV file (`trame-import-export`).
    WriteCsv {
        records: Vec<Vec<String>>,
        delimiter: CsvDelimiter,
    },
    /// Write a recorded document as a PDF file (`toile-pdf-export`).
    WritePdf { document: Box<PrintDocument> },
    /// Read Markdown text into Prose's intermediate form, through the
    /// Markdown mapping (`prose-import-export`). Answered by
    /// [`Converted::Form`](crate::Converted::Form).
    ReadMarkdown { text: String },
    /// Write Prose's intermediate form, the bytes of an
    /// `ambre_prose_form::ProseIr`, as Markdown text
    /// (`prose-import-export`). Answered by [`Converted::Written`](crate::Converted::Written).
    WriteMarkdown { form: Payload<FormBytes> },
    /// Read an HTML document into the items a paste writes
    /// (`prose-clipboard`). Answered by [`Converted::Pasted`](crate::Converted::Pasted).
    ReadHtml { html: String },
    /// Read an HTML document into the body of a text of a board
    /// (`toile-clipboard`). Answered by [`Converted::Body`](crate::Converted::Body).
    ReadHtmlBody { html: String },
    /// Read a whole HTML document through the walk a paste runs, onto
    /// Prose's intermediate form (`prose-import-export`).
    /// Answered by [`Converted::Form`](crate::Converted::Form).
    ReadHtmlDocument { html: String },
    /// Write Prose's intermediate form as a standalone HTML document
    /// (`prose-import-export`). Answered by [`Converted::Written`](crate::Converted::Written).
    WriteHtml { form: Payload<FormBytes> },
    /// Read an SVG file into its drawing (`toile-import-export`).
    ReadSvg { data: Payload<FileBytes> },
    /// Read a Figma or a Miro export into its board, the format told apart by
    /// the file's own keys (`toile-import-export`). Answered by
    /// [`Converted::Board`](crate::Converted::Board).
    ReadBoard { data: Payload<FileBytes> },
    /// Decode a WebP picture into its pixels, which the Main instance cannot
    /// decode itself (`toile-import-export`). Answered by
    /// [`Converted::Pixels`](crate::Converted::Pixels).
    DecodeWebp { data: Payload<FileBytes> },
    /// Decode a JPEG picture into its samples, scaled and turned as asked,
    /// which the Main instance cannot decode itself. The converter thread
    /// runs it, never the Logic thread (`ARCH-097`). Answered by
    /// [`Converted::Pixels`](crate::Converted::Pixels).
    DecodeJpeg(jpeg::JpegDecode),
    /// Decode a PNG picture into its samples, scaled and turned as asked.
    /// The converter thread runs it, never the Logic thread (`ARCH-097`).
    /// Answered by [`Converted::Pixels`](crate::Converted::Pixels).
    DecodePng(raster::PngDecode),
    /// Decode a GIF picture into the frames of its animation, each scaled
    /// as asked. The converter thread runs it, never the Logic thread
    /// (`ARCH-097`). Answered by [`Converted::Frames`](crate::Converted::Frames).
    DecodeGif(raster::GifDecode),
    /// Read a Word package into Prose's intermediate form, through the Word
    /// mapping (`prose-import-export`). Answered by [`Converted::Form`](crate::Converted::Form).
    ReadDocx {
        data: Payload<FileBytes>,
        /// The session's zone, which a date Word wrote as a wall time alone
        /// is read in.
        zone: ambre_prose_form::TimeZone,
    },
    /// Write Prose's intermediate form, the bytes of an
    /// `ambre_prose_form::ProseIr`, as a Word package (`prose-import-export`).
    /// Answered by [`Converted::Written`](crate::Converted::Written).
    WriteDocx {
        form: Payload<FormBytes>,
        /// The session's zone, which each date's wall time is written in.
        zone: ambre_prose_form::TimeZone,
    },
    /// Read an OpenDocument text into Prose's intermediate form, through
    /// the Word mapping (`prose-import-export`). Answered by
    /// [`Converted::Form`](crate::Converted::Form).
    ReadOdt {
        data: Payload<FileBytes>,
        /// The session's zone, which a date with no zone is read in.
        zone: ambre_prose_form::TimeZone,
    },
    /// Write Prose's intermediate form, the bytes of an
    /// `ambre_prose_form::ProseIr`, as an OpenDocument text
    /// (`prose-import-export`). Answered by [`Converted::Written`](crate::Converted::Written).
    WriteOdt {
        form: Payload<FormBytes>,
        /// The session's zone, which each date's wall time is written in.
        zone: ambre_prose_form::TimeZone,
    },
    /// Read an Excel workbook into Trame's form, an `ambre_xlsx::book::Book`
    /// (`trame-import-export`). Answered by [`Converted::Workbook`](crate::Converted::Workbook). An Excel date is a serial: a
    /// wall time with no zone. The import writes the serial as it is, so the
    /// read takes no zone.
    ReadXlsx { data: Payload<FileBytes> },
    /// Write the bytes of an `ambre_xlsx::book::Book` as an xlsx package
    /// (`trame-import-export`). Answered by [`Converted::WrittenWorkbook`](crate::Converted::WrittenWorkbook).
    WriteXlsx { workbook: Payload<WorkbookBytes> },
    /// Read an OpenDocument spreadsheet into Trame's form, the same
    /// `ambre_xlsx::book::Book` an Excel workbook of the same content reads
    /// into (`trame-import-export`). Answered by [`Converted::Workbook`](crate::Converted::Workbook). A
    /// date reads as the serial of its wall time, as an Excel date does, so
    /// the read takes no zone.
    ReadOds { data: Payload<FileBytes> },
    /// Write the bytes of an `ambre_xlsx::book::Book` as an OpenDocument
    /// spreadsheet (`trame-import-export`). Answered by
    /// [`Converted::WrittenWorkbook`](crate::Converted::WrittenWorkbook).
    WriteOds { workbook: Payload<WorkbookBytes> },
    /// Write the bytes of an `ambre_pptx::model::Deck` as a PowerPoint
    /// package (`toile-pptx-export`). Answered by [`Converted::File`](crate::Converted::File). Toile
    /// maps the board onto the deck and builds the whole report, so the
    /// writer carries every item and adds none.
    WritePptx { deck: Payload<DeckBytes> },
    /// Read a PowerPoint package into a deck, its masters and layouts
    /// flattened onto each slide (`toile-pptx-import`). Answered by
    /// [`Converted::Deck`](crate::Converted::Deck). Toile maps the deck onto the board.
    ReadPptx {
        data: Payload<FileBytes>,
        /// The largest picture a thumbnail is decoded from, each edge
        /// apart: the bound of the board's import.
        bound: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    },
    /// Read an OpenDocument presentation into the deck the PowerPoint
    /// reader answers, its master pages flattened onto each slide
    /// (`toile-pptx-import`). Answered by [`Converted::Deck`](crate::Converted::Deck): Toile maps
    /// both through one map.
    ReadOdp {
        data: Payload<FileBytes>,
        /// The largest picture a thumbnail is decoded from, each edge
        /// apart: the bound of the board's import.
        bound: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    },
    /// Rasterize the one page of a recorded document, scaled to fill `size`,
    /// and write it as a PNG file (`toile-import-export`). The converter
    /// thread runs it, never the Logic thread (`toile-import-export`). Answered by
    /// [`Converted::File`](crate::Converted::File). An edge past [`RASTER_EDGE`] or a document of
    /// other than one page is refused.
    WritePng {
        document: Box<PrintDocument>,
        size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    },
    /// Look the words up in one dictionary (`prose-spell-check`). The
    /// converter thread runs it, never the Logic thread. Answered by
    /// [`Converted::Misspelled`](crate::Converted::Misspelled).
    CheckSpelling(spelling::SpellCheck),
    /// Suggest at most five corrections of one word (`prose-spell-check`).
    /// Answered by [`Converted::Suggestions`](crate::Converted::Suggestions).
    SuggestSpelling(spelling::SpellSuggest),
    /// Read a document as it was at an earlier version
    /// (`ambre-spec-versions.md section 3`). The converter thread runs it,
    /// never the Logic thread. Answered by
    /// [`Converted::Version`](crate::Converted::Version).
    ReadVersion {
        snapshot: Payload<SnapshotBytes>,
        frontier: Payload<FrontierBytes>,
    },
}

/// The longest edge a PNG export rasterizes. Past it, the caller scales the
/// page down, and the module refuses the request. At this edge the module
/// holds 64 MiB of pixels, the bound past which the converter thread loads
/// it again (`ambre-spec-budgets.md section 6`).
pub const RASTER_EDGE: ambre_core::Px<ambre_core::Image> = ambre_core::Px::new(4096);

/// The largest file an import hands a module: 64 MiB. It is the bound of what
/// a package inflates in all (`ambre_opc::MAX_INFLATED`), which a stored
/// package reaches with no compression. A Trame workbook and every Toile file
/// are refused past it on the Logic thread, before the bytes cross to the
/// converter thread (`INTEROP-029`).
pub const FILE_MAX_SIZE: ambre_core::Count<ambre_core::Octets> =
    ambre_core::Count::<ambre_core::Octets>::new(64 * 1024 * 1024);

impl Conversion {
    /// The family whose module serves this conversion.
    #[must_use]
    pub const fn family(&self) -> ConverterFamily {
        match self {
            Self::ReadCsv { .. } | Self::WriteCsv { .. } => ConverterFamily::Tables,
            Self::WritePdf { .. } | Self::WritePng { .. } => ConverterFamily::Pdf,
            Self::ReadMarkdown { .. }
            | Self::WriteMarkdown { .. }
            | Self::ReadHtml { .. }
            | Self::ReadHtmlBody { .. }
            | Self::ReadHtmlDocument { .. }
            | Self::WriteHtml { .. } => ConverterFamily::Markup,
            Self::ReadBoard { .. } => ConverterFamily::Boards,
            Self::ReadSvg { .. }
            | Self::DecodeWebp { .. }
            | Self::DecodeJpeg(_)
            | Self::DecodePng(_)
            | Self::DecodeGif(_) => ConverterFamily::Images,
            Self::ReadDocx { .. }
            | Self::WriteDocx { .. }
            | Self::ReadOdt { .. }
            | Self::WriteOdt { .. }
            | Self::ReadXlsx { .. }
            | Self::WriteXlsx { .. }
            | Self::ReadOds { .. }
            | Self::WriteOds { .. }
            | Self::WritePptx { .. }
            | Self::ReadPptx { .. }
            | Self::ReadOdp { .. } => ConverterFamily::Office,
            Self::CheckSpelling(check) => check.dictionary.family(),
            Self::SuggestSpelling(suggest) => suggest.dictionary.family(),
            Self::ReadVersion { .. } => ConverterFamily::Versions,
        }
    }
}

//! The interop vocabulary every application shares
//! (`1-Foundations/ambre-spec-interop.md`).
//!
//! An application brings a file in and takes a document out through one
//! command shape, [`InteropRequest`], and answers through one event shape,
//! [`InteropAnswer`]. What a conversion carried, moved, approximated or dropped
//! is one [`ConversionReport`], filled by each reader and each writer. A sliced
//! conversion says how far it got through one [`ConversionProgress`].
//!
//! What differs per application is only what it converts: the formats it reads
//! and writes, with their options, and the constructs its documents hold. Each
//! application names those in its own crate, as the type parameters here. A
//! new format is then a reader or a writer, and never a new message.

use std::fmt;

use crate::{ExportFilename, FileBytes};
use ambre_core::NarrowCount;
use ambre_core::{Count, FileRefusal, MediaType, Octets, Payload, StopCause};

/// What a user does with a file: bring it into a document, or take a document
/// out as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Import,
    Export,
}

/// A file format a reader or a writer of the suite speaks. One closed list for
/// the four applications: a format is the same thing whichever application
/// reads it. A variant joins with the first reader or writer of that format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileFormat {
    /// The native `.ambre` file (`ambre-spec-docfile.md`).
    Ambre,
    Markdown,
    /// A Word document: `.docx`, `.docm` or `.dotx`.
    Docx,
    Csv,
    Svg,
    /// A raster picture: PNG, JPEG, WebP or GIF.
    Image,
    Pdf,
    /// A PowerPoint presentation (`.pptx`).
    Pptx,
    /// An Excel workbook (`.xlsx`).
    Xlsx,
    /// An OpenDocument spreadsheet (`.ods`).
    Ods,
    /// An OpenDocument text (`.odt`).
    Odt,
    /// An HTML document (`.html`).
    Html,
    /// A Figma file, as its REST answer writes it in JSON.
    Figma,
    /// A Miro board, as its REST answer writes it in JSON.
    Miro,
    /// An OpenDocument presentation (`.odp`).
    Odp,
}

/// What a conversion did with one construct. The order is the order a report
/// reads in: what arrived first, then what changed, worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Outcome {
    /// The construct arrived whole.
    Carried,
    /// The construct arrived, at the nearest place the target allows.
    Moved,
    /// The construct arrived as the nearest thing the target can express.
    Approximated,
    /// The construct did not arrive. Its text stays where it has any.
    Dropped,
}

/// A thing a document holds that a conversion can carry or lose: a footnote, a
/// sticky, a row. Each application names its own as one closed `enum`, because
/// a sheet cannot lose what a board holds. The words a person reads for it
/// live on the UI side, with the sentence they fill (`ambre_commands::interop`).
pub trait Construct: Copy + Eq + fmt::Debug {}

/// How many times one construct met one outcome in one conversion.
pub enum Occurrences {}

impl NarrowCount for Occurrences {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("OccurrenceCount");
}

/// One line of a report: a construct, what happened to it, and how often.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportEntry<C> {
    pub construct: C,
    pub outcome: Outcome,
    pub count: Count<Occurrences>,
}

/// What a finished conversion carried and lost, for the user to read
/// (`INTEROP-003`). A conversion that produced nothing answers an
/// [`InteropError`] instead: the two are never one type (`INTEROP-002`).
///
/// One construct met twice with one outcome is one entry with its count, so a
/// long file does not bury the user in repeats. The entries keep the order the
/// conversion first met them in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionReport<C> {
    direction: Direction,
    format: FileFormat,
    entries: Vec<ReportEntry<C>>,
}

impl<C: Construct> ConversionReport<C> {
    /// A report of nothing yet carried and nothing lost.
    #[must_use]
    pub const fn new(direction: Direction, format: FileFormat) -> Self {
        Self {
            direction,
            format,
            entries: Vec::new(),
        }
    }

    /// The way the file went.
    #[must_use]
    pub const fn direction(&self) -> Direction {
        self.direction
    }

    /// The format of the file read or written.
    #[must_use]
    pub const fn format(&self) -> FileFormat {
        self.format
    }

    /// Every entry, in the order the conversion first met it.
    #[must_use]
    pub fn entries(&self) -> &[ReportEntry<C>] {
        &self.entries
    }

    /// Count one more `construct` with `outcome`.
    pub fn record(&mut self, construct: C, outcome: Outcome) {
        self.record_count(construct, outcome, Count::new(1));
    }

    /// Count `count` more `construct` with `outcome`. A zero count writes no
    /// entry, so a reader may record a total it never checked.
    pub fn record_count(&mut self, construct: C, outcome: Outcome, count: Count<Occurrences>) {
        if count.is_zero() {
            return;
        }
        match self
            .entries
            .iter_mut()
            .find(|entry| entry.construct == construct && entry.outcome == outcome)
        {
            Some(entry) => entry.count = entry.count.plus(count),
            None => self.entries.push(ReportEntry {
                construct,
                outcome,
                count,
            }),
        }
    }

    /// Fold `other` into this report, entry by entry. A reader and the step
    /// that applies its result each fill a report of one conversion.
    pub fn absorb(&mut self, other: Self) {
        for entry in other.entries {
            self.record_count(entry.construct, entry.outcome, entry.count);
        }
    }

    /// How many `construct` met `outcome`, zero when none did.
    #[must_use]
    pub fn count(&self, construct: C, outcome: Outcome) -> Count<Occurrences> {
        self.entries
            .iter()
            .filter(|entry| entry.construct == construct && entry.outcome == outcome)
            .map(|entry| entry.count)
            .sum()
    }

    /// Whether the conversion lost nothing: every entry was carried.
    #[must_use]
    pub fn is_lossless(&self) -> bool {
        self.entries
            .iter()
            .all(|entry| entry.outcome == Outcome::Carried)
    }
}

/// Why a conversion produced nothing (`INTEROP-002`). The document holds what
/// it held before the command.
///
/// No variant quotes the foreign file: each one names a kind, and the thread
/// that met the failure logs its detail (`INTEROP-004`, `BUS-046`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteropError {
    /// The bytes do not read as the format named.
    ParseFailed(FileRefusal),
    /// The file is larger than a conversion accepts.
    TooLarge(Count<Octets>),
    /// The conversion read the file, then stopped before it produced anything.
    /// A safety bound, a failed upload or an empty page each stop it.
    Stopped(StopCause),
}

/// A conversion that produced nothing, and which way it went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InteropFailure {
    pub direction: Direction,
    pub error: InteropError,
}

/// The unit a sliced conversion counts its work in. Each application chooses
/// its own: Toile counts the units of an import batch. The view reads only the
/// ratio, so the unit never reaches the user.
pub enum Steps {}

impl NarrowCount for Steps {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("StepCount");
}

/// How far a sliced conversion got (`INTEROP-008`). The count never passes its
/// total (`INTEROP-010`), so the bar a view draws never overflows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversionProgress {
    direction: Direction,
    done: Count<Steps>,
    total: Count<Steps>,
}

impl ConversionProgress {
    /// The progress of `done` steps out of `total`. A `done` past the total
    /// reads as the total.
    #[must_use]
    pub fn new(direction: Direction, done: Count<Steps>, total: Count<Steps>) -> Self {
        Self {
            direction,
            done: done.min(total),
            total,
        }
    }

    /// The way the file goes.
    #[must_use]
    pub const fn direction(self) -> Direction {
        self.direction
    }

    /// The steps run so far.
    #[must_use]
    pub const fn done(self) -> Count<Steps> {
        self.done
    }

    /// The steps the whole conversion runs.
    #[must_use]
    pub const fn total(self) -> Count<Steps> {
        self.total
    }

    /// The share of the work done, from 0 to 1. A conversion of no step is
    /// done.
    #[must_use]
    pub fn ratio(self) -> f64 {
        if self.total.get() == 0 {
            return 1.0;
        }
        f64::from(self.done.get()) / f64::from(self.total.get())
    }
}

/// A file an export wrote, for the UI thread to hand to the browser. The Logic
/// thread holds the document, so it writes the bytes; the UI thread owns the
/// page, so it starts the download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportedFile {
    /// The name, which `DOCFILE-019` and `DOCFILE-020` hold, with its extension.
    pub filename: ExportFilename,
    pub media_type: MediaType,
    pub data: Payload<FileBytes>,
}

/// The one command shape of import and export (`INTEROP-001`). `I` names a
/// format an application reads, with its options and the bytes. `E` names a
/// format it writes, with its options. An application with no reader yet
/// passes an empty `enum`, and the variant cannot be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InteropRequest<I, E> {
    /// Bring a file into the document, as one undo item.
    Import(I),
    /// Write the document out. It writes nothing into the document.
    Export(E),
}

impl<I, E> InteropRequest<I, E> {
    /// Whether the command can change the document: an import writes, an
    /// export reads (`INTEROP-005`, `INTEROP-006`). The role gate reads it, so
    /// a reader keeps the export and loses the import.
    #[must_use]
    pub const fn is_mutating(&self) -> bool {
        match self {
            Self::Import(_) => true,
            Self::Export(_) => false,
        }
    }

    /// The way the file goes.
    #[must_use]
    pub const fn direction(&self) -> Direction {
        match self {
            Self::Import(_) => Direction::Import,
            Self::Export(_) => Direction::Export,
        }
    }
}

/// The one event shape of import and export (`INTEROP-001`), generic over the
/// constructs of the application that answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InteropAnswer<C> {
    /// An import landed, as one undo item. The report says what it carried
    /// and what it lost.
    ImportCompleted { report: ConversionReport<C> },
    /// An export wrote a file. The report says what the format could not
    /// express.
    ExportReady {
        file: ExportedFile,
        report: ConversionReport<C>,
    },
    /// A sliced conversion ran one more slice.
    Progress(ConversionProgress),
    /// A conversion produced nothing, and the document is as it was.
    Failed(InteropFailure),
}

impl<C> InteropAnswer<C> {
    /// The answer to a conversion that produced nothing.
    #[must_use]
    pub const fn failed(direction: Direction, error: InteropError) -> Self {
        Self::Failed(InteropFailure { direction, error })
    }
}

impl<C: Construct> InteropAnswer<C> {
    /// Whether the user should read the message of this answer as a warning:
    /// a conversion that lost something, or produced nothing.
    #[must_use]
    pub fn is_warning(&self) -> bool {
        match self {
            Self::ImportCompleted { report } | Self::ExportReady { report, .. } => {
                !report.is_lossless()
            }
            Self::Progress(_) => false,
            Self::Failed(_) => true,
        }
    }
}

/// The format that the bytes of a picked file carry. The bytes alone name it,
/// so a renamed file still reaches its reader (`CHROME-433`).
/// A zip package answers by its OpenDocument media type or its Office part
/// names. A document that opens on an HTML root answers `Html`. Any other
/// bytes answer `None`: the caller reads them as its plain text format.
#[must_use]
pub fn sniff(data: &Payload<FileBytes>) -> Option<FileFormat> {
    let bytes = data.as_bytes();
    if bytes.starts_with(b"PK\x03\x04") {
        return sniff_package(data);
    }
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let start = text
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(text.len());
    let head: Vec<u8> = text
        .iter()
        .skip(start)
        .take(14)
        .map(u8::to_ascii_lowercase)
        .collect();
    (head.starts_with(b"<!doctype html") || head.starts_with(b"<html")).then_some(FileFormat::Html)
}

/// The format of a zip package. OpenDocument stores its first entry,
/// `mimetype`, uncompressed, so its value reads in clear after the local
/// header. An Office package names its main part in a local header, and the
/// names are never compressed.
fn sniff_package(data: &Payload<FileBytes>) -> Option<FileFormat> {
    let bytes = data.as_bytes();
    let field = |at: usize| {
        bytes
            .get(at..at + 2)
            .and_then(|b| <[u8; 2]>::try_from(b).ok())
            .map(|b| usize::from(u16::from_le_bytes(b)))
    };
    let (name_len, extra_len) = (field(26)?, field(28)?);
    if bytes.get(30..30 + name_len) == Some(b"mimetype".as_slice()) {
        let value = bytes.get(30 + name_len + extra_len..)?;
        let media = |kind: &[u8]| {
            value
                .strip_prefix(b"application/vnd.oasis.opendocument.".as_slice())
                .is_some_and(|rest| rest.starts_with(kind))
        };
        return if media(b"text") {
            Some(FileFormat::Odt)
        } else if media(b"spreadsheet") {
            Some(FileFormat::Ods)
        } else if media(b"presentation") {
            Some(FileFormat::Odp)
        } else {
            None
        };
    }
    let names = |part: &[u8]| bytes.windows(part.len()).any(|w| w == part);
    if names(b"word/document.xml") {
        Some(FileFormat::Docx)
    } else if names(b"xl/workbook.xml") {
        Some(FileFormat::Xlsx)
    } else if names(b"ppt/presentation.xml") {
        Some(FileFormat::Pptx)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Thing {
        Footnote,
        Html,
        Table,
    }

    impl Construct for Thing {}

    fn import() -> ConversionReport<Thing> {
        ConversionReport::new(Direction::Import, FileFormat::Markdown)
    }

    /// `INTEROP-003`: one construct met twice with one outcome is one entry
    /// with its count, and a second outcome is a second entry.
    #[test]
    fn the_same_construct_twice_is_one_entry_with_its_count() {
        let mut report = import();
        report.record(Thing::Footnote, Outcome::Dropped);
        report.record(Thing::Footnote, Outcome::Dropped);
        report.record(Thing::Footnote, Outcome::Approximated);
        report.record_count(Thing::Html, Outcome::Dropped, Count::new(0));
        assert_eq!(report.entries().len(), 2);
        assert_eq!(report.count(Thing::Footnote, Outcome::Dropped).get(), 2);
        assert_eq!(
            report.count(Thing::Footnote, Outcome::Approximated).get(),
            1
        );
        assert_eq!(report.count(Thing::Html, Outcome::Dropped).get(), 0);
    }

    /// Folding a second report counts each entry once more, in place.
    #[test]
    fn a_report_absorbed_adds_its_counts() {
        let mut first = import();
        first.record(Thing::Footnote, Outcome::Dropped);
        let mut second = import();
        second.record(Thing::Footnote, Outcome::Dropped);
        second.record(Thing::Table, Outcome::Moved);
        first.absorb(second);
        assert_eq!(first.count(Thing::Footnote, Outcome::Dropped).get(), 2);
        assert_eq!(first.count(Thing::Table, Outcome::Moved).get(), 1);
        assert_eq!(first.entries().len(), 2);
    }

    /// `INTEROP-004`: an error names its kind and holds no text of the
    /// file. The type is `Copy`, so no variant can own a `String`.
    #[test]
    fn an_error_names_its_kind_and_holds_no_text() {
        fn copy<T: Copy>(_: T) {}
        let parse = InteropError::ParseFailed(FileRefusal::Malformed);
        copy(parse);
        assert_eq!(
            format!("{parse:?}"),
            "ParseFailed(a part of the file does not read)"
        );
        let stopped = InteropError::Stopped(StopCause::ConverterStopped);
        assert_eq!(format!("{stopped:?}"), "Stopped(ConverterStopped)");
    }

    /// `INTEROP-010`: a progress never counts past its total, and a
    /// conversion of no step reads as done.
    #[test]
    fn a_progress_never_passes_its_total() {
        let progress = ConversionProgress::new(Direction::Import, Count::new(9), Count::new(4));
        assert_eq!(progress.done(), progress.total());
        assert!((progress.ratio() - 1.0).abs() < f64::EPSILON);
        let half = ConversionProgress::new(Direction::Import, Count::new(2), Count::new(4));
        assert!((half.ratio() - 0.5).abs() < f64::EPSILON);
        let empty = ConversionProgress::new(Direction::Export, Count::new(0), Count::new(0));
        assert!((empty.ratio() - 1.0).abs() < f64::EPSILON);
    }

    /// `INTEROP-005`, `INTEROP-006`: an import is a write and an export is
    /// not, whatever the format names.
    #[test]
    fn an_import_writes_and_an_export_reads() {
        let import: InteropRequest<(), ()> = InteropRequest::Import(());
        let export: InteropRequest<(), ()> = InteropRequest::Export(());
        assert!(import.is_mutating());
        assert!(!export.is_mutating());
        assert_eq!(import.direction(), Direction::Import);
        assert_eq!(export.direction(), Direction::Export);
    }

    /// `INTEROP-011`: a failure and a lossy conversion read as a warning, and
    /// a clean import does not.
    #[test]
    fn a_failure_or_a_loss_reads_as_a_warning() {
        let failed: InteropAnswer<Thing> = InteropAnswer::failed(
            Direction::Export,
            InteropError::Stopped(StopCause::NothingToConvert),
        );
        assert!(failed.is_warning());
        assert!(!InteropAnswer::ImportCompleted { report: import() }.is_warning());
        let mut lossy = import();
        lossy.record(Thing::Html, Outcome::Dropped);
        assert!(InteropAnswer::ImportCompleted { report: lossy }.is_warning());
    }

    /// `CHROME-433`: real packages from Word, LibreOffice and pandoc answer
    /// their format, and so do HTML and plain text, whatever their name.
    #[test]
    fn the_bytes_of_a_file_name_its_format() {
        let of = |bytes: &[u8]| sniff(&Payload::<FileBytes>::new(bytes.to_vec()));
        let fixtures: [(&[u8], Option<FileFormat>); 8] = [
            (
                include_bytes!("../../ambre-docx/tests/fixtures/pandoc/headers.docx"),
                Some(FileFormat::Docx),
            ),
            (
                include_bytes!("../../ambre-docx/tests/fixtures/open-xml-sdk/Comment004.docx"),
                Some(FileFormat::Docx),
            ),
            (
                include_bytes!("../../ambre-docx/tests/fixtures/libreoffice/features.docx"),
                Some(FileFormat::Docx),
            ),
            (
                include_bytes!("../../ambre-odt/tests/fixtures/libreoffice/features.odt"),
                Some(FileFormat::Odt),
            ),
            (
                include_bytes!("../../ambre-odt/tests/fixtures/pandoc/inline.odt"),
                Some(FileFormat::Odt),
            ),
            (
                include_bytes!("../../ambre-xlsx/tests/fixtures/generated/trame.xlsx"),
                Some(FileFormat::Xlsx),
            ),
            (
                include_bytes!("../../ambre-xlsx/tests/fixtures/generated/trame.ods"),
                Some(FileFormat::Ods),
            ),
            (
                include_bytes!("../../ambre-pptx/tests/fixtures/generated/libreoffice.pptx"),
                Some(FileFormat::Pptx),
            ),
        ];
        for (i, (bytes, format)) in fixtures.iter().enumerate() {
            assert_eq!(of(bytes), *format, "fixture {i}");
        }
        assert_eq!(
            of(b"\xEF\xBB\xBF\n  <!DOCTYPE html><p>a</p>"),
            Some(FileFormat::Html)
        );
        assert_eq!(of(b"<html lang=\"fr\">"), Some(FileFormat::Html));
        assert_eq!(of(b"# Title\n\n<b>bold</b>"), None);
        assert_eq!(of(b"a,b\n1,2\n"), None);
        assert_eq!(of(b"PK\x03\x04"), None, "a cut package");
        assert_eq!(of(b""), None);
    }
}

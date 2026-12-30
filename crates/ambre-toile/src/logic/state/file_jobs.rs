//! The board files a converter module reads or writes, on the converter
//! thread and never on the Logic thread (`ARCH-129`).
//!
//! [`ToileState::handle_conversion`] owes the module call as a request under
//! a ticket, and changes nothing yet. The Logic dispatcher drains it through
//! [`ToileState::take_file_requests`]. The answer comes back through
//! [`ToileState::handle_file_converted`]. A read then runs its import command
//! in the usual frame, with the drawing or the pixels the module read. A
//! write answers the file.
//!
//! A format that a module reads adds an arm to [`read_conversion`] and to
//! [`read_of`], and nothing else: the mechanism stays one.

use ambre_bus::interop::{Direction, ExportedFile, InteropAnswer, InteropError, InteropRequest};
use ambre_convert::{Conversion, ConvertError, Converted, FileWork};
use ambre_core::Seq;
use kurbo::Point;

use super::ToileState;
use super::foreign_paste::PasteSpot;
use super::import::{ConvertedFile, ReadDeck};
use super::pptx_export::{PPTX_MEDIA_TYPE, PPTX_STEM};
use crate::logic::command::{Request, ToileEvent, ToileOutcome};
use crate::message::{
    ForeignPaste, TextPaste, ToileCommand, ToileExport, ToileImport, ToileImportFormat, ToileReport,
};

/// A file conversion the converter thread runs for this board, until its
/// answer lands. Each variant holds what the answer needs and the module call
/// does not carry.
pub(super) enum ToileFileJob {
    /// The module reads a file of `format`, which lands at `at`. The bytes
    /// travel with the module call alone.
    Read {
        format: ToileImportFormat,
        at: Point,
    },
    /// The module writes the deck as a PowerPoint package. `report` holds
    /// what the board walk approximated and dropped.
    WritePptx { report: Box<ToileReport> },
    /// The module fills the picture of one chart (`CHART-048`).
    WritePicture {
        to: ambre_bus::PictureTarget,
        filename: ambre_client_core::ExportFilename,
    },
    /// The module reads the HTML of a text pasted under the token.
    PastedText(ambre_bus::Token<TextPaste>),
    /// The module reads the HTML of a paste on the bare board. `text` is what
    /// lands when it reads no letter.
    ForeignNote { text: String, spot: PasteSpot },
    /// The module looks for a picture in a pasted page that came with no
    /// text. The page stays, since its letters are read when it holds none.
    ForeignPicture { html: String, spot: PasteSpot },
}

impl ambre_convert::FileJob for ToileFileJob {
    fn work(&self) -> FileWork {
        match self {
            Self::Read { .. } | Self::ForeignNote { .. } | Self::ForeignPicture { .. } => {
                FileWork::Read
            }
            // The board does not change under it.
            Self::WritePptx { .. } | Self::WritePicture { .. } | Self::PastedText(_) => {
                FileWork::Write
            }
        }
    }
}

/// The file conversions of one board on the converter thread.
pub(super) type FileJobs = ambre_convert::FileJobs<Request, ToileFileJob>;

/// The module call that reads a file of `format`, or `None` when no module
/// reads that file. A picture other than WebP is read on the Logic thread, as
/// it came.
fn read_conversion(
    format: &ToileImportFormat,
    data: &ambre_core::Payload<ambre_client_core::FileBytes>,
) -> Option<Conversion> {
    let bound = crate::logic::interop::Limits::default().max_image;
    match format {
        ToileImportFormat::Svg => Some(Conversion::ReadSvg { data: data.clone() }),
        ToileImportFormat::Board => Some(Conversion::ReadBoard { data: data.clone() }),
        ToileImportFormat::Pptx => Some(Conversion::ReadPptx {
            data: data.clone(),
            bound,
        }),
        ToileImportFormat::Odp => Some(Conversion::ReadOdp {
            data: data.clone(),
            bound,
        }),
        ToileImportFormat::Image(_) if ambre_convert::is_webp(data) => {
            Some(Conversion::DecodeWebp { data: data.clone() })
        }
        ToileImportFormat::Image(_) => None,
    }
}

/// Why a read landed nothing, as the import report words it.
pub(super) fn stopped(error: ConvertError) -> InteropError {
    match error {
        ConvertError::Refused(refusal) => InteropError::ParseFailed(refusal),
        e => {
            tracing::warn!("Toile: a conversion stopped: {e}");
            InteropError::Stopped(e.stop_cause())
        }
    }
}

/// What the import of `format` reads from the answer of its module call.
fn read_of(
    format: &ToileImportFormat,
    answer: Result<Converted, ConvertError>,
) -> Option<ConvertedFile> {
    let read = answer.map_err(stopped);
    let malformed = || InteropError::Stopped(ambre_core::StopCause::ConverterAnswered);
    Some(match format {
        ToileImportFormat::Svg => ConvertedFile::Drawing(read.and_then(|c| match c {
            Converted::Svg(tree) => Ok(tree),
            _ => Err(malformed()),
        })),
        ToileImportFormat::Image(_) => ConvertedFile::Picture(read.and_then(|c| match c {
            Converted::Pixels(pixels) => Ok(pixels),
            _ => Err(malformed()),
        })),
        ToileImportFormat::Board => ConvertedFile::Board(read.and_then(|c| match c {
            Converted::Board(bytes) => {
                ambre_convert::boards::decode_board(&bytes).map_err(|_| malformed())
            }
            _ => Err(malformed()),
        })),
        ToileImportFormat::Pptx | ToileImportFormat::Odp => {
            ConvertedFile::Deck(read.and_then(|c| {
                match c {
                    Converted::Deck { deck, thumbs } => ambre_convert::decode_imported_deck(&deck)
                        .map(|deck| ReadDeck { deck, thumbs })
                        .map_err(|_| malformed()),
                    _ => Err(malformed()),
                }
            }))
        }
    })
}

impl ToileState {
    /// The converter family `cmd` waits on, if any. The images module reads
    /// an SVG drawing and a WebP picture, which Main cannot decode. The boards
    /// module reads a Figma or a Miro board. The Office module reads a
    /// presentation and writes a PowerPoint export. The PDF
    /// export waits on the PDF module, which the Logic dispatcher serves
    /// itself.
    #[must_use]
    pub fn conversion_family(cmd: &ToileCommand) -> Option<ambre_core::ConverterFamily> {
        match cmd {
            // A file past the bound loads no module: the import arm refuses
            // it (`INTEROP-029`).
            ToileCommand::Interop(InteropRequest::Import(ToileImport { data, .. }))
                if data.len() > ambre_convert::FILE_MAX_SIZE =>
            {
                None
            }
            ToileCommand::Interop(InteropRequest::Import(ToileImport { format, data, .. })) => {
                read_conversion(format, data).map(|c| c.family())
            }
            ToileCommand::Interop(InteropRequest::Export(ToileExport::Pptx)) => {
                Some(ambre_core::ConverterFamily::Office)
            }
            ToileCommand::ReadPastedText { .. }
            | ToileCommand::PasteForeign {
                content: ForeignPaste::Page { .. },
                ..
            } => Some(ambre_core::ConverterFamily::Markup),
            _ => None,
        }
    }

    /// Serve a command [`Self::conversion_family`] names, once its module is
    /// loaded. The module call runs on the converter thread, never here
    /// (`ARCH-129`). This owes the request and changes nothing yet. A
    /// PowerPoint export walks the board now, so its file holds the board as
    /// the command found it. Any other command is served as
    /// [`handle_command`](Self::handle_command) serves it.
    pub fn handle_conversion(&mut self, cmd: ToileCommand) -> ToileOutcome {
        match cmd {
            ToileCommand::Interop(InteropRequest::Export(ToileExport::Pptx)) => {
                self.ask_pptx_write()
            }
            ToileCommand::ReadPastedText { token, html } => {
                self.file_jobs.ask(
                    ambre_bus::next_request(),
                    Conversion::ReadHtmlBody { html },
                    ToileFileJob::PastedText(token),
                );
                ToileOutcome::display_only(Vec::new())
            }
            ToileCommand::PasteForeign {
                content: ForeignPaste::Page { text, html },
                at,
                correlate,
            } => self.ask_foreign_page(text, html, PasteSpot { at, correlate }),
            ToileCommand::Interop(InteropRequest::Import(ToileImport { format, data, at }))
                if data.len() <= ambre_convert::FILE_MAX_SIZE =>
            {
                match read_conversion(&format, &data) {
                    Some(conversion) => {
                        self.file_jobs.ask(
                            ambre_bus::next_request(),
                            conversion,
                            ToileFileJob::Read { format, at },
                        );
                        ToileOutcome::display_only(Vec::new())
                    }
                    None => self.handle_command(ToileCommand::Interop(InteropRequest::Import(
                        ToileImport { format, data, at },
                    ))),
                }
            }
            other => self.handle_command(other),
        }
    }

    /// The file conversions this board owes the converter thread, drained.
    /// The Logic dispatcher sends each one and never waits for it
    /// (`ARCH-129`).
    pub fn take_file_requests(&mut self) -> Vec<(Seq<Request>, Conversion)> {
        self.file_jobs.take_requests()
    }

    /// What the file conversion under `ticket` does, or `None` when the
    /// ticket is not one of this board's. A read writes the board once it
    /// lands; a write never does.
    #[must_use]
    pub fn file_work(&self, ticket: Seq<Request>) -> Option<FileWork> {
        self.file_jobs.work(ticket)
    }

    /// Land the answer of a file conversion this board asked for, or answer
    /// `None` when the ticket is not one of its own (`ARCH-129`). A read runs
    /// its import command now, in the frame of any command, with what the
    /// module read. A write answers the file, or why there is none.
    pub fn handle_file_converted(
        &mut self,
        ticket: Seq<Request>,
        answer: Result<Converted, ConvertError>,
    ) -> Option<ToileOutcome> {
        Some(match self.file_jobs.land(ticket)? {
            ToileFileJob::Read { format, at } => {
                self.converted = read_of(&format, answer);
                // The bytes left with the module call. The import arm reads
                // what the module read, never the bytes.
                let outcome = self.handle_command(ToileCommand::import(
                    format,
                    ambre_core::Payload::new(Vec::new()),
                    at,
                ));
                self.converted = None;
                outcome
            }
            ToileFileJob::WritePptx { report } => pptx_written(answer, *report),
            ToileFileJob::WritePicture { to, filename } => {
                super::chart_picture::picture_written(answer, to, filename)
            }
            ToileFileJob::ForeignNote { text, spot } => self.land_foreign_note(answer, &text, spot),
            ToileFileJob::ForeignPicture { html, spot } => {
                self.land_foreign_picture(answer, html, spot)
            }
            // The view landed the plain letters already, so a read that
            // failed answers nothing.
            ToileFileJob::PastedText(token) => ToileOutcome::display_only(match answer {
                Ok(Converted::Body(body)) => vec![ToileEvent::PastedText(token, body)],
                _ => Vec::new(),
            }),
        })
    }

    /// Owe the converter thread the write of the deck as a PowerPoint file
    /// (`TOILE-IO-126`). The board walk runs now. A board with no element, or
    /// a deck that does not encode, fails at once with its reason and no file
    /// (`TOILE-IO-128`). Read-only: the outcome carries no update
    /// (`TOILE-IO-127`).
    fn ask_pptx_write(&mut self) -> ToileOutcome {
        let Some(crate::logic::interop::PptxExport { deck, report }) = self.export_pptx_deck()
        else {
            return Self::interop_failed(
                Direction::Export,
                InteropError::Stopped(ambre_core::StopCause::NothingToConvert),
            );
        };
        match ambre_convert::encode_deck(&deck) {
            Ok(deck) => {
                self.file_jobs.ask(
                    ambre_bus::next_request(),
                    Conversion::WritePptx { deck },
                    ToileFileJob::WritePptx {
                        report: Box::new(report),
                    },
                );
                ToileOutcome::display_only(Vec::new())
            }
            Err(e) => {
                tracing::warn!("Toile: the PowerPoint export stopped: {e}");
                Self::interop_failed(Direction::Export, InteropError::Stopped(e.stop_cause()))
            }
        }
    }
}

/// The answer to a PowerPoint export once the module wrote the package. It is
/// one [`InteropAnswer::ExportReady`] the UI thread saves and reports
/// (`TOILE-IO-126`), or why there is none (`TOILE-IO-128`). The report is the
/// map's: the writer carries every item it receives (`TOILE-IO-125`).
fn pptx_written(answer: Result<Converted, ConvertError>, report: ToileReport) -> ToileOutcome {
    let written = match answer {
        Ok(Converted::File(data)) => Ok(data),
        Ok(_) => Err(ambre_core::StopCause::ConverterAnswered),
        Err(e) => {
            tracing::warn!("Toile: the PowerPoint export stopped: {e}");
            Err(e.stop_cause())
        }
    };
    match written {
        Ok(data) => {
            ToileOutcome::display_only(vec![ToileEvent::Interop(InteropAnswer::ExportReady {
                file: ExportedFile {
                    filename: ambre_client_core::ExportFilename::named(
                        PPTX_STEM,
                        ambre_client_core::ExportExtension::Pptx,
                    ),
                    media_type: ambre_core::MediaType::from(PPTX_MEDIA_TYPE),
                    data,
                },
                report,
            })])
        }
        Err(cause) => ToileState::interop_failed(Direction::Export, InteropError::Stopped(cause)),
    }
}

#[cfg(test)]
impl ToileState {
    /// Serve `cmd` as the Logic dispatcher and the converter thread do. The
    /// host links the module of its family in place. This owes the call, runs
    /// it and lands the answer. The outcome of the command comes first.
    pub(crate) fn handle_converted(&mut self, cmd: ToileCommand) -> ToileOutcome {
        let mut outcome = self.handle_conversion(cmd);
        // A landing may owe a second read.
        let mut owed: std::collections::VecDeque<_> = self.take_file_requests().into();
        while let Some((ticket, conversion)) = owed.pop_front() {
            let answer = match ambre_convert::Converter::load(
                conversion.family(),
                &ambre_core::Payload::new(Vec::new()),
            ) {
                Ok(converter) => converter.convert(&conversion),
                Err(e) => panic!("the host links the module: {e}"),
            };
            if let Some(landed) = self.handle_file_converted(ticket, answer) {
                outcome.display.extend(landed.display);
                outcome.update = landed.update.or(outcome.update);
                outcome.ephemeral = landed.ephemeral.or(outcome.ephemeral);
                outcome.requests.extend(landed.requests);
            }
            owed.extend(self.take_file_requests());
        }
        self.answer_decode(outcome)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "file_jobs_tests.rs"]
mod tests;

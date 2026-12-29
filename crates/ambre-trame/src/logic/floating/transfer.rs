//! The picture files of a whole workbook, on their way into it or out of it.
//!
//! An export asks for the files it lacks, and is written once each request
//! answered. An import stores the files it read, and is written once each
//! has its address. A file that does not come costs its picture alone, and
//! the report counts it.

use ambre_bus::RestEvent;
use ambre_bus::interop::Direction;
use ambre_bus::{MediaRequest, Request};
use ambre_convert::picture::{self, PictureShown};
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{ContentHash, Count, MediaBytes, Octets, Orientation, Payload, Seq, Validated};
use ambre_xlsx::book::{Book, BookBody};
use ambre_xlsx::picture::{MediaSlot, PictureFile};
use ambre_xlsx::report::{Outcome, Report as XlReport, XlsxConstruct};

use super::record::Body;
use crate::logic::hash::HashMap;
use crate::logic::interop::FileJob;
use crate::logic::print::PrintAsk;
use crate::logic::xlsx::{ImportPace, SheetFile, failed};
use crate::logic::{TrameOutcome, TrameState};
use crate::message::TrameReport;

/// The encoded picture bytes one export holds (`ambre-spec-budgets.md
/// section 6`). A picture past it is left out, and the report counts it.
const EXPORT_BYTES_CAP: Count<Octets> = Count::new(32 * 1024 * 1024);

/// The place of `address` in `addresses`, which names each file once. It is
/// added when it is new.
pub(in crate::logic) fn slot_of(
    addresses: &mut IdxVec<MediaSlot, Validated<ContentHash>>,
    address: &Validated<ContentHash>,
) -> Pos<MediaSlot> {
    let held = addresses.iter_enumerated().find(|(_, one)| *one == address);
    match held.map(|(slot, _)| slot) {
        Some(slot) => slot,
        None => addresses.push(address.clone()),
    }
}

/// The files a printed page draws, by their addresses.
pub(in crate::logic) type PrintedFiles = HashMap<Validated<ContentHash>, PictureShown>;

/// A workbook whose cells are read, and whose pictures wait for their files.
pub(in crate::logic) struct BookExport {
    pub(in crate::logic) book: Book,
    pub(in crate::logic) file: SheetFile,
    pub(in crate::logic) filename: ambre_client_core::ExportFilename,
    pub(in crate::logic) report: TrameReport,
}

/// What is written once the files came.
pub(in crate::logic) enum Export {
    /// The cells left at the command, so an edit made since is not in it.
    Book(Box<BookExport>),
    /// The pages are drawn once the files came, on the sheet as it then is.
    Print(PrintAsk),
}

/// One file of an export.
struct Fetched {
    /// The download that brings it, `None` once it answered.
    request: Option<Seq<Request>>,
    address: Validated<ContentHash>,
    data: Option<Payload<MediaBytes>>,
}

/// An export whose files are on their way.
pub(super) struct Fetching {
    files: IdxVec<MediaSlot, Fetched>,
    held: Count<Octets>,
    export: Export,
}

/// One file of an import.
struct Uploaded {
    /// The upload that stores it, `None` once it answered.
    request: Option<Seq<Request>>,
    address: Option<Validated<ContentHash>>,
    /// The file cannot hold the turn its workbook states, so it shows upright.
    upright: bool,
}

/// A workbook read from a file, whose pictures are being stored. Nothing is
/// written until every upload answered, so the import is one step of the
/// history.
pub(super) struct Importing {
    files: IdxVec<MediaSlot, Uploaded>,
    book: Box<Book>,
    report: XlReport,
    file: SheetFile,
}

/// The stored picture `data` as a workbook holds it: its turn beside it, and
/// out of its file.
fn written(data: &Payload<MediaBytes>) -> Option<PictureFile> {
    let turn = picture::orientation_of(data);
    let bytes = match turn {
        Orientation::Upright => data.clone(),
        _ => picture::turned(data, Orientation::Upright).ok()?,
    };
    Some(PictureFile {
        bytes: bytes.into_role(),
        turn,
    })
}

impl TrameState {
    /// Write `export` once the file of each of `addresses` came. One that
    /// shows no picture is written now.
    pub(in crate::logic) fn fetch_files(
        &mut self,
        addresses: IdxVec<MediaSlot, Validated<ContentHash>>,
        export: Export,
    ) -> TrameOutcome {
        if addresses.is_empty() {
            return self.write_export(IdxVec::new(), export);
        }
        let mut files = IdxVec::new();
        for address in addresses {
            let id = ambre_bus::next_request();
            self.pictures.requests.push(MediaRequest::Download {
                id,
                content_hash: address.clone(),
            });
            files.push(Fetched {
                request: Some(id),
                address,
                data: None,
            });
        }
        self.pictures.exports.push(Fetching {
            files,
            held: Count::ZERO,
            export,
        });
        TrameOutcome::display_only(Vec::new())
    }

    /// The download `id` answered `data`, `None` when it failed. `None` as the
    /// answer is an id no export asked under.
    pub(super) fn file_fetched(
        &mut self,
        id: Seq<Request>,
        data: Option<&Payload<MediaBytes>>,
    ) -> Option<TrameOutcome> {
        let exports = &mut self.pictures.exports;
        let at = exports
            .iter()
            .position(|export| export.files.iter().any(|file| file.request == Some(id)))?;
        let fetching = exports.get_mut(at)?;
        for file in &mut fetching.files {
            if file.request != Some(id) {
                continue;
            }
            file.request = None;
            let data = data.filter(|data| fetching.held.plus(data.len()) <= EXPORT_BYTES_CAP);
            if let Some(data) = data {
                fetching.held = fetching.held.plus(data.len());
                file.data = Some(data.clone());
            }
        }
        if fetching.files.iter().any(|file| file.request.is_some()) {
            return Some(TrameOutcome::display_only(Vec::new()));
        }
        let Fetching { files, export, .. } = exports.remove(at);
        Some(self.write_export(files, export))
    }

    /// Owe the converter thread the write of `export`, or the Logic thread
    /// its pages.
    fn write_export(&mut self, files: IdxVec<MediaSlot, Fetched>, export: Export) -> TrameOutcome {
        match export {
            Export::Book(export) => {
                let BookExport {
                    mut book,
                    file,
                    filename,
                    report,
                } = *export;
                let media = files.into_iter().map(|file| file.data);
                book.media = media.map(|data| written(&data?)).collect();
                let bytes = match ambre_convert::encode_workbook(&book) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        let error =
                            crate::logic::interop::converter_error(Direction::Export, &error);
                        return failed(Direction::Export, error);
                    }
                };
                self.file_jobs.ask(
                    ambre_bus::next_request(),
                    file.write(bytes),
                    FileJob::WriteWorkbook {
                        file,
                        filename,
                        report: Box::new(report),
                    },
                );
            }
            Export::Print(ask) => {
                let shown = files.into_iter().filter_map(|file| {
                    let printed = picture::printed(&file.data?)?;
                    Some((file.address, PictureShown::Printed(printed.into())))
                });
                self.prints.push_back((ask, shown.collect()));
            }
        }
        TrameOutcome::display_only(Vec::new())
    }

    /// The address of each picture file the active sheet shows.
    pub(in crate::logic) fn sheet_pictures(&self) -> IdxVec<MediaSlot, Validated<ContentHash>> {
        let mut addresses = IdxVec::new();
        for (_, record) in self.floating_records(&self.active_sheet) {
            if let Body::Picture(picture) = &record.body
                && let Some(address) = &picture.address
            {
                slot_of(&mut addresses, address);
            }
        }
        addresses
    }

    /// Store the pictures of `book`, without their metadata, then write it. One
    /// that holds none is written now. A file this build does not read is not
    /// stored.
    pub(in crate::logic) fn store_book(
        &mut self,
        mut book: Box<Book>,
        report: XlReport,
        file: SheetFile,
        pace: ImportPace,
    ) -> TrameOutcome {
        let mut files = IdxVec::new();
        for data in std::mem::take(&mut book.media) {
            let mut upright = false;
            let data = data.and_then(|PictureFile { bytes, turn }| {
                let data: Payload<MediaBytes> = bytes.into_role();
                picture::native_size(&data).ok()?;
                let data = picture::turned(&data, turn).ok()?;
                upright = picture::orientation_of(&data) != turn;
                Some(data)
            });
            let request = data.map(|data| {
                let id = ambre_bus::next_request();
                self.pictures
                    .requests
                    .push(MediaRequest::Upload { id, data });
                id
            });
            files.push(Uploaded {
                request,
                address: None,
                upright,
            });
        }
        let importing = Importing {
            files,
            book,
            report,
            file,
        };
        if importing.files.iter().any(|file| file.request.is_some()) {
            self.pictures.imports.push(importing);
            return TrameOutcome::display_only(Vec::new());
        }
        self.write_import(importing, pace)
    }

    /// The upload `id` answered `address`, `None` when it stored nothing. `None`
    /// as the answer is an id no import asked under.
    pub(super) fn file_uploaded(
        &mut self,
        id: Seq<Request>,
        answer: Option<&RestEvent>,
    ) -> Option<TrameOutcome> {
        let imports = &mut self.pictures.imports;
        let at = imports
            .iter()
            .position(|import| import.files.iter().any(|file| file.request == Some(id)))?;
        let files = &mut imports.get_mut(at)?.files;
        for file in &mut *files {
            if file.request == Some(id) {
                file.request = None;
                if let Some(RestEvent::MediaUploaded { content_hash, .. }) = answer {
                    file.address = Some(content_hash.clone());
                }
            }
        }
        if files.iter().any(|file| file.request.is_some()) {
            return Some(TrameOutcome::display_only(Vec::new()));
        }
        let importing = imports.remove(at);
        // No command carries this write, so it sets the frame of one.
        self.engine.changed.clear();
        let settled = self.settle_xlsx();
        self.seal_history();
        let outcome = self.write_import(importing, ImportPace::Slice);
        let outcome = self.carry_settled(settled, outcome);
        Some(self.follow_import(outcome))
    }

    fn write_import(&mut self, importing: Importing, pace: ImportPace) -> TrameOutcome {
        let Importing {
            files,
            book,
            mut report,
            file,
        } = importing;
        let objects = book.sheets.iter().flat_map(|sheet| &sheet.floating);
        for object in objects {
            let BookBody::Picture(slot) = object.body else {
                continue;
            };
            match files.get(slot) {
                Some(Uploaded {
                    address: Some(_),
                    upright,
                    ..
                }) => {
                    if *upright {
                        report.settle(XlsxConstruct::Picture, Outcome::Approximated);
                    }
                }
                _ => report.lose(XlsxConstruct::Picture),
            }
        }
        let stored: IdxVec<MediaSlot, Option<Validated<ContentHash>>> =
            files.into_iter().map(|file| file.address).collect();
        self.open_import(&book, &report, &stored, file, pace)
    }

    /// Whether the answer of the request `id` writes the workbook: it is the
    /// last one a gesture or an import waits for.
    #[must_use]
    pub fn media_lands(&self, id: Seq<Request>) -> bool {
        let last = |requests: &mut dyn Iterator<Item = Option<Seq<Request>>>| {
            requests.flatten().all(|request| request == id)
        };
        let gestures = self.pictures.storing.iter();
        let mut gestures = gestures.map(|one| one.pictures.iter().map(|picture| picture.request));
        let mut imports = self.pictures.imports.iter();
        gestures.any(|mut asked| asked.clone().any(|one| one == Some(id)) && last(&mut asked))
            || imports.any(|import| {
                let mut asked = import.files.iter().map(|file| file.request);
                asked.clone().any(|one| one == Some(id)) && last(&mut asked)
            })
    }
}

/// The unit tests of the pictures of a file.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "transfer_tests.rs"]
mod tests;

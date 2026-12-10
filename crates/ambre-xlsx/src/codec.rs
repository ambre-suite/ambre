//! The four entries of the crate: the xlsx and the OpenDocument readers and
//! writers, and what each produced.

#[cfg(feature = "codec")]
use ambre_client_core::FileBytes;
#[cfg(feature = "codec")]
use ambre_core::Payload;

use crate::read::{self};
use crate::write::{self};
use crate::{Report, Workbook, XlsxError, ods};

#[cfg(feature = "codec")]
/// What a read produced: the workbook, and what it carried and lost.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub workbook: Workbook,
    pub report: Report,
}

#[cfg(feature = "codec")]
/// What a write produced: the file, and what it carried and approximated.
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    pub bytes: Payload<FileBytes>,
    pub report: Report,
}

#[cfg(feature = "codec")]
/// Read the workbook `bytes` hold.
///
/// # Errors
///
/// [`XlsxError`] when the bytes hold no workbook a reader can read. That is
/// no zip archive, a compound file, or a package without a workbook or a
/// worksheet. A malformed part and a workbook past [`MAX_CELLS`](crate::MAX_CELLS) fail too.
pub fn read(bytes: &Payload<FileBytes>) -> Result<Imported, XlsxError> {
    read::read(bytes)
}

#[cfg(feature = "codec")]
/// Write `workbook` as an xlsx file.
///
/// # Errors
///
/// [`XlsxError::NoSheet`] for a workbook without a sheet, and
/// [`XlsxError::DuplicateSheetName`] for two sheets of one name.
pub fn write(workbook: &Workbook) -> Result<Exported, XlsxError> {
    write::write(workbook)
}

#[cfg(feature = "codec")]
/// Read the OpenDocument spreadsheet `bytes` hold, into the workbook and the
/// report an xlsx file of the same content reads into.
///
/// # Errors
///
/// [`XlsxError`] when the bytes hold no spreadsheet a reader can read. That
/// is no zip archive, a compound file, another kind of document, or a
/// package without its content part or a table. A malformed part and a
/// spreadsheet past [`MAX_CELLS`](crate::MAX_CELLS) fail too.
pub fn read_ods(bytes: &Payload<FileBytes>) -> Result<Imported, XlsxError> {
    ods::read(bytes)
}

#[cfg(feature = "codec")]
/// Write `workbook` as an OpenDocument spreadsheet.
///
/// # Errors
///
/// [`XlsxError::NoSheet`] for a workbook without a sheet, and
/// [`XlsxError::DuplicateSheetName`] for two sheets of one name.
pub fn write_ods(workbook: &Workbook) -> Result<Exported, XlsxError> {
    ods::write(workbook)
}

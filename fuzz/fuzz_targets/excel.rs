//! Any XML a workbook carries, in any of its parts, read to a model or to a
//! typed error: an Excel file, then an OpenDocument spreadsheet. The bytes
//! replace one part of a valid package, so they reach the XML readers past
//! the zip layer (audit `AI-02`).
#![no_main]

#[path = "common/archive.rs"]
mod archive;

use ambre_client_core::FileBytes;
use ambre_core::Payload;
use libfuzzer_sys::fuzz_target;

/// An Excel file with styles, shared strings and one sheet.
const XLSX: &[u8] = include_bytes!("../../crates/ambre-xlsx/tests/fixtures/calamine/styles.xlsx");

/// An OpenDocument spreadsheet Trame wrote.
const ODS: &[u8] = include_bytes!("../../crates/ambre-xlsx/tests/fixtures/generated/trame.ods");

fuzz_target!(|data: &[u8]| {
    if let Some(file) = archive::swap_part(XLSX, data) {
        let _ = ambre_xlsx::read(&Payload::<FileBytes>::new(file));
    }
    if let Some(file) = archive::swap_part(ODS, data) {
        let _ = ambre_xlsx::read_ods(&Payload::<FileBytes>::new(file));
    }
});

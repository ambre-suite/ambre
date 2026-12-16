//! Any XML a Word file carries, in any of its parts, read to a model or to a
//! typed error. The bytes replace one part of a valid package, so they reach
//! the XML readers past the zip layer (audit `AI-02`).
#![no_main]

#[path = "common/archive.rs"]
mod archive;

use libfuzzer_sys::fuzz_target;

/// A Word file LibreOffice saved: a body, styles, notes, comments and lists.
const SEED: &[u8] =
    include_bytes!("../../crates/ambre-docx/tests/fixtures/libreoffice/features.docx");

fuzz_target!(|data: &[u8]| {
    if let Some(file) = archive::swap_part(SEED, data) {
        let _ = ambre_docx::read(&file);
    }
});

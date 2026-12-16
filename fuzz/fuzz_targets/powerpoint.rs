//! Any XML a PowerPoint file carries, in any of its parts, read to a deck or
//! to a typed error. The bytes replace one part of a valid package, so they
//! reach the XML readers past the zip layer (audit `AI-02`).
#![no_main]

#[path = "common/archive.rs"]
mod archive;

use libfuzzer_sys::fuzz_target;

/// A deck with masters, layouts, shapes, a table and pictures.
const SEED: &[u8] =
    include_bytes!("../../crates/ambre-pptx/tests/fixtures/generated/features.pptx");

fuzz_target!(|data: &[u8]| {
    if let Some(file) = archive::swap_part(SEED, data) {
        let _ = ambre_pptx::read(&file);
    }
});

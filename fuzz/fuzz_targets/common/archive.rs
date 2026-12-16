//! The structure-aware input of the office codec targets: a valid archive
//! with one of its XML parts replaced by the fuzzed bytes. Raw bytes rarely
//! pass the zip layer, so the reader past it would see no input at all
//! (audit `AI-02`).

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Whether a reader parses the entry `name` as XML: a part or the
/// relationships of one.
fn is_xml(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".rels")
}

/// `seed` with one of its XML entries replaced by `data` past its first
/// byte, which picks the entry. Every other entry is copied as it was, in
/// its place and with its compression, so an OpenDocument `mimetype` stays
/// first and stored. `None` when `data` is empty or the seed holds no XML.
pub fn swap_part(seed: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let (&pick, xml) = data.split_first()?;
    let mut archive = ZipArchive::new(Cursor::new(seed)).ok()?;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok().map(|name| name.into_owned()))
        .collect();
    let xml_names: Vec<&String> = names.iter().filter(|name| is_xml(name)).collect();
    let target = (*xml_names.get(usize::from(pick) % xml_names.len().max(1))?).clone();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).ok()?;
        let name = entry.name().ok()?.into_owned();
        let method = entry.compression();
        let options = SimpleFileOptions::default().compression_method(method);
        if entry.is_dir() {
            out.add_directory(name, options).ok()?;
            continue;
        }
        out.start_file(name.as_str(), options).ok()?;
        if name == target {
            out.write_all(xml).ok()?;
        } else {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).ok()?;
            out.write_all(&bytes).ok()?;
        }
    }
    Some(out.finish().ok()?.into_inner())
}

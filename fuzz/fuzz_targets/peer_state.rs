//! A document state a peer writes, read by the logic of each application.
//! The bytes are a program of writes on a peer's Loro document: maps, lists,
//! texts and trees nested under the names the schemas use, with numbers that
//! are huge, negative or not finite. The peer's updates then reach a Prose,
//! a Trame, a Toile and a Murmure state as a remote delta does, and each
//! derives what it shows. The `fuzz` recipe runs it under a memory and a time limit, so a
//! state that costs what its writer chooses fails the run, as a crash does.
#![no_main]

use ambre_core::{DeltaBytes, Payload};
use libfuzzer_sys::fuzz_target;
use loro::{LoroDoc, LoroList, LoroMap, LoroText, LoroValue};

/// The names the schemas of the applications give their roots and fields,
/// and a few they do not: a writer names any key.
const NAMES: &[&str] = &[
    "elements",
    "layers",
    "media",
    "comments",
    "connectors",
    "board",
    "meta",
    "blocks",
    "annots",
    "styles",
    "sheets",
    "sheet_order",
    "cells_s0",
    "merges_s0",
    "col_widths",
    "row_heights",
    "messages",
    "reactions",
    "replies",
    "x",
    "y",
    "w",
    "h",
    "rot",
    "path",
    "points",
    "style",
    "kind",
    "children",
    "body",
    "hash",
    "thumb",
    "ref",
    "b",
    "i",
    "u",
    "level",
    "merged",
    "attrs",
    "t",
    "s0",
    "{1|A}",
    "{2|B}",
    "",
    "zz",
];

/// The numbers a writer stores to find a bound no reader holds.
const NUMBERS: &[f64] = &[
    0.0,
    1.0,
    -1.0,
    1e300,
    -1e300,
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    4096.0,
    1e9,
];

/// The bytes of the program, read one at a time; a program that runs out
/// stops.
struct Program<'a> {
    bytes: &'a [u8],
}

impl Program<'_> {
    fn next(&mut self) -> Option<u8> {
        let (&first, rest) = self.bytes.split_first()?;
        self.bytes = rest;
        Some(first)
    }

    fn name(&mut self) -> &'static str {
        let at = usize::from(self.next().unwrap_or(0));
        NAMES[at % NAMES.len()]
    }

    /// A name for a root container. The program writes through the API of
    /// Loro, which panics on an empty root name in the writer's own process:
    /// the empty name stays a key of a map alone.
    fn root_name(&mut self) -> &'static str {
        match self.name() {
            "" => "zz",
            name => name,
        }
    }

    fn value(&mut self) -> LoroValue {
        match self.next().unwrap_or(0) % 5 {
            0 => LoroValue::Double(NUMBERS[usize::from(self.next().unwrap_or(0)) % NUMBERS.len()]),
            1 => LoroValue::I64(
                i64::from(self.next().unwrap_or(0)) << (self.next().unwrap_or(0) % 56),
            ),
            2 => LoroValue::String(
                self.name()
                    .repeat(usize::from(self.next().unwrap_or(1)))
                    .into(),
            ),
            3 => LoroValue::Binary(
                vec![self.next().unwrap_or(0); usize::from(self.next().unwrap_or(0))].into(),
            ),
            _ => LoroValue::Bool(self.next().unwrap_or(0) % 2 == 0),
        }
    }
}

/// Write the program into `map`, nesting a container while the program asks
/// for one, at most `depth` deep.
fn write_map(program: &mut Program<'_>, map: &LoroMap, depth: u8) {
    while let Some(op) = program.next() {
        let key = program.name();
        match op % 6 {
            0 if depth > 0 => {
                if let Ok(child) = map.insert_container(key, LoroMap::new()) {
                    write_map(program, &child, depth - 1);
                }
            }
            1 => {
                if let Ok(list) = map.insert_container(key, LoroList::new()) {
                    for _ in 0..program.next().unwrap_or(0) % 16 {
                        let _ = list.push(program.value());
                    }
                }
            }
            2 => {
                if let Ok(text) = map.insert_container(key, LoroText::new()) {
                    let body = program
                        .name()
                        .repeat(usize::from(program.next().unwrap_or(1)));
                    let _ = text.insert(0, &body);
                    let len = text.len_unicode();
                    if len > 0 {
                        let _ = text.mark(0..len, program.name(), program.value());
                    }
                }
            }
            3 if depth == 0 => return,
            _ => {
                let _ = map.insert(key, program.value());
            }
        }
    }
}

/// A peer's document written by `data`: a few roots, then a chain of
/// nested blocks in the tree the documents keep.
fn peer_updates(data: &[u8]) -> Vec<u8> {
    let doc = LoroDoc::new();
    let _ = doc.set_peer_id(7);
    let mut program = Program { bytes: data };
    let roots = program.next().unwrap_or(1) % 4 + 1;
    for _ in 0..roots {
        let root = doc.get_map(program.root_name());
        write_map(&mut program, &root, 6);
    }
    let tree = doc.get_tree("blocks");
    let mut parent = None;
    for _ in 0..program.next().unwrap_or(0) {
        let Ok(node) = tree.create(parent) else {
            break;
        };
        if let Ok(meta) = tree.get_meta(node) {
            let _ = meta.insert("t", program.value());
        }
        parent = Some(node);
    }
    doc.commit();
    doc.export(loro::ExportMode::all_updates())
        .unwrap_or_default()
}

fuzz_target!(|data: &[u8]| {
    let delta = Payload::<DeltaBytes>::new(peer_updates(data));

    if let Some(mut prose) = ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(1)) {
        let _ = prose.apply_remote(&delta);
        let _ = prose.paginate(&[]);
    }

    let mut trame = ambre_trame::TrameState::new();
    let _ = trame.apply_remote(&delta);

    let mut toile = ambre_toile::ToileState::new();
    let _ = toile.apply_remote(&delta);
    let _ = toile.handle_command(ambre_toile::ToileCommand::SetViewport(Default::default()));

    let channel = ambre_core::id::Id::<ambre_core::id::Channel>::mint();
    let now = ambre_core::Instant::<ambre_core::Authored>::new(1_700_000_000_000);
    if let Ok(mut murmure) =
        ambre_murmure::ChannelState::create(channel, ambre_murmure::ChannelType::Public, None, now)
    {
        for document in murmure.document_ids() {
            let _ = murmure.apply_remote(document, ambre_core::LoroPayloadRef::Delta(&delta));
        }
        let _ = murmure.messages(murmure.active_id());
    }
});

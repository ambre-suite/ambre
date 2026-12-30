//! The schema shape belt: the key set and the value types a build writes,
//! frozen per `SCHEMA_VERSION` (`SCHEMA-018`).
//!
//! A shape is the workbook with every value removed: one line per reachable
//! path, each naming the type the value under it holds. Adding a key, dropping
//! one, or changing an `i64` into an `f64` moves a line; changing a cell from
//! `"a"` to `"b"` does not. The frozen text is therefore a diff a reviewer
//! reads, and a build that writes a new shape under an unchanged
//! `SCHEMA_VERSION` turns red.
//!
//! **Two segments collapse.** A per-sheet container carries its sheet's id in
//! its own name. A register keyed by a stable id pair carries peer ids in its
//! keys. A shape that kept either would differ between two runs of the same
//! build, so both become [`ANY`].
//!
//! **The binary registers.** Two of them hold a `postcard` blob rather than a
//! scalar. `postcard` decodes a blob whole: a field added, dropped, reordered
//! or retyped changes what the bytes mean. `binary` alone would say
//! nothing about that, so the shape also carries the encoding of one canonical
//! value per blob, as hex. The layout is then frozen with the rest, and a
//! layout change moves a line.
//!
//! **What holds the freeze honest.** A shape is only as wide as the scenario
//! that builds it. A key no command reaches leaves no line, so dropping it
//! would go unnoticed. [`every_declared_key_appears_in_the_shape`] closes that
//! gap: it walks the name enums of `schema.rs`, and demands a line for every key
//! and every per-sheet container it declares.
//!
//! **What it cannot hold.** A value whose meaning moves under an unchanged key
//! and an unchanged type leaves the shape identical (`SCHEMA-017`). That half
//! is the reading belt's, in `schema_reading.rs`, over this same scenario.

use crate::logic::document::schema::{
    MIGRATIONS, SCHEMA_VERSION, SheetContainer, SheetRoot, default_sheet,
};
use crate::logic::styles::StyleRecord;
use crate::message::{CellFormat, CellStyle};
use ambre_core::crdt::CrdtName;
use ambre_core::schema::{migration_peer, step_fingerprint};
use loro::{ExportMode, LoroDoc};

/// The layout of each binary register.
mod layouts;
/// The steps of the schema migrations, checked against what each version froze.
mod migration;
/// The shape of a workbook, its frozen copies and its walk.
mod shape;

pub(in crate::logic) use shape::workbook_of_every_key;
pub(super) use shape::{
    ANY, canonical_root, declared_keys, declared_sheet_prefixes, key_segment,
    keys_are_schema_words, section_of,
};

use shape::STEPS;

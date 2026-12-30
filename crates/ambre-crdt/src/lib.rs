//! The map handles of a Loro document, typed by the keys of one schema.
//!
//! [`Fields<K>`] wraps a live `LoroMap`, and [`FieldValues<'_, K>`] a map read
//! whole as a deep value. Each takes a key of the schema `K` and no other type.
//! The stored spelling reaches Loro inside the handle and nowhere else.
//!
//! The handles are generic over their key, so one definition serves every
//! application. They live outside `ambre-core` because that crate links no
//! CRDT: the relay links it, and the relay never reads a document (`ZK-004`).
//! `deny.toml` names the crates that may link Loro, this one among them.

#![forbid(unsafe_code)]

/// The user each authored field of a document binds to.
pub mod authored;
/// The typed map handles: [`Fields`] and [`FieldValues`].
mod fields;
/// One undo history for every application, each commit recording its inverse.
pub mod history;
/// The relay's numbers of a document's deltas against their versions.
pub mod ledger;
/// Whether two documents hold the same operations of one session.
pub mod operations;
/// What a document shows now, written anew into another.
pub mod replant;
/// A document written back to what it showed at an earlier version.
pub mod rewind;
/// Whether the session that hid a part of a document still runs.
pub mod session;
/// The schema version register, and the last version a build wrote in it.
pub mod version;
/// The versions a document keeps, each one a marker over its history.
pub mod versions;

pub use fields::{FieldValues, Fields};

/// The tests of the typed map handles.
#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

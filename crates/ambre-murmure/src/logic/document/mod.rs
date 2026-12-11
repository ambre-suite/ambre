//! The CRDT documents of Murmure as they persist: the container names, the
//! keys, the values they hold and the version gate
//! (`ambre-spec-murmure-schema.md`).

/// The persisted shape of a Murmure document.
pub mod schema;

/// The frozen readings of each stored value, per schema version.
#[cfg(test)]
#[path = "schema_reading_tests.rs"]
mod schema_reading;
/// The frozen key set and value types, per schema version.
#[cfg(test)]
#[path = "schema_shape_tests.rs"]
mod schema_shape;

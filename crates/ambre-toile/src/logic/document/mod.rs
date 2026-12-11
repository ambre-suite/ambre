//! The CRDT document of a Toile board: the value types its containers hold,
//! and the persisted schema version with its migration registry
//! (`ambre-spec-toile-schema.md`).

/// The persisted schema version and its migration registry.
pub mod schema;
/// The value types of the board document.
pub mod values;

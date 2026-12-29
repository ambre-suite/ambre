//! The CRDT document of a Toile board: the value types its containers hold,
//! and the persisted schema version with its migration registry
//! (`ambre-spec-toile-schema.md`).

/// The marks that hold the looks of a body.
pub(crate) mod body_marks;
/// The settings and the values of a chart.
pub(crate) mod chart;
/// The layout rule of a frame, one key per field.
pub(crate) mod layout_keys;
/// The persisted schema version and its migration registry.
pub mod schema;
/// The style of an element or of an arrow, one key per field.
pub(crate) mod style_keys;
/// The value types of the board document.
pub mod values;

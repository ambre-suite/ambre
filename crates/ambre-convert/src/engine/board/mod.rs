//! The board reader of the boards module: a Figma or a Miro export to its
//! board (`crate::boards`).
//!
//! Each export is the JSON of a documented REST answer, read here into the
//! tree of the module's own JSON reader (`super::json`). The two tools write many optional keys. A key the
//! reader does not know is no error: the reader takes what it maps, and names
//! the rest in the board's losses. The JSON reader caps its nesting at 128,
//! so a hostile file never grows the module's stack through the parser.

/// The Figma reader.
mod figma;
/// The Miro reader.
mod miro;
/// The entry point that tells the two exports apart, and the arena both fill.
mod read;
/// The values both readers share.
mod values;

pub(super) use read::read;

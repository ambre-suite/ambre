// ambre-trame/src/logic/structural/mod.rs
// Row/column insert/delete, axis purge, structural reseed
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

/// The insert of one line or of several.
mod insert;
/// The delete and the purge of a line, and the structural reseed.
mod lines;

pub(super) use insert::InsertSide;
pub(super) use lines::{Walk, may_qualify};

#[cfg(test)]
pub(super) use lines::StructuralPath;

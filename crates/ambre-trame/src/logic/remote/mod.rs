// ambre-trame/src/logic/remote/mod.rs
// The remote apply, carried by what the import changed (`TRAME-282`)
//
// Part of the `TrameState` impl. Submodule of `logic`, so it reaches the
// private fields and helpers of the parent module through `use super::*`.
//
// A subscription notes what every import writes, container by container. The
// tail of a remote batch reads that note and carries the engine. The cells the
// batch wrote compile again. A structural edit of the sheet on screen goes
// through the carried structural step. Whatever the note cannot place falls
// back to the full reseed (`ambre-spec-trame-engine.md section 3.F`).

/// The remote apply of a delta, carried by what its import changed.
mod apply;
/// The cells a remote batch moved, removed or added.
mod batch;
/// The flags the note of an import and the carried step read.
mod flags;

pub(super) use apply::{ImportSink, Imported, watch};
pub(super) use flags::{Lines, LocalNote, Readers};

#[cfg(test)]
pub(super) use flags::RemotePath;

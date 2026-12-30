//! `ToileState` -- the per-document Toile engine (Logic thread side,).
//!
//! Owns the single-board `LoroDoc`, the derived `SpatialIndex` and the bounds /
//! layers caches. It turns typed [`ToileCommand`]s into a [`ToileOutcome`],
//! that is display events plus CRDT / ephemeral bytes. The `LoroDoc` never
//! leaves this thread; it exits only as exported bytes.
//!
//! The `impl` splits by responsibility across the modules below. Each of them
//! reaches the struct's fields, consts and shared helpers through `super::`.
//!
//! [`ToileCommand`]: crate::message::ToileCommand
//! [`ToileOutcome`]: crate::logic::command::ToileOutcome

/// The read accessors and the debug hooks of the engine.
mod accessors;
/// The auto-layout spec register of a frame.
mod autolayout;
/// The settings of a board: locale, grid snap and ground.
mod board_settings;
/// The writes on a body and on its look.
mod bodies;
/// The vector boolean operations on the board.
mod boolean;
/// The maintenance of the derived caches: bounds, spatial index and layers.
mod caches;
/// One chart as a picture.
mod chart_picture;
pub use chart_picture::picture_stopped;
/// The writes on a chart, and the one drawing its frames share.
mod charts;
/// The pictures of a copy, and of a paste on another board.
mod clip_pictures;
/// Copy, paste and duplicate.
mod clipboard;
/// The pure helpers: geometry and the CRDT field codecs.
mod codec;
/// The anchored comment threads.
mod comments;
/// The connector lifecycle and queries.
mod connectors;
/// The read-only derivation of the culled `DisplayViewport`.
mod derive;
/// The command dispatcher, undo and redo, and the outcome plumbing.
mod dispatch;
/// The native `.ambre` export and import.
mod docfile;
/// The board as a copy of it carries it.
mod duplicate;
/// The element and stroke lifecycle and the z-order.
mod elements;
/// The owner type, its scaffolding and its constructors.
mod engine;
/// The board to a file, the outbound half of the converters.
mod export;
/// The board files a converter module reads or writes.
mod file_jobs;
/// The text search on the board.
mod find;
/// The fixture generators, public because the registry of `ambre-logic` names them.
#[cfg(feature = "fixtures")]
pub mod fixtures;
/// A paste from another application, and the split of a note.
mod foreign_paste;
/// Frame membership: children, name and paint order.
mod frames;
/// Grouping and the group and frame tree.
mod groups;
/// The atomic import of a foreign file and the media map seeding.
mod import;
/// The apply pass of an import job, one unit at a time.
mod import_apply;
/// Where the layout rules place what their frames hold.
mod layout_solve;
/// What a move carries, and the frame that takes what it drops.
mod membership;
/// The names a board is addressed by: its roots and its keys.
mod names;
/// The board walk of the PowerPoint export.
mod pptx_export;
/// The ephemeral presence of the users.
mod presence;
/// The slide sequence and the local playback.
pub(crate) mod presentation;
/// The free helpers of the presentation: presence, seed, notes and order.
mod presentation_parts;
/// The reactions and the votes.
mod reactions;
/// The remote apply paths and the persistence of the board.
mod remote;
/// The chart of the frozen board, for both schema belts.
#[cfg(test)]
mod schema_chart;
/// The schema reading belt (`SCHEMA-017`), frozen per `SCHEMA_VERSION`.
#[cfg(test)]
#[path = "schema_reading_tests.rs"]
mod schema_reading;
/// The schema shape belt (`SCHEMA-018`), frozen per `SCHEMA_VERSION`.
#[cfg(test)]
#[path = "schema_shape_tests.rs"]
mod schema_shape;
/// The shape the user draws.
mod shapes;
/// The stored file of a picture on screen, fetched and decoded at the sharp edge.
mod sharp;
/// Adding a slide to the show.
mod slides;
/// The versions a board keeps: how one opens, and how one comes back.
mod versions;

pub use clip_pictures::BoardCopy;
#[cfg(any(test, feature = "fixtures"))]
use engine::scaffold_identity;
use engine::{BOARD_BG, write_edits};
pub use engine::{BoardWalks, ToileState};
pub use foreign_paste::{PASTED_NOTE_MAX, SPLIT_MAX};
pub use import::{MediaEntries, PendingImports};
pub use presence::PRESENCE_TTL;

use crate::logic::command::ToileEvent;
use crate::logic::document::schema;
pub(crate) use elements::seed_missing_bodies;
pub(crate) use names::{BoardKey, Root};

#[cfg(test)]
pub(crate) use names::{
    ConfigKey, ConnectorKey, ElementKey, Fields, MediaKey, MessageKey, ThreadKey, board, entry,
    root_map,
};

/// The unit tests of the schema version register.
#[cfg(test)]
mod schema_tests;

/// The unit tests of the cursor a peer exports from.
#[cfg(test)]
mod cursor_tests;

/// The unit tests of the undo state.
#[cfg(test)]
mod undo_state_tests;

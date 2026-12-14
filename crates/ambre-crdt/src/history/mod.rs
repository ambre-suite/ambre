//! One undo history for every application: each local commit records its own
//! inverse (`ambre-spec-undo.md section 3`).
//!
//! Loro's undo manager answers an undo by a checkout. A checkout rebuilds the
//! state of every map the item wrote. The undo of one cell write on a sheet of
//! 10k formulas so costs about 250 million instructions. The manager also
//! restores a value over a peer's later write (`UNDO-007`).
//!
//! So every edit records its own inverse, and no undo manager runs. A
//! subscription keeps a mirror of every container. Each local commit reads
//! what it overwrites from that mirror, before the mirror takes the commit:
//!
//! * a map key keeps its value on each side; a nested container a commit
//!   deletes is kept by value, and created again by value;
//! * a list element keeps its place and its neighbour, named by its value;
//! * a text keeps the characters each edit put in or took out, placed by Loro
//!   cursors;
//! * a tree node keeps its parent and its sibling; a node a commit created is
//!   hidden on an undo, never deleted.

use ambre_core::hash::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use ambre_core::crdt::{CommitOrigin, FoundationRoot};
use ambre_core::index::{Axis, Len};
use ambre_core::{Availability, HistoryStep};
use loro::event::{ContainerDiff, Diff, DiffEvent};
use loro::{
    Container, ContainerID, ContainerTrait, ContainerType, EventTriggerKind, IdSpan,
    InternalString, LoroDoc, LoroMap, LoroValue, Subscription, TreeID,
};

use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ident::{Commit, Idents};
use list::{ListWrite, plain, seq_list, take_list};
use map_write::MapWrite;
use record::{Mirror, Mirrored, Recorder};
use rich::Rich;
use shot::{Held, Parent, Shot, attach};
use text::{Direction, Shifts, TextWrite};
use tree::{Forest, Kept, TreeWrite};

/// The index spaces of a list, a text and the history.
mod axes;
/// What one commit wrote, read against the mirror.
mod chunk;
/// The marker an undone tree node creation writes: [`Hide`].
mod hide;
/// The identity of each character a step names, across replays.
mod ident;
/// The list half of a step.
mod list;
/// One key a commit wrote, and its replay.
mod map_write;
/// The recording half: the mirror of every container, and its recorder.
mod record;
/// The new identity of each container a replay created again.
mod renames;
/// The plain copy of one text container, in runs with their marks.
mod rich;
/// A container captured by value.
mod shot;
/// The past and the future an undo and a redo walk, and the steps set aside.
mod stack;
/// One step of the history: the commits of one command, and their replay.
mod step;
/// The text half of a step.
mod text;
/// The tree half of a step.
mod tree;
/// The one undo history of a document: [`UndoHistory`].
mod undo_history;

pub use axes::Steps;
use axes::{Chars, Slot};
use chunk::{Chunk, Motion, Replayable};
pub use hide::Hide;
use renames::Renames;
use stack::{Below, History, Reach, Started, UNRECORDED};
use step::{Group, Step};
pub use undo_history::{Replayed, UndoHistory};

/// The undo of a format beside a peer's format (`UNDO-013`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod format_tests;

/// The identities a replay gives back (`UNDO-024`, `UNDO-025`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod ident_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;

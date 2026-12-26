//! The crate boundaries a manifest holds, read from `cargo metadata`, and the
//! one wire definition, read from the declarations the driver records
//! (`ambre-spec-architecture.md` section 2).
//!
//! cargo resolves the graph. A renamed dependency, a target table and a
//! member a glob lists read as cargo reads them. An edge through a crate of
//! the ecosystem counts too. The check never parses a manifest line.
//!
//! | Check | Rows |
//! | :--- | :--- |
//! | the client turns on no fixture feature, and no crate makes it a default | `FIXTURE-007` |
//! | the client that links the ICU data provider turns on its `logging` feature | `ARCH-120` |
//! | the shared chrome reaches no application crate | `SCHEMA-002` |
//! | the Sync worker builds an artefact of its own, and no crate depends on it | `ARCH-001`, `SYNC-056` |
//! | the Logic runtime declares no render runtime and no toolkit | `ARCH-003` |
//! | the Sync worker reaches no rendering and no application | `SYNC-096`, `ARCH-070` |
//! | the charts reach no CRDT, no graphics and no application | `CHART-001` |
//! | the renderer reaches no protocol between the threads | `ARCH-071` |
//! | the relay, the wire and the SFU reach no client-only module of the core | `ARCH-117` |
//! | a transport crate is declared by the network crates alone | `ARCH-005` |
//! | every member inherits the workspace lint table | `ARCH-032` |
//! | the SFU links no C cryptography library | `CALL-013` |
//! | no crate depends on the SFU, which alone holds the TURN secret | `CALL-014` |
//! | the worker and the relay redeclare no wire type | `ARCH-006` |
//! | the launcher starts the Logic runtime once | `ARCH-010` |
//! | a frame loop runs a relay that drains the Logic to Sync queue | `ARCH-007` |
//! | a panic and a failed worker each latch the fatal screen | `ARCH-014` |
//! | the raw Logic sender moves into the outbox, which the relay flushes | `BUS-035`, `BUS-036` |
//! | the chrome rules: who declares the crypto crate, the open-time create | `chrome.rs` |

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::records::Records;

/// The chrome rules: who declares the crypto crate, and the open-time create.
pub(crate) mod chrome;
/// The crate graph cargo resolves, and the boundaries read off it and the records.
mod graph;

pub(crate) use graph::{Graph, manifests, metadata, wire, wiring};

/// The unit tests of the crate boundaries.
#[cfg(test)]
#[path = "boundaries_tests.rs"]
mod tests;
use graph::{Activation, FIXTURES};

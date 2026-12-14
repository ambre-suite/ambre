// ambre-server/src/hot_tail/mod.rs

use std::collections::{BTreeMap, HashMap};

use ambre_core::id::{Document, Id};

use ambre_core::{Count, Octets};

use crate::db::{Deltas, InlineCap};

use crate::error::AppError;

use crate::payload::StoredPayload;

use crate::state::AppState;

use ambre_core::{Sec, TimeSpan};

/// The inline tail of a document, its move to batch objects, the idle pass and the trim.
mod batch;
pub use batch::*;
/// The tail, the move, the idle pass and the trim, read back from the stores.
// The tail, the move, the idle pass and the trim, read back from the register
// and from an in-process object store. Each test needs Postgres and Redis.
#[cfg(test)]
mod db_tests;
/// The unit tests of the watermark and the batch format.
#[cfg(test)]
#[path = "batch_tests.rs"]
mod tests;
/// The load run of the delta index's write cost, run by hand.
#[cfg(test)]
mod write_cost;

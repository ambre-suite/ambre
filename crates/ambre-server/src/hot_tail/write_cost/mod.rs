//! The load run of the delta index: what one delta costs the database.
//!
//! The run drives the relay's own write path of a delta, in three steps:
//!
//! 1. the insert of its index row, `db::insert_inline_update`;
//! 2. the move of the tail into a batch object, `hot_tail::move_to_batch`;
//! 3. the compaction pass that deletes the covered rows, `compact_once`.
//!
//! A fourth bucket records the snapshot each document receives every
//! `SNAPSHOT_THRESHOLD` deltas, since the delete waits on it. A delta past the
//! inline size takes `db::insert_update`. No SQL of the relay is copied here,
//! and the compaction runs every `LOAD_COMPACT_EVERY` seconds, not each
//! `compaction::PASS_PERIOD`.
//!
//! The run reads the cluster's write-ahead log (WAL) through `pg_walinspect`.
//! It tags each record with the step whose window holds it, and each block
//! reference with its relation. It also reads the block writes of
//! `pg_stat_io` over one checkpoint cycle that the run opens and closes.
//!
//! Two runs share the driver. The by-hand run, `write_cost_per_delta`, paces
//! deltas against the wall clock for minutes. A shared runner gives no stable
//! disk, so no CI job holds it. It prints the figures the budget register
//! quotes (`ambre-spec-budgets.md section 3`), and fails on none of them. Run
//! it alone on the cluster, services up:
//!
//! ```text
//! cargo test -p ambre-server --release --features db -- --ignored --nocapture write_cost_per_delta
//! ```
//!
//! `LOAD_DOCS`, `LOAD_RATE` (deltas a second), `LOAD_SECONDS`, `LOAD_COMPACT_EVERY`
//! (seconds of the compressed compaction period), `LOAD_BUCKET` (seconds of one
//! report row) and `LOAD_SEED` change the run.
//!
//! The short run, `write_cost_short_run`, writes the same statements on any
//! machine and counts WAL bytes, which no disk changes. It prints one summary
//! line, and `just write-cost` holds that line under the ceiling of the budget
//! row (`scripts/write_cost.py`).

use std::collections::BTreeMap;

use std::sync::Arc;

use std::time::{Duration, Instant};

use ambre_core::id::{Document, Id, Snapshot};

use ambre_core::{Count, FixedBytes, PublicKey};

use futures_util::StreamExt;

use super::{INLINE_CAP, INLINE_DELTA_MAX_SIZE, move_to_batch, past_watermark};

use crate::db::{self, InlineInsert};

use crate::payload::StoredPayload;

use crate::state::AppState;

use crate::test_helpers::{
    S3Stub, create_test_document, create_test_user, offline_s3, test_app_state, with_s3,
};

use wal_report::{mark_foreign, report_wal};

/// The three steps of the load run and their report.
mod run;
use run::{BETWEEN, FOREIGN, Mark, StepCost};
/// The read of the write-ahead log a run wrote, charged step by step.
mod wal_report;

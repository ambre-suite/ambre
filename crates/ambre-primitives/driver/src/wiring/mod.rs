//! The boundaries that read a type, a body or a fact of the whole unit
//! (`ambre-spec-architecture.md` section 2).
//!
//! `bounds/` refuses a name by what it resolves to. The checks here need
//! more than the name. They read the type of an expression, the closure a
//! call is handed or the instance of a generic. Some read what every file
//! of a unit holds. Each
//! reads what rustc resolved, so an alias, a re-export, a glob import, an
//! inferred type and the code a macro writes hide nothing.
//!
//! | Check | Rows |
//! | :--- | :--- |
//! | a generator that reaches a CRDT container | `FIXTURE-004` |
//! | a request id the worker allocates | `BUS-004` |
//! | the raw sender of the Logic queue used past the launcher's outbox | `BUS-035`, `BUS-036` |
//! | a passphrase in a field or a key of a request of the worker | `ZK-012` |
//! | a payload, a blob or its bytes in a log line or a span of the relay | `SRV-170` |
//! | a file of the relay that reads a payload's bytes and logs | `SRV-001` |
//! | an identifier in a log line of the relay or the SFU at the info level or above | `ZK-030` |
//! | a client address in a log line of the relay or the SFU | `ZK-031` |
//! | the frame loop, its relay and the Logic to Sync drain | `ARCH-007` |
//! | the start of the Logic runtime | `ARCH-010` |
//! | a panic hook or a worker error that does not latch the fatal screen | `ARCH-014` |
//!
//! A fact of the whole workspace -- one start, one hook, a relay that
//! drains -- is a `fact` record. The judge counts the facts of every unit,
//! since the host build and the wasm build each compile a part of the
//! launcher.

use std::collections::BTreeMap;

use rustc_hir as hir;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty, TyCtxt, TypeckResults};
use rustc_span::Span;

use crate::Gate;
use crate::bounds::{SHELL_OUTBOX, reached};
use crate::checks::shown_paths;
use crate::place;

/// The wiring checks: the lists they read, and each check of a fixture or a call.
mod checks;
/// The checks of the launcher: its start, its frame loop, its latch and its outbox.
mod launcher;
/// The checks of the relay's logs.
mod relay;

pub use checks::{FrameLoop, RelayFile, last_segment};
use checks::{
    Level, address, called_params, calls, closure_of, collect_calls, fatal, head, holds,
    identifier, instance, log_level, logged, outbox_new, path_callee, payload, peeled,
};

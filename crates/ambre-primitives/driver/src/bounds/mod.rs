//! The crate boundaries read with types (`ambre-spec-architecture.md`
//! section 2).
//!
//! A boundary names what a part of the workspace must not reach: a browser
//! API, a crate, a variant of an application's command. The driver reads each
//! path, method call and type-relative path once it resolves. So an alias, a
//! re-export, a glob import and the code a macro writes name the item they
//! reach, and the boundary sees it. The text of the line does not matter.
//!
//! | Check | Rows |
//! | :--- | :--- |
//! | a network call outside the Sync worker, the relay, the SFU and the belt | `ARCH-005` |
//! | a worker spawned outside the launcher's spawner | `ARCH-001`, `ARCH-011` |
//! | a worker that two tabs would share | `ARCH-011` |
//! | the push file reaches a worker beyond its registration | `ARCH-145` |
//! | browser storage named by the Sync worker, the database of its kept session aside | `SYNC-054`, `SYNC-060` |
//! | the PDF back end named outside a `src/logic/` directory and the converter module | `CANVAS-028` |
//! | the display density read outside `density.rs` | `CANVAS-031`, `CANVAS-043` |
//! | an application's command, event or command id named by the launcher | `ARCH-018` |
//! | Murmure named by the Logic runtime outside its content sums and its dispatch | `ARCH-121` |
//! | an application message named by the Sync worker | `BUS-021` |
//! | a command or event enum of `ambre-bus` other than the envelopes | `BUS-032`, `ARCH-070` |
//! | a type declared by the worker, the relay or the protocol | `ARCH-006` |
//! | a browser API, the interface toolkit or a clock in the switchboard's decisions | `ARCH-072` |
//! | a CRDT path or type in an application's message vocabulary, which reaches the UI thread | `UI-THREAD-020` |
//! | a CRDT type, an export mode or an engine state in UI-thread code | `UI-THREAD-020`, `UI-THREAD-051` |
//! | a queue or a send in an engine's command handlers | `BUS-010` |
//! | a port or a lane over the Logic queue outside the launcher's outbox | `BUS-035`, `BUS-037` |
//! | a file, the host or an embedded file read by a generator module | `FIXTURE-032` |
//! | a browser storage name outside the persistence paths of the client | `UI-THREAD-004` |
//! | a compute pass, a compute pipeline, a storage buffer or a storage texture | `UI-THREAD-005` |
//! | a canvas or a drawing context outside the surface | `UI-THREAD-058` |
//! | a wait on the UI thread | `UI-THREAD-002` |
//! | a file converter on the UI thread | `ambre-spec-trame-import-export.md` section 3 |
//! | a canvas point read off the host, a content hit-test in an interface | `UI-THREAD-001` |
//! | a colour of the paint crates in the renderer | `CANVAS-060` |
//! | a parley layout builder called outside `ambre_draw::text_builder` | `CANVAS-090` |
//! | a drag step built away from the board, the grid panned outside its accumulator | `KINETIC-001` |
//! | a Logic path to a view module or to `ambre-canvas` that no list names, in `logic.rs` | `UI-THREAD-064` |
//! | a tab opened outside the host's openers, the page sent to an address by an application | `UI-THREAD-052` |
//!
//! The chrome rules are `chrome.rs`, its path rules beside [`BOUNDS`]. The
//! checks that read a type, a body or a fact of the whole unit are
//! `wiring/`, `names.rs`, `views/` and `wire.rs`. A new path rule is one
//! more row of [`BOUNDS`]. A rule over a name, a literal or an item shape is
//! one more method of those modules. The hooks of `main.rs` call it.
//!
//! A refusal names the file and the line of the call site, each macro call
//! followed back to the source. The judge prints it as it prints the other
//! refusals the code alone settles.

use rustc_data_structures::fx::FxHashSet;
use rustc_hir as hir;
use rustc_hir::def::{CtorOf, DefKind};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_middle::ty::{self, TyCtxt};
use rustc_span::Span;

use crate::Gate;
use crate::checks::shown_paths;
use crate::place;

/// What a definition reaches, read off the compiler.
mod resolve;
/// The boundaries' lists and predicates, and the check of each name.
mod rules;
/// The boundaries, one row each.
mod table;

pub use resolve::reached;
use resolve::{holds_document, host_macro, named_type};
use table::BOUNDS;

use rules::{
    APPLICATIONS, BROWSER_CRATES, DENSITY, DRAG_CALLER, DRAWING_OWNERS, HIT_NAMES, HOST_MODULES,
    LAYOUT_BUILDERS, LOGIC_ROUTES, MESSAGES, NAVIGATIONS, NETWORK_CRATES, NETWORK_EXCEPTIONS,
    NETWORK_TYPES, NON_CLIENT_CRATES, PUSH_WORKER, RENDERER, SERVICE_WORKER_CALLS, STORAGE_OWNERS,
    SWITCHBOARD, TAB_OPENERS, TEXT_BUILDER, TRANSPORT_CRATES, WORKER_SPAWNER, address, app_message,
    blocking, browser_database, browser_storage, clock, colour, compute, drawing, engine_logic,
};
pub(crate) use rules::{Bound, Reads};
pub use rules::{
    GRID_SCROLL, KEPT_SESSION, KINETIC_MODEL, POINTER_OWNERS, Reached, SHELL_OUTBOX, VIEW_MODULES,
    application_crate, application_source, crdt, generator_module, interface, ui_thread,
    view_module,
};

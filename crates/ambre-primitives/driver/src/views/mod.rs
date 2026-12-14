//! The rules over the views and the surface, read with types.
//!
//! `crate_boundaries.py` read these on the text of a declaration or of a
//! match arm. So an alias of a type, an enum renamed by a `use` and a field a
//! macro wrote passed unseen. Here each type is the one rustc resolves, and
//! each arm names the variants its pattern resolves to.
//!
//! | Check | Rows |
//! | :--- | :--- |
//! | a parameter of a drawing primitive that is neither geometry nor paint | `CANVAS-056` |
//! | a shell signal that carries a bare primitive | `UI-THREAD-060` |
//! | a view field of a type a shell signal carries, a fact the judge joins | `UI-THREAD-059` |
//! | an event a relay arm writes a signal off and a view arm stores, facts the judge joins | `UI-THREAD-003` |
//! | an interface file that names the canvas beside a page point | `UI-THREAD-001` |
//! | a canvas element built by name outside the surface | `UI-THREAD-058` |
//! | a walk that reaches a module its crate does not list, or names screen state | `CANVAS-074` |
//! | a scroll setter that takes no step of the model | `KINETIC-001` |
//! | a `style` attribute a view sets from a string | `UI-THREAD-063` |

use std::collections::BTreeMap;

use rustc_hir as hir;
use rustc_hir::def::{CtorOf, DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::Span;

use crate::Gate;
use crate::bounds::{POINTER_OWNERS, Reached, interface, reached, ui_thread};
use crate::names::SCROLL_SETTERS;
use crate::place;
use crate::types;

/// The view checks: the predicates they share, and each check of a view file.
mod checks;
/// The names the view checks read.
mod lists;

use lists::{
    BARE_PAYLOAD_ACCEPTED, DRAW_TRAIT_FILE, EVENT_RELAYS, NUMBER_NAMES, ONE_COPY_ACCEPTED,
    PRIMITIVE_TYPES, RELAYED_EVENTS, REPAINT_FLAGS, SIGNAL_HOLDERS, TYPE_WRAPPERS, VIEW_STATE,
    WALK_REACH,
};

pub use checks::{PagePoint, bare_payload};

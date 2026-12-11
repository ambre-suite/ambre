// The shared helpers live in `support`. The groups reach them through
// `use super::*`.
/// The delegation of the `CellEditor` wrapper to the shared text editor core.
mod editor_parity;
/// The grid geometry and the navigation, first half.
mod group1;
/// The grid geometry and the navigation, second half.
mod group2;
/// The grid on the shared kinetic scroll (`TRAME-UI-175`).
mod kinetic;
/// The editor's half of the pin on its cell (`TRAME-UI-160`).
mod session;
/// The helpers the groups share.
mod support;
/// The viewport state machine, driven without a view.
mod viewport;

use super::{AxisPos, CellEditor, HeaderHit, SelKind, Selection, TrameUiState};

use crate::logic::test_support::{at, rect, span};
use crate::{CellPos, CellRect, Col, MergeSpan, Row};
use crate::{DisplayCell, TrameEvent};

use support::{pointer, put, seed_merge_2x2, view_px};

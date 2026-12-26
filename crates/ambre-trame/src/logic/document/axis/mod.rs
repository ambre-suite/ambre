//! The axis module: the one place that reads or writes the order of a sheet's
//! lines (`TRAME-275`).
//!
//! The rows and the columns of a sheet each live in a `LoroMovableList` whose
//! element value names a line. Two peers that derive one line push two
//! elements of one uid, so the merged list can hold a uid twice. The element
//! with the smallest element id is the line, and every other element of that
//! uid is hidden (`TRAME-270`). No write removes a hidden element: a formula
//! reference may be bound to it.
//!
//! Every other module of the crate sees the order through an [`AxisView`] alone.
//! A view is built here and nowhere else, from a private constructor. So code
//! outside this module cannot read the raw list and miscount a repeated uid:
//!
//! ```compile_fail,E0624
//! use ambre_trame::logic::document::AxisView;
//! use ambre_bus::Row;
//! let _view: AxisView<Row> =
//!     AxisView::read_hiding(&loro::LoroMovableList::new(), Default::default());
//! ```
//!
//! The struct literal is refused for the same reason:
//!
//! ```compile_fail
//! use ambre_trame::logic::document::AxisView;
//! use ambre_bus::Row;
//! let _view: AxisView<Row> = AxisView { elements: Default::default() };
//! ```
//!
//! A string names a container anywhere, so `scripts/crate_boundaries.py`
//! refuses an axis container name outside `axes.rs`.

pub use change::{AxisChange, Kept, LayoutChange, SlotEdit, slot_edits};
pub use element::{Element, ElementId, HidingKey, Register, Slot};
pub(crate) use element::{HiddenEdit, parse_register};
pub use generation::LineGeneration;
#[cfg(test)]
pub(crate) use index::generation_owner;
pub use index::{CellRank, SheetIndex};
pub use view::{AxisView, Side};

/// The axes of a sheet: the list of each axis, its order and its sweep.
mod axes;
/// The change a list diff makes to an axis.
mod change;
/// The element of an axis list, the register that hides one, and a slot.
mod element;
/// The generation key of a derived line, and the uid it mints.
mod generation;
/// The sheet index: both axes of a sheet and the position cache.
mod index;
/// The deduplicated view of one axis list.
mod view;

pub(crate) use axes::{Axes, AxisOrder, ListAxis, Removed, Swept, axis_list};
pub(crate) use axes::{SweepLeft, UidLeft};

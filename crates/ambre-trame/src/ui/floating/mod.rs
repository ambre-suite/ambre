//! The charts and the pictures over the cells, on the UI thread.

/// The objects the view holds, and the one the user selected.
mod views;
pub use views::{FloatingViews, PanelNews};

/// A gesture on one object: a move, or a resize by a handle.
mod drag;
pub use drag::{FloatingDrag, Grip, ShapeKept, Side};

/// Where the objects stand on the grid, and what a pointer meets.
mod stand;

/// The value of the mark under the pointer.
mod tip;
pub(crate) use tip::{Pointed, PointedNews};

/// What a screen reader says of an object.
mod spoken;
pub(crate) use spoken::built;
pub use spoken::{kind_name, spoken};

/// The unit tests of the gestures.
#[cfg(test)]
#[path = "drag_tests.rs"]
mod tests;

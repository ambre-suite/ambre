//! Toile **Logic-thread** engine.
//!
//! Groups every logic-side module of the crate: the CRDT-backed [`state`]
//! machine ([`ToileState`]), the command / event surface ([`command`]), and the
//! CRDT [`document`]. It also groups the `rstar` spatial [`index`], the
//! [`connector`] geometry and [`stroke`] smoothing. The UI renderer,
//! presentation mode and interop paths arrive in later crates / slices (Epic
//! `E4`).

/// Align and distribute a selection.
pub mod align;
/// The Smart Animate transition solver.
pub mod animate;
/// The auto-layout solver of a frame.
pub mod autolayout;
/// The merge of an edited body, its looks included, with a concurrent change.
pub mod body_merge;
/// The vector boolean operations on shapes and paths.
pub mod boolean;
/// A chart as the view draws it, from its values.
mod chart_view;
/// The command, event and display contract of the engine.
pub mod command;
/// The geometry of a connector between two elements.
pub mod connector;
/// The CRDT document of a board: its value types and its schema.
pub mod document;
/// The fit of a drawing in its box.
pub mod fit;
/// The spatial index for viewport culling and hit pre-filtering.
pub mod index;
/// The import and export converters of foreign formats.
pub mod interop;
/// The per-document engine, `ToileState`.
pub mod state;
/// The smoothing of a freehand stroke.
pub mod stroke;
/// The merge of an edited text with a concurrent change to the stored text.
pub mod text_merge;

pub use align::align_deltas;
pub use animate::{AnimatedElement, FrameSnapshot, SnapElement, ease_in_out_cubic, smart_animate};
pub use autolayout::{Align, AutoLayout, CrossAlign, Direction, Sizing, solve_layout};
pub use boolean::boolean_op;
pub use command::{
    DisplayConnector, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, End, InitContent,
    SelectionStats, ToileCommand, ToileError, ToileEvent, ToileOutcome, ZTarget,
};
pub use document::values::{
    Anchor, ElementKind, ElementStyle, EndCaps, FontSpec, NodeId, PathType, Shadow, ShapeKind,
    StrokePoint,
};
pub use index::{ElementBounds, SpatialIndex, Viewport};
pub use state::ToileState;

/// The `Debug` forms that print the size of board content alone.
mod redacted;
pub(crate) use redacted::{ByteLen, PathLen};

/// 2-peer CRDT convergence property test (DoD). Host-only.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod convergence_tests;

/// The shape of a board driven through the command surface. Host-only.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod structure_tests;

/// An undo that puts a deleted element back, on a board rebuilt by hand.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod undo_identity_tests;

//! Whiteboard & presentations application for Ambre (Toile).
//!
//! Holds the Toile **Logic-thread** engine: [`ToileState`], the per-document
//! model that owns the single-board `LoroDoc` and the `rstar` spatial index. It
//! runs the element / connector / stroke lifecycle and derives a culled
//! [`DisplayViewport`] for the UI thread. See `specs/3-Toile/`.
//!
//! Every logic-side module lives under [`logic`]. Phase 0 (core standalone)
//! lives here, while the UI renderer, presentation mode and interop paths
//! arrive in later crates / slices (Epic `E4`).

/// The Logic-thread engine: the board state, its commands and its converters.
pub mod logic;
/// The typed data plane of a board, both directions between the threads.
pub mod message;
/// The UI-thread board: camera, tools, hit tests and the paint walk.
pub mod ui;

/// The wasm-only Toile chrome, built on the `ambre-chrome` toolkit.
#[cfg(target_arch = "wasm32")]
pub mod chrome;

pub use logic::command::{
    DisplayConnector, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, End, InitContent,
    SelectionStats, ToileCommand, ToileError, ToileEvent, ToileOutcome, ToileRequest, ZTarget,
};
pub use logic::document::values::{
    Anchor, ElementKind, ElementStyle, EndCaps, FontSpec, NodeId, PathType, Shadow, ShapeKind,
    StrokePoint,
};
pub use logic::index::{ElementBounds, SpatialIndex, Viewport};
pub use logic::interop::docfile::{export_ambre_plaintext, import_ambre_plaintext};
pub use logic::state::{ToileState, picture_stopped};

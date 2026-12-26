// ambre-toile/src/ui/tool/mod.rs
// ============================================================================
// Tool state machine (toile-tools). `SelectTool` implements the Select tool
// fully (move / resize / rotate / marquee). `ToolMachine` wraps it and the
// creation tools (Shape / Connector / Draw / Pen / Sticky / Text). It
// dispatches each pointer event to the active tool and emits exactly one
// `ToileCommand` on gesture end (or a local selection change for a marquee).
//
// The machine is pure: it maps (pointer event, current selection, DisplayViewport,
// ViewportTransform) to an outcome, holding only in-flight draft state. Selection
// itself is local UI state owned by the view. Host-tested with synthetic
// pointer sequences.
// ============================================================================

// The moved tool modules name these siblings of `ui` through `super::`.
use super::{grid, hit, label};
pub use geometry::{
    DoubleClickEdit, double_click_edit, drop_missing, element_rotation, resize_handle_points,
    rotate_handle_point, selection_bounds, world_rect_to_screen,
};
pub(crate) use geometry::{element_bounds, is_group, locked_target, resolve_group_target};
use geometry::{resize_rect_rotated, selection_handle_at, unrotate_point};
use select::{EDGE_GRAB, HANDLE_PICK};
pub use select::{
    GestureCursor, HANDLE_SIZE, Handle, PressMode, ROTATE_OFFSET, SelectOutcome, SelectTool,
};

/// The box a drag of the shape or of the frame tool lands on.
mod drawn;
/// The geometry the tools share: bounds, handles, resize and rotation.
mod geometry;
/// The tool machine and the tools it dispatches a pointer event to.
mod machine;
/// The Select tool: move, resize, rotate and marquee.
mod select;
/// Where the end of an arrow lands, and what a drag of it shows.
mod wire;

pub use machine::{Preview, Tool, ToolMachine, ToolOutcome};
pub use wire::{ArrowPick, Dots, WireShown};
pub(crate) use wire::{aim, leaving, wire_shown};

use machine::PenNode;

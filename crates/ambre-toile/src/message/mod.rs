//! Toile (whiteboard) data plane (`ambre-spec-toile-schema.md`): the whole
//! typed content vocabulary of a board, both directions. It lives in the
//! application's crate, beside the engine and the view that use it, and the
//! Sync worker never builds against it (`BUS-032`, `ARCH-070`). The Logic
//! runtime carries it as `AppCommand::Toile` and `AppEvent::Toile`. The
//! stateful engine (`ToileState`) and its `ToileOutcome` wrapper sit beside it
//! under `logic`.
//!
//! * Pure data only: identity, element kinds, the single per-element style
//!   register, freehand strokes, connector anchoring, the culled
//!   `DisplayViewport`, and the command / event enums.
//! * No `LoroDoc` handle, no `unsafe`, US-keyboard characters only.

/// The values a command carries.
mod args;
/// A chart on the board, its values and its changes.
mod chart;
/// The clipboard payload, portable across boards.
mod clipboard;
/// The command to the engine, `ToileCommand`.
mod command;
/// The debug form of a command, with no word of the user.
mod command_debug;
/// The comment threads.
mod comments;
/// The culled display structures the UI thread paints.
mod display;
/// The shapes the shape tool draws.
mod drawn_shape;
/// The element kinds and the boolean operations.
mod element;
/// The errors of the engine, `ToileError`.
mod error;
/// The events of the engine, `ToileEvent`.
mod event;
/// The outline of each shape of a flow chart.
mod flow_shape;
/// What another application copied, as a paste carries it.
mod foreign;
/// The stroke sample, the connector anchoring and the camera.
mod geometry;
/// The minted id of a node.
mod identity;
/// The import and export requests and the conversion report.
mod interop;
/// The auto-layout spec of a frame.
mod layout;
/// The links on an element.
mod link;
/// The marker of each item of the lists of a body.
mod markers;
/// Where an arrow meets the outline of an element.
mod outline;
/// The one field a control of the panel changes.
mod panel_edit;
/// The frame that takes a dropped element.
mod placement;
/// The ephemeral presence of a user.
mod presence;
/// The deck, the playback and the Smart Animate snapshots.
mod present;
/// The reactions and the votes on a target.
mod reactions;
/// The look of a run as CSS.
mod run_css;
/// Where a new slide lies, and how large it is.
mod slide;
/// The style of an element.
mod style;
/// One change of the look of a text.
mod text_edit;

pub use ambre_core::{
    Body, BodyParagraph, ListItem, ListKind, ListLevel, ParagraphLook, Run, RunLook,
};
pub use ambre_core::{Elements, FontFamily, IdCounter, UnitFraction};
pub use args::{
    End, FindOptions, FindResults, ImportSlot, InitContent, MediaRef, TextDelta, ZTarget,
};
pub use chart::{
    BoardChart, ChartContent, ChartWrite, NEW_CHART, SeriesContent, SharedChart, TableCell,
    TableLine, TableSide, chart_cell_text, chart_figure, chart_sheet, lines_beside,
};
pub use clipboard::{
    ClipBytes, ClipConnector, ClipElement, ClipFile, ClipMembership, ClipPicture, ClipSlot,
    ClipValue, ClipboardPayload, ConnectorKey, ElementKey, ThreadMessage,
};
pub use command::{ElementCreation, LockState, TextPaste, ToileCommand};
pub use comments::{
    CommentAnchor, CommentMessage, CommentPin, CommentSummary, CommentThread, WrittenBy,
};
pub use display::{
    BoardEdit, BoardGround, DisplayConnector, DisplayElement, DisplayGeom, DisplayNode,
    DisplayViewport,
};
pub use drawn_shape::{DrawnArea, DrawnShape, ROUNDED_CORNER};
pub use element::{BoolOp, ElementKind, FlowShape, ShapeKind};
pub use error::ToileError;
pub use event::{MediaResolution, SelectionStats, StatsRequestKind, ToileEvent};
pub use foreign::ForeignPaste;
pub use geometry::{
    Anchor, Cap, EndCaps, InputFocus, MAX_ZOOM, MIN_ZOOM, PathType, StrokePoint, Viewport,
    WireEdit, ZOOM_RANGE,
};
pub use identity::NodeId;
pub use interop::{
    ChartPicture, PngScope, ToileConstruct, ToileExport, ToileImport, ToileImportFormat,
    ToileInterop, ToileReport,
};
pub use layout::{
    Align, AlignOp, AutoLayout, CrossAlign, Direction, LaidFrame, LayoutEdit, Padding, PlacedBy,
    RankStep, Sizing,
};
pub use link::{AddressError, LinkTarget, WebAddress, link_url};
pub use markers::list_markers;
pub use outline::Outline;
pub use panel_edit::{LookEdit, PlaceField};
pub use placement::{Placed, Side};
pub use presence::{PresencePayload, PresenceUpdate};
pub use present::{
    Broadcast, DeckFrame, DeckView, FrameSnapshot, PageTheme, PlaybackState, PresentMode, Slide,
    SlideChange, SlidePictureSize, SlidePosition, SnapElement,
};
pub use reactions::{
    OwnReactions, Reaction, ReactionCounts, ReactionKind, Reactions, VoteTotal, VoteWeight, Voted,
    Votes,
};
pub(crate) use run_css::{InkProperty, escape, run_css};
pub use slide::{FIRST_SLIDE, FrameArea, SlideFormat, slide_beside};
pub use style::{
    ElementStyle, FRAME_NAME_MAX, FontSizeChoice, FontSpec, SHAPE_CORNER, STICKY_CORNER,
    STICKY_DEFAULT_FILL, STYLE_MAX_LENGTH, Shadow, StyleLayout, TEXT_FONT_SIZE_MAX,
    default_face_label, default_face_name,
};
pub use text_edit::TextEdit;

/// The unit tests of this module.
#[cfg(test)]
mod tests;

//! The data-oriented display structures (`toile-engine`).

use super::{
    Body, CommentPin, ElementKind, ElementStyle, EndCaps, FlowShape, InputFocus, LinkTarget,
    LockState, PathType, ReactionCounts, Viewport, WebAddress,
};
use ambre_core::id::{Connector, Document, Element, Id};
use ambre_core::{Board, DocType, Px, Rgba, Validated};
use kurbo::{Affine, BezPath, Point, Rect};
use std::collections::BTreeMap;
use std::fmt;

/// One setting of the board the context panel writes (`TOILE-UI-430`). The
/// snap is no setting of the board: each user keeps their own
/// (`TOILE-UI-434`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardEdit {
    /// What the board lies on.
    Ground(BoardGround),
}

/// What a board lies on, as its `board` register holds it (`TOILE-UI-430`).
/// Document state: every peer sees the same board, in either theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoardGround {
    /// The warm ground of the theme, light or dark.
    #[default]
    Theme,
    /// One colour, drawn as it is in both themes.
    Tint(Rgba),
}

/// One frame of "what to paint", already culled and z-ordered. The CRDT visible
/// set only -- presence rides its own event path (`toile-engine`).
#[derive(Clone, Debug)]
pub struct DisplayViewport {
    /// How many viewport requests the Logic thread had applied when it built
    /// this frame. The view drops a frame older than the one it last accepted
    /// (`BUS-017`).
    pub version: ambre_core::Seq<ambre_bus::ViewportVersion>,
    pub viewport: Viewport,
    /// The board's grid unit in world units, as its `board` register holds it.
    /// The grid step is a power-of-two multiple of it (`TOILE-UI-279`). The
    /// value rides each frame as written: the view replaces a unit that is
    /// not finite and positive.
    pub grid_unit: Px<Board>,
    /// What the board lies on, as its `board` register holds it.
    pub ground: BoardGround,
    /// Back-to-front sequence mirroring the `layers` walk
    /// (`toile-z-order`): elements and connectors interleaved by
    /// z-order, painted in one pass.
    pub nodes: Vec<DisplayNode>,
    /// Derived reaction counts (`toile-reactions`), keyed by target,
    /// for the visible, still-existing targets that carry at least one reaction.
    /// Derived on read
    /// (never stored in the CRDT); the derivation skips a deleted target's
    /// orphan entries.
    /// The reaction badge pass paints one chip row per entry. A `BTreeMap` (not
    /// `HashMap`) so iteration order is deterministic -- the derived viewport
    /// must equal a full rebuild byte-for-byte (convergence tests).
    pub reactions: BTreeMap<Id<Element>, ReactionCounts>,
    /// The comment pins to paint (`toile-comments`, `TOILE-026`): one entry per
    /// thread whose anchor resolves inside this camera. Message bodies never
    /// ride here: the reader fetches a thread when it opens one (`TOILE-205`). A
    /// thread whose anchor element is gone carries no pin (`TOILE-025`).
    /// Ordered by thread id, so the derived viewport equals a full rebuild.
    pub pins: Vec<CommentPin>,
    /// The slide number of each visible frame the show plays
    /// (`TOILE-UI-492`). The board paints it before the frame's title, so a
    /// user reads the deck order on the board itself. Keyed by frame and ordered
    /// by id, so the derived viewport equals a full rebuild.
    pub slides: BTreeMap<Id<Element>, ambre_core::index::Pos<super::Slide>>,
}

#[derive(Clone, Debug)]
pub enum DisplayNode {
    Element(DisplayElement),
    Connector(DisplayConnector),
}

#[derive(Clone, Debug)]
pub struct DisplayElement {
    pub id: Id<Element>,
    pub kind: ElementKind,
    pub transform: Affine, // world transform incl. rotation
    pub bounds: Rect,
    /// Top-level element flag (`toile-elements`), NOT from
    /// `ElementStyle`.
    pub locked: LockState,
    pub style: ElementStyle,
    pub geom: DisplayGeom,
    /// The element's link, when it carries one (`toile-links`). The painted
    /// element carries it so the surface can show the glyph and follow the
    /// link without asking the board.
    pub link: Option<LinkTarget>,
    /// The immediate enclosing group node, if this element is a group member
    /// (`toile-groups`). `None` for a top-level
    /// element. Group-selection resolution is a pure-UI concern: walk this edge
    /// upward through the group chain to the top-most enclosing group. The
    /// display therefore carries the edge, not a command round-trip. A group
    /// node itself carries its own parent group here.
    pub group: Option<Id<Element>>,
    /// The frame that holds this element, `None` for a member of a group: the
    /// group is what the frame holds then (`toile-frames`). A live drag of a
    /// frame paints its members at their new place through this edge.
    pub frame: Option<Id<Element>>,
    /// The rule of a frame that has one (`toile-auto-layout`).
    pub laid: Option<Box<super::LaidFrame>>,
    /// Who places the element.
    pub placed_by: super::PlacedBy,
}

#[derive(Clone)]
pub enum DisplayGeom {
    /// A rectangle, and its text label (`TOILE-309`): empty when it holds none.
    Rect(Body),
    /// An ellipse, and its text label (`TOILE-309`).
    Ellipse(Body),
    /// A triangle, and its text label (`TOILE-309`).
    Triangle(Body),
    /// A shape of a flow chart, and its text label (`TOILE-309`).
    Flow(FlowShape, Body),
    Path(BezPath),
    /// Sticky note: a filled, rounded card (background = `style.fill`) with the
    /// body drawn on top in a fixed readable ink. Distinct from `Text`
    /// (which has no card).
    Sticky(Body),
    /// Free text body, no card background.
    Text(Body),
    /// Media blob hash (`toile-media` resolves the pixels). `None` when the
    /// stored text spells no address: a peer may write any text, and the
    /// image then paints its placeholder.
    Image(Option<ambre_core::Validated<ambre_core::ContentHash>>),
    /// Logic-smoothed polyline (`toile-freehand`).
    Stroke(Vec<Point>),
    /// Background + border, and the frame's title (`TOILE-253`). Children are
    /// separate `DisplayElement`s. The title is carried here because the render
    /// thread holds no board data: what it paints, it was handed.
    Frame(String),
    /// Paints nothing; carried for group-selection resolution
    /// (`toile-embeds`).
    Group,
    /// Web url (sandboxed iframe). `None` when the document holds no address
    /// that the rule of a [`WebAddress`] accepts: the placeholder paints, and no
    /// frame loads (`TOILE-267`).
    Embed(Option<Validated<WebAddress>>),
    /// Nested Ambre document (`toile-embeds`).
    DocEmbed {
        document_id: Id<Document>,
        doc_type: DocType,
        focused: InputFocus,
    },
    /// A chart, reduced from its values.
    Chart(super::SharedChart),
}

impl DisplayGeom {
    /// The text body the geometry carries: a note's or a text's body, or a
    /// shape's label (`TOILE-309`). `None` for a geometry that carries no body;
    /// a frame's title is a name, not a body.
    #[must_use]
    pub fn body(&self) -> Option<&Body> {
        match self {
            Self::Rect(t)
            | Self::Ellipse(t)
            | Self::Triangle(t)
            | Self::Flow(_, t)
            | Self::Sticky(t)
            | Self::Text(t) => Some(t),
            _ => None,
        }
    }

    /// The body [`body`](Self::body) reads, to overwrite in place.
    pub fn body_mut(&mut self) -> Option<&mut Body> {
        match self {
            Self::Rect(t)
            | Self::Ellipse(t)
            | Self::Triangle(t)
            | Self::Flow(_, t)
            | Self::Sticky(t)
            | Self::Text(t) => Some(t),
            _ => None,
        }
    }
}

// A sticky's body, a text box, a shape's label and a frame's title are the
// author's, and print their length alone.
impl fmt::Debug for DisplayGeom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rect(body) => f.debug_tuple("Rect").field(body).finish(),
            Self::Ellipse(body) => f.debug_tuple("Ellipse").field(body).finish(),
            Self::Triangle(body) => f.debug_tuple("Triangle").field(body).finish(),
            Self::Flow(shape, body) => f.debug_tuple("Flow").field(shape).field(body).finish(),
            Self::Path(path) => f.debug_tuple("Path").field(path).finish(),
            Self::Sticky(body) => f.debug_tuple("Sticky").field(body).finish(),
            Self::Text(body) => f.debug_tuple("Text").field(body).finish(),
            Self::Image(hash) => f.debug_tuple("Image").field(hash).finish(),
            Self::Stroke(points) => f.debug_tuple("Stroke").field(points).finish(),
            Self::Frame(title) => f
                .debug_tuple("Frame")
                .field(&ambre_core::RedactedChars::of(title))
                .finish(),
            Self::Group => f.write_str("Group"),
            Self::Embed(address) => f.debug_tuple("Embed").field(address).finish(),
            Self::DocEmbed {
                document_id,
                doc_type,
                focused,
            } => f
                .debug_struct("DocEmbed")
                .field("document_id", document_id)
                .field("doc_type", doc_type)
                .field("focused", focused)
                .finish(),
            Self::Chart(chart) => f
                .debug_tuple("Chart")
                .field(&chart.choices.look.kind)
                .finish(),
        }
    }
}

#[derive(Clone)]
pub struct DisplayConnector {
    pub id: Id<Connector>,
    /// Already routed against the current bounds (`toile-connectors`).
    pub path: BezPath,
    /// How the line joins its two ends, which the controls show.
    pub path_type: PathType,
    pub style: ElementStyle,
    pub arrows: EndCaps,
    /// The edge caption, empty when the arrow carries none. Read from the
    /// connector's `label` char-CRDT (`toile-connectors`).
    pub label: String,
}

// The caption is the author's: a log carries its length alone.
impl fmt::Debug for DisplayConnector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DisplayConnector")
            .field("id", &self.id)
            .field("path", &self.path)
            .field("path_type", &self.path_type)
            .field("style", &self.style)
            .field("arrows", &self.arrows)
            .field("label", &ambre_core::RedactedChars::of(&self.label))
            .finish()
    }
}

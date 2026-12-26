//! The element kinds and the boolean operations (`toile-elements`).

use serde::{Deserialize, Serialize};

/// Discriminant of a board node. Also tags a [`DisplayElement`](super::DisplayElement).
///
/// `Drawing` and `Group` are valid *types* but are **not** creatable via
/// `CreateElement` (`toile-elements`): only `CommitStroke` creates a stroke, and
/// only `GroupElements` creates a group. `handle_command` rejects such a `kind`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ElementKind {
    Sticky,
    Shape(ShapeKind),
    Text,
    Image,
    Frame,
    Group,
    Drawing,
    Embed,
    DocEmbed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ShapeKind {
    Rect,
    Ellipse,
    Triangle,
    /// A closed shape of a flow chart.
    Flow(FlowShape),
    Line,
    Path,
}

/// The closed shapes a flow chart adds to the rectangle, the ellipse and the
/// triangle. Each carries a label and draws the outline its name gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FlowShape {
    /// A decision.
    Diamond,
    /// An input or an output.
    Parallelogram,
    /// A store of data.
    Cylinder,
    /// A preparation.
    Hexagon,
}

/// Vector boolean rule for [`ToileCommand::BooleanOp`](super::ToileCommand::BooleanOp)
/// (`toile-vector-paths`), run over the selected shape / path elements.
/// `Subtract` treats the first element as the subject and removes the union of
/// the rest; the others fold left to right over all selected elements.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BoolOp {
    Union,
    Subtract,
    Intersect,
    Exclude,
}

/// What a [`ToileCommand::BooleanOp`] does to the elements it combines.
///
/// [`ToileCommand::BooleanOp`]: super::ToileCommand::BooleanOp
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Sources {
    /// The inputs are deleted in the same commit as the result.
    #[default]
    Consume,
    /// The inputs stay beside the result.
    Keep,
}

impl ElementKind {
    /// Whether an element of this kind carries a text body. A note and a free
    /// text do, and so does a shape with an area: its body is its label
    /// (`TOILE-309`). A line, a path and every other kind carry none.
    #[must_use]
    pub fn carries_body(self) -> bool {
        matches!(
            self,
            ElementKind::Sticky
                | ElementKind::Text
                | ElementKind::Shape(
                    ShapeKind::Rect | ShapeKind::Ellipse | ShapeKind::Triangle | ShapeKind::Flow(_)
                )
        )
    }

    /// The persisted `"type"` tag (`ambre-spec-toile-schema.md`). A shape stores its
    /// `ShapeKind` separately in the payload, so every shape maps to `"shape"`
    /// here.
    pub fn type_tag(&self) -> &'static str {
        match self {
            ElementKind::Sticky => "sticky",
            ElementKind::Shape(_) => "shape",
            ElementKind::Text => "text",
            ElementKind::Image => "image",
            ElementKind::Frame => "frame",
            ElementKind::Group => "group",
            ElementKind::Drawing => "drawing",
            ElementKind::Embed => "embed",
            ElementKind::DocEmbed => "doc_embed",
        }
    }
}

impl ShapeKind {
    pub fn tag(&self) -> &'static str {
        match self {
            ShapeKind::Rect => "rect",
            ShapeKind::Ellipse => "ellipse",
            ShapeKind::Triangle => "triangle",
            ShapeKind::Flow(FlowShape::Diamond) => "diamond",
            ShapeKind::Flow(FlowShape::Parallelogram) => "parallelogram",
            ShapeKind::Flow(FlowShape::Cylinder) => "cylinder",
            ShapeKind::Flow(FlowShape::Hexagon) => "hexagon",
            ShapeKind::Line => "line",
            ShapeKind::Path => "path",
        }
    }

    pub fn from_tag(s: &str) -> Option<Self> {
        match s {
            "rect" => Some(ShapeKind::Rect),
            "ellipse" => Some(ShapeKind::Ellipse),
            "triangle" => Some(ShapeKind::Triangle),
            "diamond" => Some(ShapeKind::Flow(FlowShape::Diamond)),
            "parallelogram" => Some(ShapeKind::Flow(FlowShape::Parallelogram)),
            "cylinder" => Some(ShapeKind::Flow(FlowShape::Cylinder)),
            "hexagon" => Some(ShapeKind::Flow(FlowShape::Hexagon)),
            "line" => Some(ShapeKind::Line),
            "path" => Some(ShapeKind::Path),
            _ => None,
        }
    }
}

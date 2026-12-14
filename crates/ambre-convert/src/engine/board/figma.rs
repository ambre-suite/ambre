//! The Figma reader: the nodes of a Figma export, walked from its pages.

use std::collections::BTreeMap;

use ambre_core::index::Pos;
use ambre_core::{Bounded, Opacity, Px, Rgb, Validated};

use crate::boards::{
    BoardDepth, BoardFormat, BoardItem, BoardKind, BoardLine, BoardLink, BoardLoss, BoardNode,
    BoardPaint, BoardRect, BoardShape, BoardStroke, BoardText, BoardTree, FrameTitleText, LinkCap,
    LinkCaption, TextStyling,
};
use crate::engine::board::read::{Build, MAX_DEPTH};
use crate::engine::board::values::{length, opacity, points, rect, unit_color};
use crate::engine::json::Json;

/// The board of a Figma file answer, from its `document` node.
pub(super) fn figma(document: &Json<'_>) -> BoardTree {
    let mut build = Build::new();
    let mut walk = FigmaWalk {
        build: &mut build,
        ids: BTreeMap::new(),
        connectors: Vec::new(),
    };
    walk.children(document, BoardTree::ROOT, 0);
    let FigmaWalk {
        ids, connectors, ..
    } = walk;
    let links = connectors.iter().map(|c| figma_link(c, &ids)).collect();
    build.finish(links, BoardFormat::Figma)
}

struct FigmaWalk<'b, 'v> {
    build: &'b mut Build,
    /// The node each Figma id landed as, for the ends of a connector. A
    /// B-tree, never the keyed table of `ambre_core::hash`: that table draws
    /// its key from the browser, and the module may not call out
    /// (`ARCH-079`, `ARCH-133`).
    ids: BTreeMap<&'v str, Pos<BoardNode>>,
    connectors: Vec<&'v Json<'v>>,
}

impl<'v> FigmaWalk<'_, 'v> {
    /// Walk the `children` of `node` under `at`. `depth` counts the nodes
    /// above.
    fn children(&mut self, node: &'v Json<'v>, at: Pos<BoardNode>, depth: usize) {
        if depth > MAX_DEPTH {
            self.build.depth = BoardDepth::Exceeded;
            return;
        }
        for child in node
            .get("children")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            self.node(child, at, depth);
        }
    }

    /// Map one node under `parent`. A hidden node shows nothing in Figma,
    /// and lands as nothing.
    fn node(&mut self, node: &'v Json<'v>, parent: Pos<BoardNode>, depth: usize) {
        if node.get("visible").and_then(Json::as_bool) == Some(false) {
            return;
        }
        let bounds = rect(node.get("absoluteBoundingBox"));
        let kind = match node.get("type").and_then(Json::as_str).unwrap_or_default() {
            "CANVAS" => {
                let at = self
                    .build
                    .push(parent, BoardItem::new(BoardKind::Page(title(node)), bounds));
                self.children(node, at, depth + 1);
                return;
            }
            "FRAME" | "SECTION" | "COMPONENT" | "COMPONENT_SET" => BoardKind::Frame(title(node)),
            "INSTANCE" => {
                self.build.losses.push(BoardLoss::ComponentLink);
                BoardKind::Frame(title(node))
            }
            "GROUP" => BoardKind::Group,
            "RECTANGLE" => {
                if node
                    .get("cornerRadius")
                    .and_then(Json::as_f64)
                    .unwrap_or(0.0)
                    > 0.0
                {
                    BoardKind::Shape(BoardShape::RoundRect)
                } else {
                    BoardKind::Shape(BoardShape::Rect)
                }
            }
            "ELLIPSE" => BoardKind::Shape(BoardShape::Ellipse),
            "LINE" => BoardKind::Shape(BoardShape::Line),
            "REGULAR_POLYGON" | "STAR" => BoardKind::Shape(BoardShape::Other),
            "SHAPE_WITH_TEXT" => BoardKind::Shape(figma_shape(node.get("shapeType"))),
            "TEXT" => BoardKind::Text,
            "STICKY" => BoardKind::Sticky,
            "CONNECTOR" => {
                self.connectors.push(node);
                return;
            }
            "SLICE" => return,
            other => {
                self.build.losses.push(match other {
                    "VECTOR" | "BOOLEAN_OPERATION" | "WASHI_TAPE" | "HIGHLIGHT" => {
                        BoardLoss::VectorPath
                    }
                    "TABLE" => BoardLoss::Table,
                    "EMBED" | "LINK_UNFURL" => BoardLoss::Embed,
                    "WIDGET" | "STAMP" => BoardLoss::Widget,
                    _ => BoardLoss::UnknownNode,
                });
                return;
            }
        };
        let item = self.figma_item(node, kind, bounds);
        let at = self.build.push(parent, item);
        if let Some(id) = node.get("id").and_then(Json::as_str) {
            self.ids.insert(id, at);
        }
        self.children(node, at, depth + 1);
    }

    /// The paint, the words and the losses of a mapped node.
    fn figma_item(&mut self, node: &Json<'_>, kind: BoardKind, bounds: BoardRect) -> BoardItem {
        let fade = opacity(node.get("opacity"));
        let fill = self.figma_paint(node.get("fills"), fade);
        let is_text = kind == BoardKind::Text;
        let mut item = BoardItem::new(kind, bounds);
        if node
            .get("rotation")
            .and_then(Json::as_f64)
            .is_some_and(|r| r != 0.0)
        {
            self.build.losses.push(BoardLoss::Rotation);
        }
        let effects = node.get("effects").and_then(Json::as_array);
        if effects.is_some_and(|e| {
            e.iter()
                .any(|e| e.get("visible").and_then(Json::as_bool) != Some(false))
        }) {
            self.build.losses.push(BoardLoss::Effect);
        }
        let weight = length(node.get("strokeWeight")).unwrap_or(Px::new(1.0));
        item.stroke = match self.figma_paint(node.get("strokes"), fade) {
            BoardPaint::None => None,
            paint => Some(BoardStroke {
                paint,
                width: weight,
            }),
        };
        if is_text {
            // A text's fill is its ink, never a box behind it.
            let color = match fill {
                BoardPaint::Solid { color, .. } => Some(color),
                _ => None,
            };
            item.text = figma_text(node, color);
        } else {
            item.fill = fill;
            item.text = figma_text(node, None);
        }
        item
    }

    /// The first visible paint of a `fills` or `strokes` list. A picture
    /// fill names an image the file does not carry, so it is a loss.
    fn figma_paint(&mut self, paints: Option<&Json<'_>>, fade: Bounded<Opacity>) -> BoardPaint {
        let Some(paint) = paints.and_then(Json::as_array).and_then(|list| {
            list.iter()
                .find(|p| p.get("visible").and_then(Json::as_bool) != Some(false))
        }) else {
            return BoardPaint::None;
        };
        match paint.get("type").and_then(Json::as_str) {
            Some("SOLID") => {
                let color = paint.get("color");
                let alpha = opacity(color.and_then(|c| c.get("a")));
                BoardPaint::Solid {
                    color: unit_color(color),
                    opacity: fade.times(opacity(paint.get("opacity"))).times(alpha),
                }
            }
            Some("IMAGE") => {
                self.build.losses.push(BoardLoss::Picture);
                BoardPaint::None
            }
            _ => BoardPaint::Other,
        }
    }
}

/// The name of a frame.
fn title(node: &Json<'_>) -> Validated<FrameTitleText> {
    Validated::new(node.get("name").and_then(Json::as_str).unwrap_or_default())
}

/// The words of a Figma node: its characters, its size and its runs.
/// `None` when it carries no characters, or an empty string of them.
fn figma_text(node: &Json<'_>, color: Option<Rgb>) -> Option<BoardText> {
    let body = node
        .get("characters")
        .and_then(Json::as_str)
        .filter(|body| !body.is_empty())?;
    let overrides = node.get("characterStyleOverrides").and_then(Json::as_array);
    Some(BoardText {
        body: Validated::new(body),
        size: points(node.get("style").and_then(|s| s.get("fontSize"))),
        color,
        styling: if overrides.is_some_and(|o| o.iter().any(|v| v.as_f64() != Some(0.0))) {
            TextStyling::Mixed
        } else {
            TextStyling::Uniform
        },
    })
}

/// The outline a Figma `shapeType` names.
fn figma_shape(shape: Option<&Json<'_>>) -> BoardShape {
    match shape.and_then(Json::as_str) {
        Some("SQUARE") => BoardShape::Rect,
        Some("ROUNDED_RECTANGLE") => BoardShape::RoundRect,
        Some("ELLIPSE") => BoardShape::Ellipse,
        Some("DIAMOND") => BoardShape::Diamond,
        Some("TRIANGLE_UP") => BoardShape::Triangle,
        _ => BoardShape::Other,
    }
}

/// A Figma connector, each end resolved through the nodes the walk mapped.
fn figma_link(node: &Json<'_>, ids: &BTreeMap<&str, Pos<BoardNode>>) -> BoardLink {
    let end = |key: &str| {
        node.get(key)
            .and_then(|e| e.get("endpointNodeId"))
            .and_then(Json::as_str)
            .and_then(|id| ids.get(id).copied())
    };
    let cap = |key: &str| match node.get(key).and_then(Json::as_str) {
        None | Some("NONE") => LinkCap::Plain,
        Some(_) => LinkCap::Arrow,
    };
    let caption = node
        .get("text")
        .and_then(|t| t.get("characters"))
        .or_else(|| node.get("characters"))
        .and_then(Json::as_str);
    BoardLink {
        from: end("connectorStart"),
        to: end("connectorEnd"),
        line: match node.get("connectorLineType").and_then(Json::as_str) {
            Some("STRAIGHT") => BoardLine::Straight,
            Some("CURVED") => BoardLine::Curved,
            _ => BoardLine::Elbow,
        },
        start: cap("connectorStartStrokeCap"),
        end: cap("connectorEndStrokeCap"),
        caption: if caption.is_some_and(|c| !c.is_empty()) {
            LinkCaption::Present
        } else {
            LinkCaption::Absent
        },
    }
}

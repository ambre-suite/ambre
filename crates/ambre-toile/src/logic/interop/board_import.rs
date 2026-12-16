//! Figma and Miro import (`toile-import-export`).
//!
//! The boards converter module reads the export into a flat board
//! (`ambre_convert::boards`). This file maps each node of it onto the board:
//!
//! * a frame becomes a frame, titled, holding its children (`TOILE-IO-140`);
//! * a group becomes a group, rebuilt after the creates land (`TOILE-IO-141`);
//! * a shape, a text and a sticky note become the same kind of element
//!   (`TOILE-IO-014`);
//! * a shape with words becomes the shape, its words as its label
//!   (`TOILE-IO-142`);
//! * a connector between two mapped nodes becomes a connector
//!   (`TOILE-IO-143`).
//!
//! Every construct the module could not read, and every one this map
//! approximates, is named in the report (`TOILE-IO-091`). The export writes
//! the absolute box of each child of an auto layout. So such a frame lands
//! as a plain frame, with nothing to resolve (`TOILE-IO-016`).
//!
//! Geometry is clamped to the world, and the counts and the depth are held
//! while walking. Any breach aborts the whole import: the returned `Err`
//! carries no command (`TOILE-IO-092`, `TOILE-IO-093`).

use ambre_bus::interop::{FileFormat, Outcome};
use ambre_convert::boards::{
    BoardDepth, BoardFormat, BoardItem, BoardKind, BoardLine, BoardLoss, BoardNode, BoardPaint,
    BoardRect, BoardShape, BoardText, BoardTree, LinkCap, LinkCaption, TextStyling,
};
use ambre_core::hash::HashMap;
use ambre_core::index::Pos;
use ambre_core::{Board, Count, Elements, Px, Radians, Rgba, StoredBoard};
use kurbo::{BezPath, Point, Rect, Size};

use super::{
    ImportBatch, ImportConnector, ImportDepth, ImportElement, ImportError, ImportFrame,
    ImportGroup, ImportGroupRank, ImportRef, Limits,
};
use crate::logic::command::{InitContent, ToileCommand};
use crate::logic::document::values::{
    Anchor, ElementKind, ElementStyle, EndCaps, PathType, ShapeKind,
};
use crate::message::{Cap, FontSizeChoice, TEXT_FONT_SIZE_MAX, ToileConstruct};

/// The gap left between two Figma pages laid side by side, in board units.
const PAGE_GAP: Px<Board> = Px::new(200.0);

/// The share of its shorter side a rounded rectangle takes as its corner
/// radius: the file names a radius the board stores no copy of.
const ROUND_CORNER_SHARE: f64 = 0.1;

/// Map the board the boards module read to an atomic [`ImportBatch`].
///
/// # Errors
///
/// The limit errors of [`Limits`] when the board exceeds one, and
/// [`ImportError::Empty`] when the walk yields no element. No command
/// survives an error: the batch is atomic.
pub fn import_board(tree: &BoardTree, limits: &Limits) -> Result<ImportBatch, ImportError> {
    let format = match tree.format {
        BoardFormat::Figma => FileFormat::Figma,
        BoardFormat::Miro => FileFormat::Miro,
    };
    if tree.depth == BoardDepth::Exceeded {
        return Err(ImportError::TooDeep {
            limit: limits.max_depth,
        });
    }
    let mut walk = Walk {
        tree,
        limits,
        batch: ImportBatch::new(format),
        endpoints: HashMap::default(),
    };
    for loss in &tree.losses {
        let (construct, outcome) = construct_of(*loss);
        walk.batch.report.record(construct, outcome);
    }
    walk.root()?;
    walk.links();
    if walk.batch.commands.is_empty() {
        return Err(ImportError::Empty);
    }
    Ok(walk.batch)
}

/// What the report names for each loss of the module.
const fn construct_of(loss: BoardLoss) -> (ToileConstruct, Outcome) {
    match loss {
        BoardLoss::Picture => (ToileConstruct::Picture, Outcome::Dropped),
        BoardLoss::VectorPath => (ToileConstruct::VectorPath, Outcome::Dropped),
        BoardLoss::Embed => (ToileConstruct::Embed, Outcome::Dropped),
        BoardLoss::Card => (ToileConstruct::Card, Outcome::Dropped),
        BoardLoss::Table => (ToileConstruct::Table, Outcome::Dropped),
        BoardLoss::Widget => (ToileConstruct::Widget, Outcome::Dropped),
        BoardLoss::UnknownNode => (ToileConstruct::UnknownElement, Outcome::Dropped),
        BoardLoss::Effect => (ToileConstruct::Effect, Outcome::Dropped),
        BoardLoss::Rotation => (ToileConstruct::Rotation, Outcome::Approximated),
        BoardLoss::ComponentLink => (ToileConstruct::ComponentLink, Outcome::Dropped),
    }
}

struct Walk<'t> {
    tree: &'t BoardTree,
    limits: &'t Limits,
    batch: ImportBatch,
    /// The slot each node landed as, for the ends of a connector.
    endpoints: HashMap<Pos<BoardNode>, Pos<ImportElement>>,
}

impl Walk<'_> {
    /// Walk the root. A Figma page holds its own plane. In a file of several
    /// pages, each lands as a frame titled with its name. The frame lands
    /// right of the page before it, and the report says so (`TOILE-IO-145`).
    fn root(&mut self) -> Result<(), ImportError> {
        let children = self.children_of(BoardTree::ROOT);
        let pages = children
            .iter()
            .filter(|c| {
                self.tree
                    .get(**c)
                    .is_some_and(|n| matches!(n.kind, BoardKind::Page(_)))
            })
            .count();
        let mut right: Option<Px<Board>> = None;
        let tree = self.tree;
        for child in children {
            let Some(node) = tree.get(child) else {
                continue;
            };
            let BoardKind::Page(name) = &node.kind else {
                self.node(child, Count::<ImportDepth>::ZERO, Px::ZERO)?;
                continue;
            };
            let content = self.content_bounds(child);
            let shift = match (right, content) {
                (Some(right), Some(content)) => right + PAGE_GAP - Px::new(content.x0),
                _ => Px::ZERO,
            };
            if let Some(content) = content {
                right = Some(Px::<Board>::new(content.x1) + shift);
            }
            if pages < 2 {
                self.members(child, Count::<ImportDepth>::ZERO, shift)?;
                continue;
            }
            self.batch
                .report
                .record(ToileConstruct::Page, Outcome::Approximated);
            let Some(content) = content else {
                continue;
            };
            let rect = self
                .limits
                .clamp_rect(content + kurbo::Vec2::new(shift.get(), 0.0));
            let style = self.style(node, ElementKind::Frame);
            let slot = self.push(ElementKind::Frame, rect, InitContent::None, style, node)?;
            let members = self.members(child, Count::<ImportDepth>::ZERO, shift)?;
            self.batch.frames.push(ImportFrame {
                frame: slot,
                members,
                name: name.as_str().to_owned(),
                notes: None,
            });
        }
        Ok(())
    }

    fn children_of(&self, at: Pos<BoardNode>) -> Vec<Pos<BoardNode>> {
        self.tree
            .get(at)
            .map(|n| n.children.clone())
            .unwrap_or_default()
    }

    /// The union of the boxes under `at`, or `None` for a page with nothing.
    fn content_bounds(&self, at: Pos<BoardNode>) -> Option<Rect> {
        let mut stack = self.children_of(at);
        let mut union: Option<Rect> = None;
        // The module bounds the depth, and each node is pushed once, as the
        // arena is a tree.
        while let Some(pos) = stack.pop() {
            let Some(node) = self.tree.get(pos) else {
                continue;
            };
            let r = rect_of(node.bounds);
            union = Some(union.map_or(r, |u| u.union(r)));
            stack.extend(node.children.iter().copied());
        }
        union
    }

    /// Map the children of `at`, and return the refs of those that landed.
    fn members(
        &mut self,
        at: Pos<BoardNode>,
        depth: Count<ImportDepth>,
        shift: Px<Board>,
    ) -> Result<Vec<ImportRef>, ImportError> {
        self.limits.check_depth(depth)?;
        let mut members = Vec::new();
        for child in self.children_of(at) {
            if let Some(r) = self.node(child, depth.incremented(), shift)? {
                members.push(r);
            }
        }
        Ok(members)
    }

    /// Map one node, and return the ref of what it landed as.
    fn node(
        &mut self,
        pos: Pos<BoardNode>,
        depth: Count<ImportDepth>,
        shift: Px<Board>,
    ) -> Result<Option<ImportRef>, ImportError> {
        let tree = self.tree;
        let Some(node) = tree.get(pos) else {
            return Ok(None);
        };
        let rect = self.place(node.bounds, shift);
        match &node.kind {
            // A page or a root nested below the root is no structure the
            // board holds: its members land where they are.
            BoardKind::Root | BoardKind::Page(_) => {
                let members = self.members(pos, depth, shift)?;
                Ok(self.group_of(members))
            }
            BoardKind::Frame(title) => {
                let style = self.style(node, ElementKind::Frame);
                let slot = self.push(ElementKind::Frame, rect, InitContent::None, style, node)?;
                self.endpoints.insert(pos, slot);
                let members = self.members(pos, depth, shift)?;
                self.batch.frames.push(ImportFrame {
                    frame: slot,
                    members,
                    name: title.as_str().to_owned(),
                    notes: None,
                });
                Ok(Some(ImportRef::Slot(slot)))
            }
            BoardKind::Group => {
                let members = self.members(pos, depth, shift)?;
                Ok(self.group_of(members))
            }
            BoardKind::Shape(shape) => self.shape(pos, node, *shape, rect),
            BoardKind::Text => {
                let Some(text) = node.text.as_ref().filter(|t| !t.body.as_str().is_empty()) else {
                    self.batch
                        .report
                        .record(ToileConstruct::Text, Outcome::Dropped);
                    return Ok(None);
                };
                let slot = self.text(text, rect, node)?;
                self.endpoints.insert(pos, slot);
                Ok(Some(ImportRef::Slot(slot)))
            }
            BoardKind::Sticky => {
                let mut style = self.style(node, ElementKind::Sticky);
                let body = node.text.as_ref().map(|t| {
                    self.ink(t, &mut style);
                    t.body.as_str().to_owned()
                });
                let slot = self.push(
                    ElementKind::Sticky,
                    rect,
                    InitContent::Text(body.unwrap_or_default()),
                    style,
                    node,
                )?;
                self.endpoints.insert(pos, slot);
                Ok(Some(ImportRef::Slot(slot)))
            }
        }
    }

    /// A shape, its words as its label. A shape with no area lands with a
    /// text over it, the two grouped.
    fn shape(
        &mut self,
        pos: Pos<BoardNode>,
        node: &BoardItem,
        shape: BoardShape,
        rect: Rect,
    ) -> Result<Option<ImportRef>, ImportError> {
        let (kind, content) = match shape {
            BoardShape::Rect | BoardShape::RoundRect => (ShapeKind::Rect, InitContent::None),
            BoardShape::Ellipse => (ShapeKind::Ellipse, InitContent::None),
            BoardShape::Triangle => (ShapeKind::Triangle, InitContent::None),
            BoardShape::Line => (ShapeKind::Line, InitContent::None),
            BoardShape::Diamond => (ShapeKind::Path, InitContent::Path(diamond(rect))),
            BoardShape::Other => {
                self.batch
                    .report
                    .record(ToileConstruct::ForeignShape, Outcome::Approximated);
                (ShapeKind::Rect, InitContent::None)
            }
        };
        let mut style = self.style(node, ElementKind::Shape(kind));
        // A file draws its corners itself: a rectangle it did not round stays
        // square, whatever corner a board rectangle is born with.
        style.corner = if shape == BoardShape::RoundRect {
            stored(Px::new(
                rect.width().min(rect.height()) * ROUND_CORNER_SHARE,
            ))
        } else {
            Px::<StoredBoard>::ZERO
        };
        let words = node.text.as_ref().filter(|t| !t.body.as_str().is_empty());
        let shape_kind = ElementKind::Shape(kind);
        // A shape with an area carries its words as its own label, so they
        // resize and move with it (`TOILE-IO-142`, `TOILE-309`).
        if let Some(text) = words.filter(|_| shape_kind.carries_body()) {
            self.ink(text, &mut style);
            if let Some(size) = text.size {
                style.font.size = FontSizeChoice::picked(Some(size.at_most(TEXT_FONT_SIZE_MAX)));
            }
            let body = InitContent::Text(text.body.as_str().to_owned());
            let slot = self.push(shape_kind, rect, body, style, node)?;
            self.endpoints.insert(pos, slot);
            return Ok(Some(ImportRef::Slot(slot)));
        }
        let slot = self.push(shape_kind, rect, content, style, node)?;
        self.endpoints.insert(pos, slot);
        let Some(text) = words else {
            return Ok(Some(ImportRef::Slot(slot)));
        };
        // A line or an outline holds no label. Its words ride over it in a
        // group, so they move as the one node the file drew.
        let label = self.text(text, rect, node)?;
        Ok(self.group_of(vec![ImportRef::Slot(slot), ImportRef::Slot(label)]))
    }

    /// A text element over `rect`, at the size and in the ink the file
    /// names.
    fn text(
        &mut self,
        text: &BoardText,
        rect: Rect,
        node: &BoardItem,
    ) -> Result<Pos<ImportElement>, ImportError> {
        let mut style = ElementStyle {
            fill: None,
            stroke: None,
            stroke_w: Px::<StoredBoard>::ZERO,
            ..ElementStyle::default()
        };
        self.ink(text, &mut style);
        if let Some(size) = text.size {
            style.font.size = FontSizeChoice::picked(Some(size.at_most(TEXT_FONT_SIZE_MAX)));
        }
        self.push(
            ElementKind::Text,
            rect,
            InitContent::Text(text.body.as_str().to_owned()),
            style,
            node,
        )
    }

    /// The ink of a text, and the report of runs styled apart.
    fn ink(&mut self, text: &BoardText, style: &mut ElementStyle) {
        if let Some(color) = text.color {
            style.text_color = Some(color.to_rgba(ambre_core::Alpha::OPAQUE));
        }
        if text.styling == TextStyling::Mixed {
            self.batch
                .report
                .record(ToileConstruct::TextFormatting, Outcome::Approximated);
        }
    }

    /// The style of a node: its fill and its stroke over the kind's default.
    fn style(&mut self, node: &BoardItem, kind: ElementKind) -> ElementStyle {
        let mut style = ElementStyle::for_kind(kind);
        style.fill = match node.fill {
            BoardPaint::None => None,
            BoardPaint::Solid { .. } | BoardPaint::Other => self.paint(node.fill),
        };
        // A sticky note the file gave no colour keeps the board's own.
        if kind == ElementKind::Sticky && style.fill.is_none() {
            style.fill = ElementStyle::for_kind(kind).fill;
        }
        match node.stroke {
            Some(stroke) => {
                style.stroke = self.paint(stroke.paint);
                style.stroke_w = if style.stroke.is_some() {
                    stored(stroke.width)
                } else {
                    Px::<StoredBoard>::ZERO
                };
            }
            None => {
                style.stroke = None;
                style.stroke_w = Px::<StoredBoard>::ZERO;
            }
        }
        style
    }

    /// A solid paint as packed RGBA. A gradient or a picture fill is
    /// reported and lands as no paint.
    fn paint(&mut self, paint: BoardPaint) -> Option<Rgba> {
        match paint {
            BoardPaint::None => None,
            BoardPaint::Solid { color, opacity } => {
                Some(color.to_rgba(opacity.fade(ambre_core::Alpha::OPAQUE)))
            }
            BoardPaint::Other => {
                self.batch
                    .report
                    .record(ToileConstruct::NonSolidPaint, Outcome::Dropped);
                None
            }
        }
    }

    /// A group of `members`: none lands nothing, one passes through, and two
    /// or more push a group rebuilt after the creates.
    fn group_of(&mut self, members: Vec<ImportRef>) -> Option<ImportRef> {
        match members.as_slice() {
            [] => None,
            [only] => Some(*only),
            _ => {
                let rank = Pos::<ImportGroupRank>::from_usize(self.batch.groups.len());
                self.batch.groups.push(ImportGroup { members });
                Some(ImportRef::Group(rank))
            }
        }
    }

    /// The board box of `bounds`, moved right by `shift` and clamped. A side
    /// of zero, a Figma line, keeps one unit so the create accepts it.
    fn place(&self, bounds: BoardRect, shift: Px<Board>) -> Rect {
        let r = rect_of(bounds);
        let shift = shift.get();
        let r = Rect::new(
            r.x0 + shift,
            r.y0,
            r.x0 + shift + r.width().max(1.0),
            r.y0 + r.height().max(1.0),
        );
        self.limits.clamp_rect(r)
    }

    /// Append one create, its style and its rotation, and return its slot.
    fn push(
        &mut self,
        kind: ElementKind,
        rect: Rect,
        content: InitContent,
        style: ElementStyle,
        node: &BoardItem,
    ) -> Result<Pos<ImportElement>, ImportError> {
        // A connector counts against the bound as an element does: a file of
        // two shapes and a million links stays inside it (`TOILE-322`, audit
        // `W466`).
        self.limits.check_element_count(Count::<Elements>::of(
            self.batch.commands.len() + self.batch.connectors.len(),
        ))?;
        let slot = Pos::<ImportElement>::from_usize(self.batch.commands.len());
        self.batch.commands.push(ToileCommand::CreateElement {
            kind,
            at: rect.origin(),
            size: Size::new(rect.width(), rect.height()),
            content,
            fill: None,
            correlate: None,
        });
        self.batch.styles.push(Some(style));
        let rotation = if node.rotation.is_finite() {
            node.rotation
        } else {
            Radians::ZERO
        };
        if rotation != Radians::ZERO {
            self.batch
                .rotations
                .resize(self.batch.commands.len() - 1, Radians::ZERO);
            self.batch.rotations.push(rotation);
        }
        Ok(slot)
    }

    /// The connectors whose two ends landed. Any other is reported, as is a
    /// caption, which the board's connector does not carry.
    fn links(&mut self) {
        let tree = self.tree;
        for link in &tree.links {
            if link.caption == LinkCaption::Present {
                self.batch
                    .report
                    .record(ToileConstruct::ConnectorLabel, Outcome::Dropped);
            }
            let end = |pos: Option<Pos<BoardNode>>| pos.and_then(|p| self.endpoints.get(&p));
            let full = self
                .limits
                .check_element_count(Count::<Elements>::of(
                    self.batch.commands.len() + self.batch.connectors.len(),
                ))
                .is_err();
            let (Some(from), Some(to), false) = (end(link.from), end(link.to), full) else {
                self.batch
                    .report
                    .record(ToileConstruct::Connector, Outcome::Dropped);
                continue;
            };
            let cap = |c: LinkCap| match c {
                LinkCap::Plain => Cap::Plain,
                LinkCap::Arrow => Cap::Arrow,
            };
            let connector = ImportConnector {
                from: ImportRef::Slot(*from),
                from_anch: Anchor::Center,
                to: ImportRef::Slot(*to),
                to_anch: Anchor::Center,
                path_type: match link.line {
                    BoardLine::Straight => PathType::Straight,
                    BoardLine::Elbow => PathType::Elbow,
                    BoardLine::Curved => PathType::Curved,
                },
                arrows: EndCaps {
                    start: cap(link.start),
                    end: cap(link.end),
                },
            };
            self.batch.connectors.push(connector);
        }
    }
}

/// A box of the board.
fn rect_of(bounds: BoardRect) -> Rect {
    let (left, top) = (bounds.left.get(), bounds.top.get());
    Rect::new(
        left,
        top,
        left + bounds.width.get().max(0.0),
        top + bounds.height.get().max(0.0),
    )
}

/// A length stored in a style.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a style keeps its lengths in f32"
)]
fn stored(length: Px<Board>) -> Px<StoredBoard> {
    Px::<StoredBoard>::new(length.get() as f32)
}

/// The diamond inscribed in `rect`.
fn diamond(rect: Rect) -> BezPath {
    let c = rect.center();
    let mut path = BezPath::new();
    path.move_to(Point::new(c.x, rect.y0));
    path.line_to(Point::new(rect.x1, c.y));
    path.line_to(Point::new(c.x, rect.y1));
    path.line_to(Point::new(rect.x0, c.y));
    path.close_path();
    path
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "board_import_tests.rs"]
mod tests;

//! The Miro reader: the items of a Miro export, their corners and their
//! connectors.

use std::collections::BTreeMap;

use ambre_core::index::Pos;
use ambre_core::{Board, Bounded, Opacity, Px, Radians, Rgb, Validated};

use crate::boards::{
    BoardDepth, BoardFormat, BoardItem, BoardKind, BoardLine, BoardLink, BoardLoss, BoardNode,
    BoardPaint, BoardRect, BoardShape, BoardStroke, BoardText, BoardTree, LinkCap, LinkCaption,
    TextStyling,
};
use crate::engine::board::read::{Build, MAX_DEPTH};
use crate::engine::board::values::{
    has_inline_markup, hex_color, length, opacity, plain_text, points,
};
use crate::engine::json::Json;

/// The board of a Miro items answer: the `data` list, and the connectors in
/// it or beside it.
pub(super) fn miro(root: &Json<'_>) -> BoardTree {
    let mut build = Build::new();
    let items: Vec<&Json<'_>> = root
        .get("data")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .collect();
    let beside = root.get("connectors");
    let beside = beside
        .and_then(Json::as_array)
        .or_else(|| beside.and_then(|c| c.get("data")).and_then(Json::as_array));
    let mut connectors: Vec<&Json<'_>> = beside.into_iter().flatten().collect();
    // A B-tree, as `FigmaWalk::ids` is: the module draws no hash key.
    let index: BTreeMap<&str, usize> = items
        .iter()
        .enumerate()
        .filter_map(|(rank, item)| item.get("id").and_then(Json::as_str).map(|id| (id, rank)))
        .collect();
    let parents: Vec<Option<usize>> = items
        .iter()
        .map(|item| {
            item.get("parent")
                .and_then(|p| p.get("id"))
                .and_then(Json::as_str)
                .and_then(|id| index.get(id).copied())
        })
        .collect();
    let mut corners: Vec<Option<Corner>> = vec![None; items.len()];
    // Every node first, so a child finds its frame whatever the list order.
    let mut placed: Vec<Option<Pos<BoardNode>>> = Vec::with_capacity(items.len());
    for (rank, item) in items.iter().enumerate() {
        let corner = corner_of(rank, &items, &parents, &mut corners, &mut build.depth);
        let kind = match item.get("type").and_then(Json::as_str).unwrap_or_default() {
            "frame" => Some(BoardKind::Frame(Validated::new(
                item.get("data")
                    .and_then(|d| d.get("title"))
                    .and_then(Json::as_str)
                    .map(plain_text)
                    .unwrap_or_default(),
            ))),
            "shape" => Some(BoardKind::Shape(miro_shape(
                item.get("data").and_then(|d| d.get("shape")),
            ))),
            "sticky_note" => Some(BoardKind::Sticky),
            "text" => Some(BoardKind::Text),
            "connector" => {
                connectors.push(item);
                None
            }
            other => {
                build.losses.push(match other {
                    "image" => BoardLoss::Picture,
                    "embed" | "preview" | "document" | "app_card" => BoardLoss::Embed,
                    "card" => BoardLoss::Card,
                    "table" | "data_table_format" => BoardLoss::Table,
                    _ => BoardLoss::UnknownNode,
                });
                None
            }
        };
        placed.push(kind.map(|kind| {
            let item = miro_item(item, kind, corner);
            build.nodes.push(item)
        }));
    }
    // Then the tree: a child of a frame the reader mapped joins it, any other
    // item joins the root, in list order.
    for (rank, at) in placed.iter().enumerate() {
        let Some(at) = *at else { continue };
        let parent = parents
            .get(rank)
            .copied()
            .flatten()
            .filter(|_| !in_cycle(rank, &parents))
            .and_then(|p| placed.get(p).copied().flatten())
            .filter(|p| {
                build
                    .nodes
                    .get(*p)
                    .is_some_and(|n| matches!(n.kind, BoardKind::Frame(_)))
            })
            .unwrap_or(BoardTree::ROOT);
        if let Some(node) = build.nodes.get_mut(parent) {
            node.children.push(at);
        }
    }
    let links = connectors
        .iter()
        .map(|c| miro_link(c, &index, &placed))
        .collect();
    build.finish(links, BoardFormat::Miro)
}

/// Whether the parents of the item at `rank` lead back to it, or run deeper
/// than [`MAX_DEPTH`]. Such an item joins the root, so the tree stays a tree.
fn in_cycle(rank: usize, parents: &[Option<usize>]) -> bool {
    let mut at = rank;
    for _ in 0..=MAX_DEPTH {
        match parents.get(at).copied().flatten() {
            None => return false,
            Some(parent) if parent == rank => return true,
            Some(parent) => at = parent,
        }
    }
    true
}

/// The absolute top-left corner of an item, in board units.
#[derive(Debug, Clone, Copy)]
struct Corner {
    left: Px<Board>,
    top: Px<Board>,
}

/// The box of a Miro item: its `geometry`, where an absent side reads as
/// the other one.
fn miro_size(item: &Json<'_>) -> (Px<Board>, Px<Board>) {
    let geometry = item.get("geometry");
    let width = length(geometry.and_then(|g| g.get("width")));
    let height = length(geometry.and_then(|g| g.get("height")));
    let fallback = Px::<Board>::new(100.0);
    (
        width.or(height).unwrap_or(fallback),
        height.or(width).unwrap_or(fallback),
    )
}

/// The absolute corner of the item at `rank`. A position relative to its
/// parent's corner adds that corner, read first. A chain of parents deeper
/// than [`MAX_DEPTH`], a cycle included, reads from the canvas and marks the
/// board.
fn corner_of(
    rank: usize,
    items: &[&Json<'_>],
    parents: &[Option<usize>],
    corners: &mut [Option<Corner>],
    depth: &mut BoardDepth,
) -> Corner {
    // The chain from the item up to the first ancestor already placed.
    let mut chain = vec![rank];
    let mut at = rank;
    while let Some(parent) = parents.get(at).copied().flatten() {
        if corners.get(parent).copied().flatten().is_some() {
            break;
        }
        if chain.len() > MAX_DEPTH || chain.contains(&parent) {
            *depth = BoardDepth::Exceeded;
            break;
        }
        chain.push(parent);
        at = parent;
    }
    let mut corner = Corner {
        left: Px::ZERO,
        top: Px::ZERO,
    };
    for &rank in chain.iter().rev() {
        let Some(item) = items.get(rank) else {
            continue;
        };
        let position = item.get("position");
        let relative = position
            .and_then(|p| p.get("relativeTo"))
            .and_then(Json::as_str)
            == Some("parent_top_left");
        let base = parents
            .get(rank)
            .copied()
            .flatten()
            .and_then(|p| corners.get(p).copied().flatten())
            .filter(|_| relative)
            .unwrap_or(Corner {
                left: Px::ZERO,
                top: Px::ZERO,
            });
        let x = length(position.and_then(|p| p.get("x"))).unwrap_or(Px::ZERO);
        let y = length(position.and_then(|p| p.get("y"))).unwrap_or(Px::ZERO);
        let (width, height) = miro_size(item);
        let centred = position
            .and_then(|p| p.get("origin"))
            .and_then(Json::as_str)
            != Some("top_left");
        let (dx, dy) = if centred {
            (width * 0.5, height * 0.5)
        } else {
            (Px::ZERO, Px::ZERO)
        };
        corner = Corner {
            left: base.left + x - dx,
            top: base.top + y - dy,
        };
        if let Some(slot) = corners.get_mut(rank) {
            *slot = Some(corner);
        }
    }
    corner
}

/// The paint, the words and the rotation of a mapped Miro item.
fn miro_item(item: &Json<'_>, kind: BoardKind, corner: Corner) -> BoardItem {
    let (width, height) = miro_size(item);
    let style = item.get("style");
    let field = |key: &str| style.and_then(|s| s.get(key));
    let is_sticky = kind == BoardKind::Sticky;
    let is_text = kind == BoardKind::Text;
    let mut node = BoardItem::new(
        kind,
        BoardRect {
            left: corner.left,
            top: corner.top,
            width,
            height,
        },
    );
    let degrees = item
        .get("geometry")
        .and_then(|g| g.get("rotation"))
        .and_then(Json::as_f64)
        .filter(|d| d.is_finite())
        .unwrap_or(0.0);
    node.rotation = Radians::new(degrees.to_radians());
    let fill = field("fillColor");
    node.fill = if is_sticky {
        sticky_color(fill).map_or(BoardPaint::None, |color| BoardPaint::Solid {
            color,
            opacity: Bounded::<Opacity>::OPAQUE,
        })
    } else if is_text {
        BoardPaint::None
    } else {
        hex_color(fill).map_or(BoardPaint::None, |color| BoardPaint::Solid {
            color,
            opacity: opacity(field("fillOpacity")),
        })
    };
    node.stroke = hex_color(field("borderColor")).map(|color| BoardStroke {
        paint: BoardPaint::Solid {
            color,
            opacity: opacity(field("borderOpacity")),
        },
        width: length(field("borderWidth")).unwrap_or(Px::new(1.0)),
    });
    let content = item
        .get("data")
        .and_then(|d| d.get("content"))
        .and_then(Json::as_str)
        .filter(|c| !c.is_empty());
    node.text = content.map(|html| BoardText {
        body: Validated::new(plain_text(html)),
        size: points(field("fontSize")),
        color: hex_color(field("color")),
        styling: if has_inline_markup(html) {
            TextStyling::Mixed
        } else {
            TextStyling::Uniform
        },
    });
    node
}

/// The outline a Miro `shape` names.
fn miro_shape(shape: Option<&Json<'_>>) -> BoardShape {
    match shape.and_then(Json::as_str) {
        Some("rectangle" | "square") => BoardShape::Rect,
        Some("round_rectangle") => BoardShape::RoundRect,
        Some("circle" | "ellipse") => BoardShape::Ellipse,
        Some("triangle") => BoardShape::Triangle,
        Some("rhombus") => BoardShape::Diamond,
        _ => BoardShape::Other,
    }
}

/// A Miro connector, each end resolved through the items mapped.
fn miro_link(
    node: &Json<'_>,
    index: &BTreeMap<&str, usize>,
    placed: &[Option<Pos<BoardNode>>],
) -> BoardLink {
    let end = |key: &str| {
        node.get(key)
            .and_then(|e| e.get("id"))
            .and_then(Json::as_str)
            .and_then(|id| index.get(id))
            .and_then(|rank| placed.get(*rank).copied().flatten())
    };
    let style = node.get("style");
    let cap =
        |key: &str, absent: LinkCap| match style.and_then(|s| s.get(key)).and_then(Json::as_str) {
            None => absent,
            Some("none") => LinkCap::Plain,
            Some(_) => LinkCap::Arrow,
        };
    let captions = node.get("captions").and_then(Json::as_array);
    BoardLink {
        from: end("startItem"),
        to: end("endItem"),
        line: match node.get("shape").and_then(Json::as_str) {
            Some("straight") => BoardLine::Straight,
            Some("elbowed") => BoardLine::Elbow,
            _ => BoardLine::Curved,
        },
        start: cap("startStrokeCap", LinkCap::Plain),
        end: cap("endStrokeCap", LinkCap::Arrow),
        caption: if captions.is_some_and(|c| !c.is_empty()) {
            LinkCaption::Present
        } else {
            LinkCaption::Absent
        },
    }
}

/// The colour a Miro sticky note names: a word of its palette, or a hex
/// colour. The words map to the colours of Miro's palette.
fn sticky_color(value: Option<&Json<'_>>) -> Option<Rgb> {
    let bits: u32 = match value.and_then(Json::as_str)? {
        "gray" => 0x00E6_E6E6,
        "light_yellow" => 0x00FF_F9B1,
        "yellow" => 0x00F5_D128,
        "orange" => 0x00FF_9D48,
        "light_green" => 0x00D5_F692,
        "green" => 0x00C9_DF56,
        "dark_green" => 0x0093_D275,
        "cyan" => 0x0067_C6C0,
        "light_pink" => 0x00FF_CEE0,
        "pink" => 0x00EA_94BB,
        "violet" => 0x00BE_88C7,
        "red" => 0x00F2_4726,
        "light_blue" => 0x00A6_CCF5,
        "blue" => 0x006C_D8FA,
        "dark_blue" => 0x009E_A9FF,
        "black" => 0x0000_0000,
        _ => return hex_color(value),
    };
    let [_, r, g, b] = bits.to_be_bytes();
    Some(Rgb::from_channels(r, g, b))
}

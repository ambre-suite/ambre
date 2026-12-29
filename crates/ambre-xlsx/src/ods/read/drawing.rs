//! The frames and the shapes a table holds. A chart and a picture are read,
//! and the rest is counted and dropped.

use ambre_core::{Point, Px, Size};

use crate::cellref::CellRef;
use crate::floating::{Anchor, Corner, Tie};
use crate::ods::{Node, length_px};
use crate::opc::PartName;
use crate::report::{Outcome, Report, XlsxConstruct};

/// The elements of a drawing anchored in a sheet.
pub(super) const SHAPES: &[&str] = &[
    "frame",
    "g",
    "custom-shape",
    "rect",
    "ellipse",
    "circle",
    "line",
    "polygon",
    "polyline",
    "regular-polygon",
    "path",
    "connector",
    "caption",
    "measure",
    "control",
];

/// An object the content names, whose document or file is a part of its own.
pub(super) struct NamedObject {
    pub(super) anchor: Anchor,
    /// Its place in the stack, the lowest first.
    pub(super) stacked: i64,
    pub(super) description: String,
    pub(super) kind: NamedKind,
}

pub(super) enum NamedKind {
    /// The content of the chart document.
    Chart(PartName),
    /// The file of the picture.
    Picture(PartName),
}

/// What `frame` holds. A frame in a cell stands `at` it, and one of the sheet
/// itself at no cell. A text box is counted, and dropped.
pub(super) fn read_frame(
    frame: &Node,
    at: Option<CellRef>,
    report: &mut Report,
) -> Option<NamedObject> {
    let mut held = frame.children().iter();
    // A chart may keep a picture of itself, after its document. A drawing may
    // keep one Ambre does not store, before one it does.
    let first = held.find(|node| matches!(node.name(), "object" | "object-ole" | "image"));
    let (construct, kind) = match first.map(|node| (node.name(), node)) {
        Some(("object", object)) => {
            let folder = object.attr("href");
            let part = folder.and_then(|folder| PartName::new(&format!("{folder}/content.xml")));
            (XlsxConstruct::Chart, part.map(NamedKind::Chart))
        }
        Some(("object-ole", _)) => (XlsxConstruct::Chart, None),
        Some((_, image)) => {
            let stored = |node: &&Node| {
                let file = node.attr("href").unwrap_or_default().to_lowercase();
                node.name() == "image"
                    && [".png", ".jpg", ".jpeg"].iter().any(|e| file.ends_with(e))
            };
            let image = frame.children().iter().find(stored).unwrap_or(image);
            let part = image.attr("href").and_then(PartName::new);
            (XlsxConstruct::Picture, part.map(NamedKind::Picture))
        }
        None => (XlsxConstruct::Shape, None),
    };
    let object = kind.zip(anchor_of(frame, at)).map(|(kind, anchor)| {
        let description = frame.child("desc").map(Node::text).unwrap_or_default();
        let stacked = frame.attr("z-index").and_then(|z| z.parse().ok());
        NamedObject {
            anchor,
            stacked: stacked.unwrap_or(0),
            description: description.to_owned(),
            kind,
        }
    });
    if object.is_none() {
        report.record(construct, Outcome::Dropped);
    }
    object
}

/// How `frame` holds to the cells. One that names the cell of its end moves
/// and resizes with them.
fn anchor_of(frame: &Node, at: Option<CellRef>) -> Option<Anchor> {
    let length = |name| frame.attr(name).and_then(length_px);
    let zero = Px::new(0.0);
    let place = |x, y| Point::new(length(x).unwrap_or(zero), length(y).unwrap_or(zero));
    let from = at.map(|cell| Corner {
        cell,
        inset: place("x", "y"),
    });
    let end = frame
        .attr("end-cell-address")
        .and_then(|address| address.rsplit('.').next())
        .and_then(CellRef::parse);
    if let (Some(from), Some(cell)) = (from, end) {
        let inset = place("end-x", "end-y");
        return Some(Anchor::Between {
            from,
            to: Corner { cell, inset },
            tie: Tie::MovesAndSizes,
        });
    }
    let (width, height) = (length("width")?, length("height")?);
    if width.get() <= 0.0 || height.get() <= 0.0 {
        return None;
    }
    let size = Size::new(width, height);
    Some(match from {
        Some(from) => Anchor::Corner { from, size },
        None => Anchor::Page {
            at: place("x", "y"),
            size,
        },
    })
}

//! The frames and the shapes a table holds. A chart is read, and the rest is
//! counted and dropped.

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

/// A chart the content names, whose document is a part of its own.
pub(super) struct NamedChart {
    pub(super) anchor: Anchor,
    /// Its place in the stack, the lowest first.
    pub(super) stacked: i64,
    pub(super) description: String,
    /// The content of the chart document.
    pub(super) part: PartName,
}

/// What `frame` holds. A frame in a cell stands `at` it, and one of the sheet
/// itself at no cell. A picture and a text box are counted, and dropped.
pub(super) fn read_frame(
    frame: &Node,
    at: Option<CellRef>,
    report: &mut Report,
) -> Option<NamedChart> {
    let mut held = frame.children().iter();
    let kind = held.find(|node| matches!(node.name(), "object" | "object-ole" | "image"));
    let construct = match kind.map(Node::name) {
        Some("object" | "object-ole") => XlsxConstruct::Chart,
        Some(_) => XlsxConstruct::Picture,
        None => XlsxConstruct::Shape,
    };
    let chart = kind
        .filter(|node| node.name() == "object")
        .and_then(|object| object.attr("href"))
        .and_then(|folder| PartName::new(&format!("{folder}/content.xml")))
        .and_then(|part| {
            let description = frame.child("desc").map(Node::text).unwrap_or_default();
            Some(NamedChart {
                anchor: anchor_of(frame, at)?,
                stacked: frame
                    .attr("z-index")
                    .and_then(|z| z.parse().ok())
                    .unwrap_or(0),
                description: description.to_owned(),
                part,
            })
        });
    if chart.is_none() {
        report.record(construct, Outcome::Dropped);
    }
    chart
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

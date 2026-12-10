//! The shapes a table holds, counted and dropped.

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

/// The content of the drawing being read: a frame classified by its first
/// child, or a shape.
#[derive(Default)]
pub(super) struct Drawing {
    pub(super) depth: usize,
    frame: Option<Option<XlsxConstruct>>,
}

/// Count one drawing element that opens: a frame waits for its first child
/// to say what it holds, and a shape counts at once.
pub(super) fn read_drawing(name: &str, empty: bool, drawing: &mut Drawing, report: &mut Report) {
    let opens_shape = SHAPES.contains(&name);
    if drawing.depth == 0 && opens_shape {
        if name == "frame" {
            drawing.frame = Some(None);
        } else {
            report.record(XlsxConstruct::Shape, Outcome::Dropped);
        }
    } else if let Some(None) = drawing.frame {
        let kind = match name {
            "object" | "object-ole" => Some(XlsxConstruct::Chart),
            "image" => Some(XlsxConstruct::Picture),
            _ => None,
        };
        if kind.is_some() {
            drawing.frame = Some(kind);
        }
    }
    if opens_shape {
        if empty {
            if drawing.depth == 0 {
                end_drawing_at_top(drawing, report);
            }
        } else {
            drawing.depth += 1;
        }
    }
}

pub(super) fn end_drawing(drawing: &mut Drawing, report: &mut Report) {
    drawing.depth = drawing.depth.saturating_sub(1);
    if drawing.depth == 0 {
        end_drawing_at_top(drawing, report);
    }
}

fn end_drawing_at_top(drawing: &mut Drawing, report: &mut Report) {
    if let Some(kind) = drawing.frame.take() {
        report.record(kind.unwrap_or(XlsxConstruct::Shape), Outcome::Dropped);
    }
}

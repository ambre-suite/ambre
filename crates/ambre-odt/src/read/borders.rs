//! The edges of a table cell, as `fo:border` and its four twins name them
//! (`ambre-spec-prose-table-configuration.md section 3`).

use ambre_core::{BorderLine, PrintLength, Pt};
use ambre_docx::model::CellEdge;

use crate::read::points;
use crate::read::values::hex_color;
use crate::xml::{Element, Ns};

/// What a style says of one edge: `None` when it names none, and
/// `Some(None)` for an edge that draws nothing.
pub(super) type NamedEdge = Option<Option<CellEdge>>;

/// Whether each line a style names is one Prose draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineFit {
    Exact,
    Approximated,
}

/// The four edges cell properties name: top, left, bottom, right. A side's
/// own attribute wins over `fo:border`.
pub(super) fn cell_edges(properties: &Element) -> ([NamedEdge; 4], LineFit) {
    let all = properties.attr(Ns::Fo, "border");
    let mut fit = LineFit::Exact;
    let edges = ["border-top", "border-left", "border-bottom", "border-right"].map(|side| {
        let (edge, exact) =
            properties
                .attr(Ns::Fo, side)
                .or(all)
                .map_or((None, LineFit::Exact), |value| {
                    let (edge, exact) = edge_of(value);
                    (Some(edge), exact)
                });
        if exact == LineFit::Approximated {
            fit = LineFit::Approximated;
        }
        edge
    });
    (edges, fit)
}

/// The edge one border value names: a width, a line and a colour, in any
/// order. An edge of `none`, `hidden` or no width draws nothing. A line
/// Prose does not draw lands as a solid line of its width.
fn edge_of(value: &str) -> (Option<CellEdge>, LineFit) {
    // A value of no width weighs as the thin line of CSS, a pixel.
    let mut width = PrintLength::<Pt>::new(0.75);
    let mut word = "solid";
    let mut color = None;
    for token in value.split_whitespace() {
        if token.starts_with('#') {
            color = hex_color(token);
        } else if let Some(length) = points(token) {
            width = length;
        } else {
            word = token;
        }
    }
    let (line, fit) = match word {
        "none" | "hidden" => return (None, LineFit::Exact),
        "solid" => (BorderLine::solid_of(width), LineFit::Exact),
        "dashed" | "fine-dashed" => (BorderLine::Dashed, LineFit::Exact),
        "dotted" => (BorderLine::Dotted, LineFit::Exact),
        "double" | "double-thin" => (BorderLine::Double, LineFit::Exact),
        _ => (BorderLine::Solid, LineFit::Approximated),
    };
    if !width.get().is_finite() || width.get() <= 0.0 {
        return (None, fit);
    }
    (Some(CellEdge { width, line, color }), fit)
}

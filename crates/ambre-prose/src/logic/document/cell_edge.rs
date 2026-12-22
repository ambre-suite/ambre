//! The four edges of a table cell, one stored value per edge
//! (`PROSE-FEAT-435`). Each is read before the width and the colour an older
//! peer writes (`PROSE-FEAT-436`).

use ambre_core::{BorderLine, PrintLength, Pt};
use loro::{LoroTree, LoroValue, TreeID};

use super::keys::AttrKey;
use super::tree::attrs_read;
use crate::message::{CellEdge, CellEdges};

/// One side of a cell, and the two keys it is stored under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    /// The four sides, in the order of the stored keys.
    pub(crate) const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    /// The key of the whole edge.
    pub(crate) const fn pen_key(self) -> AttrKey {
        match self {
            Self::Top => AttrKey::EdgePenTop,
            Self::Bottom => AttrKey::EdgePenBottom,
            Self::Left => AttrKey::EdgePenLeft,
            Self::Right => AttrKey::EdgePenRight,
        }
    }

    /// The key of the width alone, which an older peer reads.
    pub(crate) const fn width_key(self) -> AttrKey {
        match self {
            Self::Top => AttrKey::EdgeTop,
            Self::Bottom => AttrKey::EdgeBottom,
            Self::Left => AttrKey::EdgeLeft,
            Self::Right => AttrKey::EdgeRight,
        }
    }

    /// The edge of `edges` on this side.
    pub(crate) fn of(self, edges: &CellEdges) -> Option<CellEdge> {
        match self {
            Self::Top => edges.top,
            Self::Bottom => edges.bottom,
            Self::Left => edges.left,
            Self::Right => edges.right,
        }
    }

    /// The slot of `edges` on this side.
    pub(crate) fn slot(self, edges: &mut CellEdges) -> &mut Option<CellEdge> {
        match self {
            Self::Top => &mut edges.top,
            Self::Bottom => &mut edges.bottom,
            Self::Left => &mut edges.left,
            Self::Right => &mut edges.right,
        }
    }
}

/// The stored value of one edge: its width in points, its line and its
/// colour, as `0.5 dashed #1f4e79`. No edge is a width of zero.
pub(crate) fn encode(edge: Option<CellEdge>) -> String {
    match edge {
        Some(edge) => format!(
            "{} {} {}",
            edge.width.get(),
            edge.line.css_word(),
            edge.colour
        ),
        None => format!("0 {} #000000", BorderLine::Solid.css_word()),
    }
}

/// The edge a stored value holds. A width that is not a finite number above
/// zero reads as no edge. A line Prose does not draw reads as solid.
pub(crate) fn parse(raw: &str) -> Option<CellEdge> {
    let mut parts = raw.split_whitespace();
    let width = parts.next()?.parse::<f32>().ok()?;
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    let line = parts.next().map_or(BorderLine::Solid, line_of);
    let colour = parts
        .next()
        .and_then(|raw| crate::message::mark::parse_color(raw).ok())
        .map_or(ambre_core::Rgb::from_bits(0), |c| c.rgb());
    Some(CellEdge {
        width: PrintLength::<Pt>::new(width),
        line,
        colour,
    })
}

/// The line a stored word names, solid for a word Prose does not draw.
fn line_of(word: &str) -> BorderLine {
    [
        BorderLine::Solid,
        BorderLine::Dashed,
        BorderLine::Dotted,
        BorderLine::Medium,
        BorderLine::Thick,
        BorderLine::Double,
    ]
    .into_iter()
    .find(|line| line.css_word() == word)
    .unwrap_or(BorderLine::Solid)
}

/// The four edges a cell stores. An edge key wins over the width an older
/// peer wrote. With no edge key, a width above zero reads as a solid line of
/// that width in the colour of the cell (`PROSE-FEAT-436`).
pub(crate) fn cell_edges(tree: &LoroTree, cell: &TreeID) -> CellEdges {
    let Some(attrs) = attrs_read(tree, cell) else {
        return CellEdges::default();
    };
    let value = |key| attrs.get(key).and_then(|value| value.into_value().ok());
    let colour = match value(AttrKey::EdgeColor) {
        Some(LoroValue::String(raw)) => crate::message::mark::parse_color(&raw)
            .ok()
            .map(|c| c.rgb()),
        _ => None,
    };
    let mut edges = CellEdges::default();
    for side in Side::ALL {
        let edge = match value(side.pen_key()) {
            Some(LoroValue::String(raw)) => parse(&raw),
            _ => {
                let width = match value(side.width_key()) {
                    Some(LoroValue::Double(n)) => Some(n as f32),
                    Some(LoroValue::I64(n)) => Some(n as f32),
                    _ => None,
                };
                width
                    .filter(|w| w.is_finite() && *w > 0.0)
                    .map(|w| CellEdge {
                        width: PrintLength::<Pt>::new(w),
                        line: BorderLine::Solid,
                        colour: colour.unwrap_or(ambre_core::Rgb::from_bits(0)),
                    })
            }
        };
        *side.slot(&mut edges) = edge;
    }
    edges
}

#[cfg(test)]
#[path = "cell_edge_tests.rs"]
mod tests;

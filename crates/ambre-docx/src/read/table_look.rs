//! The look of a Word table, flattened to each cell: the edges and the fill
//! its style, the table and the cell name
//! (`ambre-spec-prose-table-configuration.md section 3`). Each cell lands
//! with its four edges.
//!
//! A cell's own edge wins over the table's, and the table's over its
//! style's. An outer edge of the table falls to the outer cells, an inside
//! edge to the cells within. The style's first row reaches the first row
//! when the table looks for it.

use ambre_core::Flag as _;
use ambre_core::{BorderLine, PrintLength, Rgb};

use crate::construct::WordConstruct;
use crate::model::{CellBorder, CellEdge, TableRow};
use crate::read::state::{Exactness, Reader};
use crate::read::values::{hex_color, on_off};
use crate::report::Outcome;
use crate::xml::{Element, Ns};

/// The most styles a chain of `w:basedOn` climbs, against a loop.
const MOST_BASES: usize = 16;

/// What a border element says of one edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Named {
    /// The element names no such edge: the level below decides.
    #[default]
    Unnamed,
    /// The element names an edge that draws nothing.
    Nil,
    /// The element names an edge that draws.
    Drawn(CellEdge),
}

impl Named {
    fn or(self, below: Self) -> Self {
        match self {
            Self::Unnamed => below,
            named => named,
        }
    }

    fn edge(self) -> Option<CellEdge> {
        match self {
            Self::Drawn(edge) => Some(edge),
            Self::Unnamed | Self::Nil => None,
        }
    }
}

/// The edges a `w:tblBorders` or a `w:tcBorders` names. A cell names no
/// inside edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct NamedEdges {
    top: Named,
    left: Named,
    bottom: Named,
    right: Named,
    inside_h: Named,
    inside_v: Named,
}

impl NamedEdges {
    fn or(self, below: Self) -> Self {
        Self {
            top: self.top.or(below.top),
            left: self.left.or(below.left),
            bottom: self.bottom.or(below.bottom),
            right: self.right.or(below.right),
            inside_h: self.inside_h.or(below.inside_h),
            inside_v: self.inside_v.or(below.inside_v),
        }
    }
}

/// What a table style draws: its edges and its fill, then those of its
/// first row.
#[derive(Clone, Copy, Debug)]
pub(super) struct TableLook {
    edges: NamedEdges,
    fill: Option<Rgb>,
    first_edges: NamedEdges,
    first_fill: Option<Rgb>,
    /// Whether the style draws a part the reader does not flatten: a band,
    /// a last row or a column of its own.
    parts: Exactness,
    /// Whether a line of the style is one Prose does not draw.
    lines: Exactness,
}

impl Default for TableLook {
    fn default() -> Self {
        Self {
            edges: NamedEdges::default(),
            fill: None,
            first_edges: NamedEdges::default(),
            first_fill: None,
            parts: Exactness::Exact,
            lines: Exactness::Exact,
        }
    }
}

impl TableLook {
    /// The look `style` sets itself, under no style it is based on.
    pub(super) fn read(style: &Element) -> Self {
        let (edges, mut lines) = read_edges(
            style
                .child(Ns::W, "tblPr")
                .and_then(|p| p.child(Ns::W, "tblBorders")),
        );
        let mut look = Self {
            edges,
            fill: fill_of(style.child(Ns::W, "tcPr")),
            ..Self::default()
        };
        for part in style.elements().filter(|e| e.is(Ns::W, "tblStylePr")) {
            let cell = part.child(Ns::W, "tcPr");
            if part.w_attr("type") == Some("firstRow") {
                let (edges, fit) = read_edges(cell.and_then(|c| c.child(Ns::W, "tcBorders")));
                look.first_edges = edges;
                look.first_fill = fill_of(cell);
                lines = worst(lines, fit);
            } else if cell.is_some() {
                look.parts = Exactness::Approximated;
            }
        }
        look.lines = lines;
        look
    }

    /// The look of `self` over the look of the style it is based on.
    fn or(self, below: Self) -> Self {
        Self {
            edges: self.edges.or(below.edges),
            fill: self.fill.or(below.fill),
            first_edges: self.first_edges.or(below.first_edges),
            first_fill: self.first_fill.or(below.first_fill),
            parts: worst(self.parts, below.parts),
            lines: worst(self.lines, below.lines),
        }
    }
}

/// The edges `borders` names, and whether each line is one Prose draws.
pub(super) fn read_edges(borders: Option<&Element>) -> (NamedEdges, Exactness) {
    let mut edges = NamedEdges::default();
    let mut fit = Exactness::Exact;
    for element in borders.into_iter().flat_map(Element::elements) {
        let slot = match element.name() {
            "top" => &mut edges.top,
            "left" | "start" => &mut edges.left,
            "bottom" => &mut edges.bottom,
            "right" | "end" => &mut edges.right,
            "insideH" => &mut edges.inside_h,
            "insideV" => &mut edges.inside_v,
            _ => continue,
        };
        let (named, exact) = edge_of(element);
        *slot = named;
        fit = worst(fit, exact);
    }
    (edges, fit)
}

/// The edge one border element names. Its width is in eighths of a point,
/// a half point when the element gives none.
fn edge_of(element: &Element) -> (Named, Exactness) {
    let val = match element.w_attr("val") {
        None | Some("nil" | "none") => return (Named::Nil, Exactness::Exact),
        Some(val) => val,
    };
    let eighths = element
        .w_attr("sz")
        .and_then(|sz| sz.parse::<u16>().ok())
        .unwrap_or(4);
    let width = PrintLength::new(f32::from(eighths) / 8.0);
    let (line, exact) = line_of(val, width);
    let edge = CellEdge {
        width,
        line,
        color: element.w_attr("color").and_then(hex_color),
    };
    (Named::Drawn(edge), exact)
}

/// The line a `w:val` names. A single line weighs as its width does. A
/// line Prose does not draw lands as a solid line of its width.
fn line_of(val: &str, width: PrintLength<ambre_core::Pt>) -> (BorderLine, Exactness) {
    let line = match val {
        "single" | "thick" => BorderLine::solid_of(width),
        "dashed" | "dashSmallGap" => BorderLine::Dashed,
        "dotted" => BorderLine::Dotted,
        "double" => BorderLine::Double,
        _ => return (BorderLine::Solid, Exactness::Approximated),
    };
    (line, Exactness::Exact)
}

/// The fill a `w:tcPr` names with its `w:shd`.
pub(super) fn fill_of(cell: Option<&Element>) -> Option<Rgb> {
    cell.and_then(|c| c.child(Ns::W, "shd"))
        .and_then(|s| s.w_attr("fill"))
        .and_then(hex_color)
}

const fn worst(a: Exactness, b: Exactness) -> Exactness {
    match (a, b) {
        (Exactness::Exact, Exactness::Exact) => Exactness::Exact,
        _ => Exactness::Approximated,
    }
}

impl Reader {
    /// The look of the style `id`, over the styles it is based on.
    fn table_look(&self, id: &str) -> TableLook {
        let mut look = TableLook::default();
        let mut next = Some(id);
        for _ in 0..MOST_BASES {
            let Some(style) = next.and_then(|id| self.styles.get(id)) else {
                break;
            };
            look = look.or(style.table);
            next = style.based_on.as_deref();
        }
        look
    }

    /// Flatten the look of `table` onto each cell of `rows`: its edges, then
    /// its fill where the cell names none. `named` holds the edges each cell
    /// names, cell for cell.
    pub(super) fn flatten_table(
        &mut self,
        table: &Element,
        rows: &mut [TableRow],
        named: &[Vec<(NamedEdges, Exactness)>],
    ) {
        let properties = table.child(Ns::W, "tblPr");
        let look = properties
            .and_then(|p| p.child(Ns::W, "tblStyle"))
            .and_then(|s| s.w_attr("val"))
            .map(|id| self.table_look(id))
            .unwrap_or_default();
        let (own, own_fit) = read_edges(properties.and_then(|p| p.child(Ns::W, "tblBorders")));
        let edges = own.or(look.edges);
        let first_row = first_row_looked(properties);
        let cols = rows
            .iter()
            .map(|row| {
                row.cells
                    .iter()
                    .map(|cell| usize::from(cell.span.get()))
                    .sum()
            })
            .max()
            .unwrap_or(0);
        let last = rows.len().saturating_sub(1);
        let mut lines = worst(own_fit, look.lines);
        for (index, (row, named)) in rows.iter_mut().zip(named).enumerate() {
            let first = index == 0 && first_row == FirstRow::Looked;
            let mut col = 0;
            for (cell, (cell_edges, fit)) in row.cells.iter_mut().zip(named) {
                lines = worst(lines, *fit);
                let mut cell_edges = *cell_edges;
                if first {
                    cell_edges = cell_edges.or(look.first_edges);
                }
                let end = col + usize::from(cell.span.get());
                let top = cell_edges.top.or(if index == 0 {
                    edges.top
                } else {
                    edges.inside_h
                });
                let bottom = cell_edges.bottom.or(if index == last {
                    edges.bottom
                } else {
                    edges.inside_h
                });
                let left = cell_edges
                    .left
                    .or(if col == 0 { edges.left } else { edges.inside_v });
                let right = cell_edges.right.or(if end >= cols {
                    edges.right
                } else {
                    edges.inside_v
                });
                // An edge no level names draws nothing, as Word lays it out.
                cell.border = Some(CellBorder {
                    top: top.edge(),
                    left: left.edge(),
                    bottom: bottom.edge(),
                    right: right.edge(),
                });
                let first_fill = if first { look.first_fill } else { None };
                cell.fill = cell.fill.or(first_fill).or(look.fill);
                col = end;
            }
        }
        if lines == Exactness::Approximated {
            self.report
                .record(WordConstruct::BorderLine, Outcome::Approximated);
        }
        if look.parts == Exactness::Approximated {
            self.report
                .record(WordConstruct::Table, Outcome::Approximated);
        }
    }
}

ambre_core::define_flag! {
    /// Whether a table looks for the first row of its style.
    enum FirstRow {
        /// The first row takes the look of the whole table.
        Plain,
        /// The first row takes the look the style gives it.
        Looked,
    }
}

/// Whether the table looks for the first row of its style, from
/// `w:tblLook`: its `w:firstRow`, or the bit `0x0020` of its older `w:val`.
fn first_row_looked(properties: Option<&Element>) -> FirstRow {
    let Some(look) = properties.and_then(|p| p.child(Ns::W, "tblLook")) else {
        return FirstRow::Plain;
    };
    FirstRow::from_bool(match look.w_attr("firstRow") {
        Some(value) => on_off(Some(value)),
        None => look
            .w_attr("val")
            .and_then(|val| u16::from_str_radix(val, 16).ok())
            .is_some_and(|bits| bits & 0x0020 != 0),
    })
}

//! The measure of a table: the width of its columns, the style of its cells,
//! and the blocks each cell holds (`features/ambre-spec-prose-tables.md`).

use super::note_plan::NotePlan;
use super::pass::{Place, Walk, walk};
use crate::logic::document;
use crate::logic::layout::measure::{BlockLine, Measurer, TextMetrics};
use crate::logic::layout::place::{MeasuredBlock, NoteCall};
use crate::logic::layout::run::{CellBorderPx, CellShape, CellStyle, TableShape};
use crate::logic::tables::{Grid, surviving_regions};
use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::index::{IdxVec, Len, Pos, Span};
use ambre_core::{Doc, PrintLength, Pt, Px};
use loro::{LoroDoc, LoroTree, LoroValue, TreeID};
use std::collections::{HashMap, HashSet};

/// The calls the blocks of a table's cells hold, each on its cell's row. A
/// row is the line a table breaks at (`PROSE-071`).
pub(super) fn table_calls(scope: &Walk<'_>, table: &TreeID) -> Vec<NoteCall> {
    let mut out = Vec::new();
    for (row_index, row) in document::children_of(scope.tree, Some(*table))
        .iter()
        .enumerate()
    {
        let line = Pos::<BlockLine>::from_usize(row_index);
        for cell in document::children_of(scope.tree, Some(*row)) {
            for block in document::children_of(scope.tree, Some(cell)) {
                out.extend(
                    scope
                        .notes
                        .calls_of(&block)
                        .iter()
                        .filter_map(|(_, note)| scope.notes.call(note, line)),
                );
            }
        }
    }
    out
}

/// A table, measured per row: the tallest cell of each row decides its height.
///
/// The line tops the result carries are the row boundaries, which is what
/// makes a table break between two rows and never inside one (`PROSE-071`).
///
/// A column is as wide as the table's width list says. When the list does not
/// match the grid, each column takes an equal share of the text width.
/// A merged region is one cell as wide as its columns. When its text is
/// taller than the rows it spans, the last of them grows. A covered cell is
/// neither measured nor placed (`PROSE-FEAT-048`). The padding narrows the
/// text and adds to the cell's height on both sides (`PROSE-UI-180`).
pub(super) fn table_metrics(
    measurer: &mut Measurer,
    document: &LoroDoc,
    tree: &LoroTree,
    defaults: &document::DocDefaults,
    table: &TreeID,
    content_width: Px<Doc>,
) -> (TextMetrics, TableShape) {
    let Some(grid) = Grid::read(tree, table) else {
        let empty = TextMetrics {
            text_height: Px::<Doc>::ZERO,
            line_count: Len::<BlockLine>::ZERO,
            line_tops: vec![Px::<Doc>::ZERO],
        };
        return (empty, TableShape::default());
    };
    let cols = grid.cells.iter().map(Vec::len).max().unwrap_or(0);
    let widths = column_widths(
        &document::col_widths(tree, table),
        Len::<Col>::of(cols),
        content_width,
    );
    let mut col_x = Vec::with_capacity(cols + 1);
    col_x.push(Px::<Doc>::ZERO);
    for width in &widths {
        col_x.push(col_x.last().copied().unwrap_or(Px::<Doc>::ZERO) + *width);
    }
    let (regions, _) = surviving_regions(&grid, &document::regions(tree, table));
    let covered: HashSet<CellPos> = regions
        .iter()
        .flat_map(|(_, rect)| rect.cells().filter(move |at| *at != rect.top_left))
        .collect();

    let mut cells = Vec::new();
    let mut heights = Vec::new();
    for (row, row_cells) in grid.cells.iter().enumerate() {
        for (col, cell) in row_cells.iter().enumerate() {
            let at = CellPos::new(Pos::<Row>::from_usize(row), Pos::<Col>::from_usize(col));
            if covered.contains(&at) {
                continue;
            }
            let last = regions
                .iter()
                .find(|(_, rect)| rect.top_left == at)
                .map_or(at, |(_, rect)| rect.bottom_right);
            let x = col_x.get(col).copied().unwrap_or(Px::<Doc>::ZERO);
            let right_x = col_x.get(last.col.next().to_usize()).copied().unwrap_or(x);
            let width = right_x - x;
            let style = cell_style(tree, cell);
            let text_width = (width - style.padding * 2.0).max(Px::<Doc>::ZERO);
            let stacked = cell_blocks(measurer, document, tree, defaults, cell, text_width);
            let mut top = Px::<Doc>::ZERO;
            let mut blocks = Vec::new();
            for block in stacked {
                top += block.space_before;
                if let Some(run) = block.run {
                    blocks.push((block.block_id, top, run));
                }
                top += block.height + block.space_after;
            }
            heights.push(top + style.padding * 2.0);
            cells.push(CellShape {
                cell: *cell,
                x,
                width,
                rows: Span::<Row>::new(at.row, last.row.next()),
                blocks: blocks.into(),
                content_height: top,
                style,
            });
        }
    }

    // Single-row cells first, then each region takes what it lacks from the
    // last row it spans.
    let mut row_heights: IdxVec<Row, Px<Doc>> = vec![Px::<Doc>::ZERO; grid.rows.len()].into();
    for (cell, height) in cells.iter().zip(&heights) {
        if cell.rows.len() == Len::<Row>::ONE
            && let Some(slot) = row_heights.get_mut(cell.rows.start)
        {
            *slot = slot.max(*height);
        }
    }
    for (cell, height) in cells.iter().zip(&heights) {
        if cell.rows.len() > Len::<Row>::ONE {
            // A span the grid does not hold whole sums to nothing, as the
            // slice read gave before the rows were typed.
            let spanned: Px<Doc> = row_heights
                .as_slice()
                .get(cell.rows.to_usize_range())
                .map_or(Px::<Doc>::ZERO, |rows| rows.iter().copied().sum());
            if let Some(last) = cell.rows.last().and_then(|row| row_heights.get_mut(row)) {
                *last += (*height - spanned).max(Px::<Doc>::ZERO);
            }
        }
    }
    let mut row_tops = IdxVec::<Row, _>::from(vec![Px::<Doc>::ZERO]);
    let mut height = Px::<Doc>::ZERO;
    for row_height in &row_heights {
        height += *row_height;
        row_tops.push(height);
    }
    let metrics = TextMetrics {
        text_height: height,
        line_count: row_heights.len().as_axis::<BlockLine>(),
        line_tops: row_tops.as_slice().to_vec(),
    };
    (
        metrics,
        TableShape {
            row_tops,
            cells: cells.into(),
        },
    )
}

/// Each column's width in pixels. The stored widths are points, one per
/// column. A list that does not match the grid, or holds an unusable width,
/// gives every column an equal share.
pub(crate) fn column_widths(
    stored: &[PrintLength<Pt>],
    cols: Len<Col>,
    content_width: Px<Doc>,
) -> Vec<Px<Doc>> {
    let usable = Len::<Col>::of(stored.len()) == cols
        && stored
            .iter()
            .all(|width| width.is_finite() && *width > PrintLength::<Pt>::ZERO);
    if usable {
        stored.iter().map(|width| width.to_doc_px()).collect()
    } else {
        let share = if cols.is_zero() {
            content_width
        } else {
            content_width / cols.get() as f32
        };
        vec![share; cols.to_usize()]
    }
}

/// The look a cell stores. A value that does not parse, or a width that is
/// negative or not finite, reads as absent.
pub(crate) fn cell_style(tree: &LoroTree, cell: &TreeID) -> CellStyle {
    let Some(attrs) = document::attrs_read(tree, cell) else {
        return CellStyle::default();
    };
    let length = |key| {
        number_at(&attrs, key)
            .filter(|pt| pt.is_finite() && *pt >= 0.0)
            .map(|pt| PrintLength::<Pt>::new(pt).to_doc_px())
    };
    let colour = |key| {
        string_at(&attrs, key).and_then(|raw| crate::logic::document::mark::parse_color(&raw).ok())
    };
    let edges = [
        length(document::AttrKey::EdgeTop),
        length(document::AttrKey::EdgeBottom),
        length(document::AttrKey::EdgeLeft),
        length(document::AttrKey::EdgeRight),
    ];
    let [top, bottom, left, right] = edges;
    let border = edges.iter().any(Option::is_some).then(|| CellBorderPx {
        top: top.unwrap_or(Px::<Doc>::ZERO),
        bottom: bottom.unwrap_or(Px::<Doc>::ZERO),
        left: left.unwrap_or(Px::<Doc>::ZERO),
        right: right.unwrap_or(Px::<Doc>::ZERO),
        color: colour(document::AttrKey::EdgeColor),
    });
    let valign = number_at(&attrs, document::AttrKey::VAlign)
        .and_then(|code| u8::try_from(code as i64).ok())
        .and_then(crate::message::VAlign::from_code)
        .unwrap_or(crate::message::VAlign::Top);
    CellStyle {
        fill: colour(document::AttrKey::CellBg),
        border,
        padding: length(document::AttrKey::Padding).unwrap_or(Px::<Doc>::ZERO),

        valign,
    }
}

/// One cell: the blocks it holds, measured at its width.
fn cell_blocks(
    measurer: &mut Measurer,
    document: &LoroDoc,
    tree: &LoroTree,
    defaults: &document::DocDefaults,
    cell: &TreeID,
    width: Px<Doc>,
) -> Vec<MeasuredBlock> {
    let mut stacked = Vec::new();
    let empty = HashMap::new();
    let no_pages = HashMap::new();
    let scope = Walk {
        document,
        tree,
        defaults,
        content_width: width,
        cached: &empty,
        previous: &empty,
        toc_pages: &no_pages,
        notes: &NotePlan::default(),
        keep: None,
        consumed: std::cell::Cell::new(Px::<Doc>::ZERO),
        place: Place::Cell,
    };
    // The cell is checked once, and the walk below it reads each block in one
    // lookup (`PROSE-140`).
    let Some(cell) = document::live(tree, cell) else {
        return stacked;
    };
    for child in document::live_children(tree, Some(cell)) {
        walk(measurer, &scope, child, &mut stacked);
    }
    stacked
}

/// A number an attribute holds, whichever number shape it was written in.
fn number_at(attrs: &document::Fields<document::AttrKey>, key: document::AttrKey) -> Option<f32> {
    match attrs.get(key).and_then(|value| value.into_value().ok())? {
        LoroValue::Double(number) => Some(number as f32),
        LoroValue::I64(number) => Some(number as f32),
        _ => None,
    }
}

/// A string an attribute holds.
fn string_at(
    attrs: &document::Fields<document::AttrKey>,
    key: document::AttrKey,
) -> Option<String> {
    match attrs.get(key).and_then(|value| value.into_value().ok())? {
        LoroValue::String(text) => Some(text.to_string()),
        _ => None,
    }
}

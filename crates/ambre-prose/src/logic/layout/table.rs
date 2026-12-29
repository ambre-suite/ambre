//! The measure of a table: the width of its columns, the style of its cells,
//! and the blocks each cell holds (`features/ambre-spec-prose-tables.md`).

use super::gap::Spaces;
use super::pass::{Place, Walk, walk};
use crate::logic::document;
use crate::logic::layout::measure::{BlockLine, Measurer, TextMetrics};
use crate::logic::layout::place::{MeasuredBlock, NoteCall};
use crate::logic::layout::run::{CellBorderPx, CellShape, CellStyle, EdgePen, TableShape};
use crate::logic::tables::{Grid, surviving_regions};
use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::index::{IdxVec, Len, Pos, Span};
use ambre_core::{Doc, PrintLength, Pt, Px};
use loro::{LoroTree, LoroValue, TreeID};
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
                        .filter_map(|(at, note)| scope.notes.call(note, (block, *at), line)),
                );
            }
        }
    }
    out
}

/// A table, measured per row: the tallest cell of each row decides its height.
///
/// The line tops the result carries are the row boundaries. Inside a row,
/// they are also the heights that cut no line of its cells. A table breaks
/// between two lines, never across one (`PROSE-071`, `PROSE-FEAT-369`).
///
/// A column is as wide as the table's width list says. When the list does not
/// match the grid, each column takes an equal share of the text width.
/// A merged region is one cell as wide as its columns. When its text is
/// taller than the rows it spans, the last of them grows. A covered cell is
/// neither measured nor placed (`PROSE-FEAT-048`). The padding narrows the
/// text and adds to the cell's height on both sides (`PROSE-UI-180`).
pub(super) fn table_metrics(
    measurer: &mut Measurer,
    outer: &Walk<'_>,
    table: &TreeID,
    content_width: Px<Doc>,
) -> (TextMetrics, TableShape) {
    let tree = outer.tree;
    let Some(grid) = Grid::read(tree, table) else {
        let empty = TextMetrics {
            text_height: Px::<Doc>::ZERO,
            line_count: Len::<BlockLine>::ZERO,
            line_tops: vec![Px::<Doc>::ZERO],
            cut_foot: Px::<Doc>::ZERO,
        };
        return (empty, TableShape::default());
    };
    let cols = grid.cells.iter().map(Vec::len).max().unwrap_or(0);
    let widths = column_widths(
        &document::col_widths(tree, table),
        Len::<Col>::of(cols),
        content_width,
    );
    // The place moves the whole grid within the text column (`PROSE-UI-483`).
    let spare = (content_width - widths.iter().copied().sum::<Px<Doc>>()).max(Px::<Doc>::ZERO);
    let place = document::table_place(tree, table);
    let start = match place {
        crate::message::TablePlace::Left => Px::<Doc>::ZERO,
        crate::message::TablePlace::Centre => spare * 0.5,
        crate::message::TablePlace::Right => spare,
    };
    let mut col_x = Vec::with_capacity(cols + 1);
    col_x.push(start);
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
    // Where each cell may be cut, from the top of its text: between two of
    // its lines, and the end of its text.
    let mut cuts: Vec<Vec<Px<Doc>>> = Vec::new();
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
            // The edges narrow the text as the padding does (`PROSE-IO-171`).
            let narrowing = style
                .border
                .as_ref()
                .map_or(Px::<Doc>::ZERO, CellBorderPx::narrowing);
            let text_width = (width - style.padding * 2.0 - narrowing).max(Px::<Doc>::ZERO);
            let stacked = cell_blocks(measurer, outer, cell, text_width);
            let mut top = Px::<Doc>::ZERO;
            let mut blocks = Vec::new();
            let mut cell_cuts = Vec::new();
            // A cell adds the two spaces between two texts.
            let mut above: Option<Spaces> = None;
            for block in stacked {
                let spaces = Spaces::of(&block);
                top += above.map_or(block.space_before, |above| {
                    let (after, before) = above.toward(spaces);
                    after + before
                });
                above = Some(spaces);
                match &block.metrics {
                    Some(metrics) => {
                        cell_cuts.extend(metrics.line_tops.iter().skip(1).map(|line| top + *line))
                    }
                    None => cell_cuts.push(top + block.height),
                }
                if let Some(run) = block.run {
                    blocks.push((block.block_id, top, run));
                }
                top += block.height;
            }
            top += above.map_or(Px::<Doc>::ZERO, Spaces::under);
            heights.push(top + style.padding * 2.0);
            cuts.push(cell_cuts);
            cells.push(CellShape {
                cell: *cell,
                x,
                width,
                rows: Span::<Row>::new(at.row, last.row.next()),
                cols: Span::<Col>::new(at.col, last.col.next()),
                blocks: blocks.into(),
                content_height: top,
                style,
            });
        }
    }

    // Single-row cells first, then each region takes what it lacks from the
    // last row it spans. A row keeps the height it stores at least
    // (`PROSE-IO-171`).
    let mut row_heights: IdxVec<Row, Px<Doc>> = grid
        .rows
        .iter()
        .map(|row| row_min_height(tree, row).map_or(Px::<Doc>::ZERO, PrintLength::to_doc_px))
        .collect::<Vec<_>>()
        .into();
    for (cell, height) in cells.iter().zip(&heights) {
        if cell.rows.len() == Len::<Row>::ONE
            && let Some(slot) = row_heights.get_mut(cell.rows.start)
        {
            *slot = slot.max(*height);
        }
    }
    // The line above a row takes its width from the row, as Word counts it
    // (`PROSE-IO-171`). The width is the widest top edge of the cells the row
    // starts. The last row holds the line below it too.
    let widest = |starts: &dyn Fn(&CellShape) -> bool, pick: fn(&CellBorderPx) -> Px<Doc>| {
        cells
            .iter()
            .filter(|cell| starts(cell))
            .filter_map(|cell| cell.style.border.as_ref().map(pick))
            .fold(Px::<Doc>::ZERO, Px::max)
    };
    let last_row = grid.rows.len().checked_sub(1);
    for (index, slot) in row_heights.iter_mut().enumerate() {
        *slot += widest(&|cell| cell.rows.start.to_usize() == index, |border| {
            border.top
        });
        if Some(index) == last_row {
            *slot += widest(
                &|cell| cell.rows.last().map(Pos::to_usize) == Some(index),
                |border| border.bottom,
            );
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
    let whole: Vec<ambre_prose_form::RowSplit> =
        grid.rows.iter().map(|row| row_whole(tree, row)).collect();
    let break_tops = break_tops(&cells, &heights, &cuts, &row_tops, &whole);
    let metrics = TextMetrics {
        text_height: height,
        line_count: Len::<BlockLine>::of(break_tops.len().saturating_sub(1)),
        line_tops: break_tops.clone(),
        // A cut draws the bottom edge of the row above it (`PROSE-IO-171`).
        cut_foot: cells
            .iter()
            .filter_map(|cell| cell.style.border.as_ref().map(|border| border.bottom))
            .fold(Px::<Doc>::ZERO, Px::max),
    };
    (
        metrics,
        TableShape {
            row_tops,
            break_tops,
            cells: cells.into(),
            col_x: col_x.into(),
            place,
            header_rows: document::header_rows(tree, table),
        },
    )
}

/// Where the table may be cut across pages, from its top, ending with its
/// bottom. A cut stands at the top of each row. Inside a row, a cut stands at
/// each height that cuts no line of any of its cells (`PROSE-FEAT-369`). Word
/// lets a row run on to the next page the same way. A row a merged cell spans, or a row that may not
/// split, is cut at its top alone.
fn break_tops(
    cells: &[CellShape],
    heights: &[Px<Doc>],
    cuts: &[Vec<Px<Doc>>],
    row_tops: &IdxVec<Row, Px<Doc>>,
    whole: &[ambre_prose_form::RowSplit],
) -> Vec<Px<Doc>> {
    let tops = row_tops.as_slice();
    let mut out = Vec::with_capacity(tops.len());
    for (row, (&row_top, &row_bottom)) in tops.iter().zip(tops.iter().skip(1)).enumerate() {
        out.push(row_top);
        // A row that may not split is cut at its top alone (`PROSE-IO-172`).
        if whole.get(row) == Some(&ambre_prose_form::RowSplit::Whole) {
            continue;
        }
        let row = Pos::<Row>::from_usize(row);
        // Each cell the row holds, with its height and its own cuts.
        let in_row: Vec<_> = cells
            .iter()
            .zip(heights)
            .zip(cuts)
            .filter(|((cell, _), _)| cell.rows.contains(row))
            .map(|((cell, height), cuts)| (cell, *height, cuts))
            .collect();
        if in_row
            .iter()
            .any(|(cell, _, _)| cell.rows.len() > Len::<Row>::ONE)
        {
            continue;
        }
        let row_height = row_bottom - row_top;
        // Each cell's cuts, moved to the table and to where its alignment
        // sets its text in the row.
        let placed: Vec<(Px<Doc>, Vec<Px<Doc>>)> = in_row
            .iter()
            .map(|&(cell, height, cell_cuts)| {
                let slack = (row_height - height).max(Px::<Doc>::ZERO);
                let shift = match cell.style.valign {
                    crate::message::VAlign::Top => Px::<Doc>::ZERO,
                    crate::message::VAlign::Middle => slack * 0.5,
                    crate::message::VAlign::Bottom => slack,
                };
                let edge = cell
                    .style
                    .border
                    .as_ref()
                    .map_or(Px::<Doc>::ZERO, |b| b.top);
                let origin = row_top + shift + cell.style.padding + edge;
                let end = origin + cell.content_height;
                (end, cell_cuts.iter().map(|cut| origin + *cut).collect())
            })
            .collect();
        let mut candidates: Vec<Px<Doc>> = placed
            .iter()
            .flat_map(|(_, cuts)| cuts.iter().copied())
            .filter(|cut| *cut > row_top && *cut < row_bottom)
            .collect();
        candidates.sort_by(|a, b| a.get().total_cmp(&b.get()));
        candidates.dedup_by(|a, b| (a.get() - b.get()).abs() < 0.01);
        // A height cuts no line of a cell when the cell's text ended above
        // it, or one of its lines ends there.
        let safe = |cut: Px<Doc>| {
            placed.iter().all(|(end, cuts)| {
                cut >= *end - Px::<Doc>::new(0.01)
                    || cuts.iter().any(|at| (at.get() - cut.get()).abs() < 0.01)
            })
        };
        out.extend(candidates.into_iter().filter(|cut| safe(*cut)));
    }
    if let Some(bottom) = tops.last() {
        out.push(*bottom);
    }
    out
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
    // The pen of an edge wins over its older width (`PROSE-FEAT-436`). A
    // stored width of zero still marks a cell that draws no line.
    let stored = document::cell_edges(tree, cell);
    let edges = document::Side::ALL.map(|side| match side.of(&stored) {
        Some(edge) => Some(edge.width.to_doc_px()),
        None => length(side.width_key()),
    });
    let [top, bottom, left, right] = edges;
    let border = edges.iter().any(Option::is_some).then(|| CellBorderPx {
        top: top.unwrap_or(Px::<Doc>::ZERO),
        bottom: bottom.unwrap_or(Px::<Doc>::ZERO),
        left: left.unwrap_or(Px::<Doc>::ZERO),
        right: right.unwrap_or(Px::<Doc>::ZERO),
        color: colour(document::AttrKey::EdgeColor),
        // An edge an older peer wrote draws solid in the colour of the cell.
        pens: document::Side::ALL.map(|side| {
            side.of(&stored).map_or(EdgePen::default(), |edge| EdgePen {
                line: edge.line,
                colour: Some(edge.colour.to_rgba(ambre_core::Alpha::new(u8::MAX))),
            })
        }),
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
    outer: &Walk<'_>,
    cell: &TreeID,
    width: Px<Doc>,
) -> Vec<MeasuredBlock> {
    let mut stacked = Vec::new();
    let empty = HashMap::new();
    let no_pages = HashMap::new();
    let scope = Walk {
        document: outer.document,
        tree: outer.tree,
        defaults: outer.defaults,
        content_width: std::cell::Cell::new(width),
        parts: None,
        cached: &empty,
        previous: &empty,
        toc_pages: &no_pages,
        roots: outer.roots,
        refs: outer.refs,
        // Its calls are drawn as their numbers, and the table places the
        // notes (`PROSE-FEAT-369`).
        notes: outer.notes,
        keep: None,
        consumed: std::cell::Cell::new(Px::<Doc>::ZERO),
        place: Place::Cell,
        beside: std::cell::Cell::new(None),
        notes_place: outer.notes_place,
    };
    // The cell is checked once, and the walk below it reads each block in one
    // lookup (`PROSE-140`).
    let Some(cell) = document::live(outer.tree, cell) else {
        return stacked;
    };
    for child in document::live_children(outer.tree, Some(cell)) {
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

/// The height `row` keeps at least, from an imported Word row
/// (`PROSE-IO-171`). A value that does not parse, or is not positive, reads
/// as none.
pub(crate) fn row_min_height(tree: &LoroTree, row: &TreeID) -> Option<PrintLength<Pt>> {
    let attrs = document::attrs_read(tree, row)?;
    number_at(&attrs, document::AttrKey::RowHeight)
        .filter(|pt| pt.is_finite() && *pt > 0.0)
        .map(PrintLength::<Pt>::new)
}

/// Whether `row` moves to the next page whole (`PROSE-IO-172`).
pub(crate) fn row_whole(tree: &LoroTree, row: &TreeID) -> ambre_prose_form::RowSplit {
    use ambre_core::Flag as _;
    ambre_prose_form::RowSplit::from_bool(document::attrs_read(tree, row).is_some_and(|attrs| {
        matches!(
            attrs
                .get(document::AttrKey::RowWhole)
                .and_then(|value| value.into_value().ok()),
            Some(LoroValue::Bool(true))
        )
    }))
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

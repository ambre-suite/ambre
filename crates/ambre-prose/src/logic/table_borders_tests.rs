use ambre_core::{BorderLine, BorderPen, BorderPreset, PrintLength, Pt, Rgb};

use super::*;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, document_with_table, pos};
use crate::message::{CellEdge, CellEdges, ProseCommand};

fn draw(
    state: &mut ProseState,
    table: TreeID,
    start: (u32, u32),
    end: (u32, u32),
    preset: BorderPreset,
    pen: BorderPen,
) -> ProseOutcome {
    state.handle_command(ProseCommand::DrawTableBorders {
        table_id: block_id(table),
        start: pos(start),
        end: pos(end),
        preset,
        pen,
    })
}

fn edges(state: &ProseState, table: TreeID, row: usize, col: usize) -> CellEdges {
    let cell = cell_at(state, table, row, col);
    document::cell_edges(&document::blocks(state.document()), &cell)
}

const RED: Rgb = Rgb::from_bits(0xff_0000);

fn red_dashes() -> BorderPen {
    BorderPen {
        line: BorderLine::Dashed,
        colour: Some(RED),
    }
}

fn red_dash() -> Option<CellEdge> {
    Some(CellEdge {
        width: PrintLength::<Pt>::new(0.5),
        line: BorderLine::Dashed,
        colour: RED,
    })
}

/// All borders writes the width, the line and the colour of the pen on the
/// four edges of each cell, in one undo item (`PROSE-FEAT-399`).
#[test]
fn all_borders_write_the_whole_pen_on_each_edge() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let outcome = draw(
        &mut state,
        table,
        (0, 0),
        (1, 1),
        BorderPreset::All,
        red_dashes(),
    );
    assert!(outcome.update.is_some());
    let whole = CellEdges {
        top: red_dash(),
        bottom: red_dash(),
        left: red_dash(),
        right: red_dash(),
    };
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert_eq!(edges(&state, table, row, col), whole, "({row}, {col})");
    }
    state.handle_command(ProseCommand::Undo);
    assert_eq!(edges(&state, table, 0, 0), CellEdges::default());
}

/// An inner edge is written on both of its cells (`PROSE-FEAT-400`).
#[test]
fn an_inner_edge_is_written_on_both_cells() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 3);
    draw(
        &mut state,
        table,
        (0, 0),
        (0, 1),
        BorderPreset::Inner,
        red_dashes(),
    );
    assert_eq!(edges(&state, table, 0, 0).right, red_dash());
    assert_eq!(edges(&state, table, 0, 1).left, red_dash());
    assert_eq!(edges(&state, table, 0, 0).left, None);
    assert_eq!(edges(&state, table, 0, 2), CellEdges::default());
}

/// Clear borders removes the four edges of each selected cell
/// (`PROSE-FEAT-401`).
#[test]
fn clear_borders_removes_the_four_edges() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    draw(
        &mut state,
        table,
        (0, 0),
        (1, 1),
        BorderPreset::All,
        red_dashes(),
    );
    draw(
        &mut state,
        table,
        (0, 0),
        (0, 1),
        BorderPreset::None,
        red_dashes(),
    );
    assert_eq!(edges(&state, table, 0, 0), CellEdges::default());
    assert_eq!(edges(&state, table, 0, 1), CellEdges::default());
    assert_eq!(edges(&state, table, 1, 0).top, red_dash());
}

/// The widths an older peer reads stay written beside each edge. An edge
/// with no edge key reads as a solid line of that width, in the colour of
/// the cell (`PROSE-FEAT-383`).
#[test]
fn an_older_peer_reads_the_width_and_the_colour_of_each_edge() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    draw(
        &mut state,
        table,
        (0, 0),
        (0, 0),
        BorderPreset::Top,
        red_dashes(),
    );
    let cell = cell_at(&state, table, 0, 0);
    let tree = document::blocks(state.document());
    let attrs = document::attrs_read(&tree, &cell).expect("a cell");
    let value = |key| attrs.get(key).and_then(|v| v.into_value().ok());
    assert_eq!(value(AttrKey::EdgeTop), Some(LoroValue::Double(0.5)));
    assert_eq!(value(AttrKey::EdgeColor), Some(LoroValue::from("#ff0000")));
    // A legacy write: a width and a colour, no edge key.
    let legacy = cell_at(&state, table, 0, 0);
    let node = document::node_of(&tree, &legacy).expect("a node");
    let attrs = document::attrs_at(&node).expect("attributes");
    attrs.delete(AttrKey::EdgePenBottom).expect("a delete");
    attrs
        .insert(AttrKey::EdgeBottom, LoroValue::Double(2.0))
        .expect("a write");
    state.document().commit();
    assert_eq!(
        edges(&state, table, 0, 0).bottom,
        Some(CellEdge {
            width: PrintLength::<Pt>::new(2.0),
            line: BorderLine::Solid,
            colour: RED,
        })
    );
}

/// Outline over a merged region draws its perimeter on its anchor, the
/// selection grown to hold the region.
#[test]
fn outline_over_a_region_draws_on_its_anchor() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos((0, 0)),
        end: pos((1, 1)),
        mode: crate::message::MergeMode::All,
    });
    // The selection touches the region from one corner, and grows to it.
    draw(
        &mut state,
        table,
        (1, 1),
        (1, 1),
        BorderPreset::Outline,
        red_dashes(),
    );
    let anchor = edges(&state, table, 0, 0);
    assert_eq!(anchor.top, red_dash());
    assert_eq!(anchor.bottom, red_dash());
    assert_eq!(anchor.left, red_dash());
    assert_eq!(anchor.right, red_dash());
}

use ambre_core::index::Pos;
use ambre_core::{BorderPreset, CellEdges, Flags};

use super::{CellPos, CellRect, preset_edges};

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

/// A 3 x 3 selection from B2 to D4.
fn selection() -> CellRect {
    CellRect::spanning(at(1, 1), at(3, 3))
}

fn edges(preset: BorderPreset, cell: CellRect) -> Flags<CellEdges> {
    preset_edges(preset, selection(), cell)
}

/// Each preset reaches the edges the preset table names, on the corner, the
/// side and the centre of a rectangle (`CHROME-644`).
#[test]
fn each_preset_reaches_the_edges_its_table_names() {
    let corner = CellRect::cell(at(1, 1));
    let side = CellRect::cell(at(2, 3));
    let centre = CellRect::cell(at(2, 2));
    let (top, right, bottom, left) = (
        CellEdges::TOP,
        CellEdges::RIGHT,
        CellEdges::BOTTOM,
        CellEdges::LEFT,
    );
    for cell in [corner, side, centre] {
        assert_eq!(edges(BorderPreset::None, cell), CellEdges::ALL);
        assert_eq!(edges(BorderPreset::All, cell), CellEdges::ALL);
    }
    assert_eq!(edges(BorderPreset::Outline, corner), top.with(left));
    assert_eq!(edges(BorderPreset::Outline, side), right);
    assert_eq!(edges(BorderPreset::Outline, centre), CellEdges::NONE);
    assert_eq!(edges(BorderPreset::Inner, corner), right.with(bottom));
    assert_eq!(
        edges(BorderPreset::Inner, side),
        top.with(bottom).with(left)
    );
    assert_eq!(edges(BorderPreset::Inner, centre), CellEdges::ALL);
    assert_eq!(edges(BorderPreset::InnerHorizontal, side), top.with(bottom));
    assert_eq!(edges(BorderPreset::InnerVertical, side), left);
    assert_eq!(edges(BorderPreset::Top, corner), top);
    assert_eq!(edges(BorderPreset::Top, side), CellEdges::NONE);
    assert_eq!(edges(BorderPreset::Right, side), right);
    assert_eq!(edges(BorderPreset::Bottom, corner), CellEdges::NONE);
    assert_eq!(edges(BorderPreset::Left, corner), left);
}

/// A merged region resolves its perimeter on its whole span (`CHROME-645`).
#[test]
fn a_merged_region_resolves_its_perimeter_on_its_whole_span() {
    let region = CellRect::spanning(at(2, 2), at(3, 3));
    assert_eq!(
        edges(BorderPreset::Outline, region),
        CellEdges::RIGHT.with(CellEdges::BOTTOM)
    );
    assert_eq!(
        edges(BorderPreset::Inner, region),
        CellEdges::TOP.with(CellEdges::LEFT)
    );
}

/// A one-cell selection takes its outline on the four edges, and no inner edge.
#[test]
fn a_single_cell_takes_its_outline_and_no_inner_edge() {
    let one = CellRect::cell(at(5, 5));
    assert_eq!(
        preset_edges(BorderPreset::Outline, one, one),
        CellEdges::ALL
    );
    assert_eq!(preset_edges(BorderPreset::Inner, one, one), CellEdges::NONE);
}

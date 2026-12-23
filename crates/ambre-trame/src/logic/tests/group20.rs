// ambre-trame/src/logic/tests/group20.rs
// TrameState unit tests (group 20): the size a user types in the Size group
// of the sheet panel (`ambre-spec-trame-resize.md section 1.4`).

use super::*;
use crate::CellRect;
use crate::message::{LineSize, SizeRefusal, TrameRefusal};
use ambre_core::{Doc, Px};

/// Select `r1`,`c1` to `r2`,`c2` as a range of cells, with `extra` rectangles.
fn select(
    state: &mut TrameState,
    (r1, c1): (u32, u32),
    (r2, c2): (u32, u32),
    extra: Vec<CellRect>,
) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(r1),
        col: Pos::<Col>::new(c1),
        corner_row: Pos::<Row>::new(r2),
        corner_col: Pos::<Col>::new(c2),
        extra,
        kind: crate::SelectionKind::Cells,
    });
}

fn width(px: f32) -> LineSize {
    LineSize::ColWidth(Px::<Doc>::new(px))
}

fn height(px: f32) -> LineSize {
    LineSize::RowHeight(Px::<Doc>::new(px))
}

/// `TRAME-UI-229`: a typed width lands on each column the selection spans,
/// a disjoint rectangle included, and on no other column (`TRAME-UI-232`).
#[test]
fn a_typed_width_lands_on_each_column_the_selection_spans() {
    let mut state = TrameState::new();
    let far = CellRect::spanning(at(0, 5), at(0, 5));
    select(&mut state, (1, 1), (3, 2), vec![far]);
    state.handle_command(TrameCommand::SizeSelection { size: width(150.0) });
    let (widths, _) = viewport_metrics(&mut state, 0, 0, 0, 6);
    let d = crate::COL_WIDTH.get();
    assert_eq!(widths, vec![d, 150.0, 150.0, d, d, 150.0, d]);
}

/// `TRAME-UI-230`: a typed height lands on each row the selection spans,
/// and on no other row (`TRAME-UI-232`).
#[test]
fn a_typed_height_lands_on_each_row_the_selection_spans() {
    let mut state = TrameState::new();
    select(&mut state, (2, 0), (3, 4), vec![]);
    state.handle_command(TrameCommand::SizeSelection { size: height(40.0) });
    let (widths, heights) = viewport_metrics(&mut state, 0, 4, 0, 1);
    let d = crate::ROW_HEIGHT.get();
    assert_eq!(heights, vec![d, d, 40.0, 40.0, d]);
    let w = crate::COL_WIDTH.get();
    assert_eq!(widths, vec![w, w], "a height leaves every width");
}

/// `TRAME-UI-231`: a size outside the range of its axis is refused with
/// its reason, and the stored sizes stay. A size that is no number is
/// refused too.
#[test]
fn a_size_out_of_range_is_refused_and_keeps_the_sizes() {
    let mut state = TrameState::new();
    select(&mut state, (0, 0), (0, 0), vec![]);
    state.handle_command(TrameCommand::SizeSelection { size: width(120.0) });
    for (size, why) in [
        (width(23.0), SizeRefusal::ColOutOfRange),
        (width(4097.0), SizeRefusal::ColOutOfRange),
        (width(f32::NAN), SizeRefusal::NotANumber),
        (height(11.0), SizeRefusal::RowOutOfRange),
        (height(2049.0), SizeRefusal::RowOutOfRange),
    ] {
        let out = state.handle_command(TrameCommand::SizeSelection { size });
        assert!(
            out.display.iter().any(|e| matches!(
                e,
                TrameEvent::Error { refusal: TrameRefusal::Size(r) } if *r == why
            )),
            "{size:?} is refused with {why:?}"
        );
        assert!(out.update.is_none(), "{size:?} writes nothing");
    }
    let (widths, heights) = viewport_metrics(&mut state, 0, 0, 0, 0);
    assert_eq!(
        (widths, heights),
        (vec![120.0], vec![crate::ROW_HEIGHT.get()])
    );
    // The bounds themselves are in range.
    assert_eq!(width(24.0).checked(), Ok(width(24.0)));
    assert_eq!(height(2048.0).checked(), Ok(height(2048.0)));
}

/// `TRAME-UI-232`: a typed size leaves the content of every cell.
#[test]
fn a_typed_size_leaves_the_content_of_the_cells() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(1),
        col: Pos::<Col>::new(1),
        text: "kept".to_owned(),
    });
    select(&mut state, (0, 0), (2, 2), vec![]);
    state.handle_command(TrameCommand::SizeSelection { size: width(200.0) });
    state.handle_command(TrameCommand::SizeSelection { size: height(50.0) });
    assert_eq!(read_raw(&mut state, 1, 1), "kept");
    for (row, col) in [(0, 0), (2, 2), (0, 2)] {
        assert_eq!(
            read_raw(&mut state, row, col),
            "",
            "({row}, {col}) stays empty"
        );
    }
}

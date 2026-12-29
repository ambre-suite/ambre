use super::*;
use crate::message::{FilterKind, FilterOp, SelectionKind};

const MOVE: SelectionMode = SelectionMode::Move;
const EXTEND: SelectionMode = SelectionMode::Extend;

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

fn sheet(cells: &[(u32, u32)]) -> TrameState {
    let mut state = TrameState::new();
    for (row, col) in cells {
        state.enter_text(Pos::new(*row), Pos::new(*col), "7".to_owned());
    }
    state
}

/// Where a jump from `from` lands, with the active cell on `active`.
fn jump(
    state: &mut TrameState,
    active: (u32, u32),
    from: (u32, u32),
    toward: Toward,
    mode: SelectionMode,
) -> (u32, u32) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::new(active.0),
        col: Pos::new(active.1),
        corner_row: Pos::new(from.0),
        corner_col: Pos::new(from.1),
        extra: vec![],
        kind: SelectionKind::Cells,
    });
    let asked = state.handle_command(TrameCommand::RequestContentEnd {
        within: EndOf::Block(toward),
        from: at(from.0, from.1),
        mode,
    });
    assert!(asked.update.is_none(), "a query writes nothing");
    let [TrameEvent::ContentEnd { at, .. }] = &asked.display[..] else {
        panic!("one answer: {:?}", asked.display);
    };
    (at.row.get(), at.col.get())
}

/// `TRAME-UI-397`: the last cell of the run, then the next filled cell, then
/// the last line of the sheet, each way.
#[test]
fn a_jump_stops_at_each_edge_of_a_block() {
    let (last_row, last_col) = (crate::LAST_ROW.get(), crate::LAST_COL.get());
    // Column B holds rows 2 to 4, and row 1000 far below. Row 2 holds the
    // columns B to D, and H.
    let mut state = sheet(&[(2, 1), (3, 1), (4, 1), (999, 1), (2, 2), (2, 3), (2, 7)]);
    for (from, toward, lands) in [
        ((0, 1), Toward::Down, (2, 1)),
        ((2, 1), Toward::Down, (4, 1)),
        ((3, 1), Toward::Down, (4, 1)),
        ((4, 1), Toward::Down, (999, 1)),
        ((999, 1), Toward::Down, (last_row, 1)),
        ((last_row, 1), Toward::Down, (last_row, 1)),
        ((last_row, 1), Toward::Up, (999, 1)),
        ((999, 1), Toward::Up, (4, 1)),
        ((4, 1), Toward::Up, (2, 1)),
        ((2, 1), Toward::Up, (0, 1)),
        ((0, 1), Toward::Up, (0, 1)),
        ((2, 0), Toward::Right, (2, 1)),
        ((2, 1), Toward::Right, (2, 3)),
        ((2, 3), Toward::Right, (2, 7)),
        ((2, 7), Toward::Right, (2, last_col)),
        ((2, last_col), Toward::Left, (2, 7)),
        ((2, 7), Toward::Left, (2, 3)),
        ((2, 3), Toward::Left, (2, 1)),
        ((2, 1), Toward::Left, (2, 0)),
        // A column with nothing in it.
        ((5, 9), Toward::Down, (last_row, 9)),
        ((5, 9), Toward::Up, (0, 9)),
    ] {
        assert_eq!(
            jump(&mut state, from, from, toward, MOVE),
            lands,
            "{from:?} {toward:?}"
        );
    }
}

/// `TRAME-UI-397`: a cell emptied again is no part of a block, and an empty
/// sheet has its last line alone.
#[test]
fn a_jump_reads_what_the_sheet_holds_now() {
    let mut state = TrameState::new();
    let last = crate::LAST_ROW.get();
    assert_eq!(
        jump(&mut state, (3, 0), (3, 0), Toward::Down, MOVE),
        (last, 0)
    );
    assert_eq!(jump(&mut state, (3, 0), (3, 0), Toward::Up, MOVE), (0, 0));
    let mut state = sheet(&[(0, 0), (1, 0), (2, 0), (3, 0)]);
    state.enter_text(Pos::new(2), Pos::new(0), String::new());
    assert_eq!(jump(&mut state, (0, 0), (0, 0), Toward::Down, MOVE), (1, 0));
    assert_eq!(jump(&mut state, (1, 0), (1, 0), Toward::Down, MOVE), (3, 0));
}

/// `TRAME-UI-398`: an extension reads the line of the active cell, so a blank
/// in the column of the far corner stops nothing.
#[test]
fn an_extension_reads_the_line_of_the_active_cell() {
    let mut state = sheet(&[(0, 0), (1, 0), (2, 0), (3, 0), (0, 1), (0, 2), (3, 2)]);
    assert_eq!(
        jump(&mut state, (0, 0), (0, 0), Toward::Right, EXTEND),
        (0, 2)
    );
    assert_eq!(
        jump(&mut state, (0, 0), (0, 2), Toward::Down, EXTEND),
        (3, 2)
    );
    assert_eq!(
        jump(&mut state, (0, 0), (3, 2), Toward::Left, EXTEND),
        (3, 0)
    );
}

/// `TRAME-UI-400`: the rows a filter hides break no block and stop no jump.
#[test]
fn a_jump_passes_over_the_rows_a_filter_hides() {
    let mut state = sheet(&[]);
    for (row, text) in ["1", "9", "9", "2", "9", "1"].into_iter().enumerate() {
        let row = Pos::<Row>::from_index(row).expect("a row of the sheet");
        state.enter_text(row, Pos::new(0), text.to_owned());
    }
    // A cell of another column, in a row the filter hides.
    state.enter_text(Pos::new(3), Pos::new(1), "hidden".to_owned());
    jump(&mut state, (1, 0), (1, 0), Toward::Down, MOVE);
    state.handle_command(TrameCommand::ApplyFilterToActiveColumn {
        kind: FilterKind::Condition {
            op: FilterOp::Gt,
            value: "5".to_owned(),
        },
    });
    assert_eq!(jump(&mut state, (1, 0), (1, 0), Toward::Down, MOVE), (4, 0));
    assert_eq!(jump(&mut state, (4, 0), (4, 0), Toward::Up, MOVE), (1, 0));
    // The first row is hidden, so the top is the first row that shows.
    assert_eq!(jump(&mut state, (1, 0), (1, 0), Toward::Up, MOVE), (1, 0));
    let last = crate::LAST_ROW.get();
    assert_eq!(
        jump(&mut state, (1, 1), (1, 1), Toward::Down, MOVE),
        (last, 1)
    );
}

/// `TRAME-UI-401`: a merged block is one cell for a jump, on each line it
/// covers.
#[test]
fn a_jump_takes_a_merged_block_as_one_cell() {
    // B2:C4 is one block. B5 is filled, and so is B8.
    let mut state = sheet(&[(1, 1), (4, 1), (7, 1)]);
    state.merge_rect(CellRect::spanning(at(1, 1), at(3, 2)));
    assert_eq!(jump(&mut state, (1, 1), (1, 1), Toward::Down, MOVE), (4, 1));
    assert_eq!(jump(&mut state, (4, 1), (4, 1), Toward::Down, MOVE), (7, 1));
    // Column C holds the block alone.
    assert_eq!(jump(&mut state, (8, 2), (8, 2), Toward::Up, MOVE), (3, 2));
    assert_eq!(jump(&mut state, (0, 2), (0, 2), Toward::Down, MOVE), (1, 2));
    let last = crate::LAST_COL.get();
    assert_eq!(
        jump(&mut state, (1, 1), (1, 1), Toward::Right, MOVE),
        (1, last)
    );
}

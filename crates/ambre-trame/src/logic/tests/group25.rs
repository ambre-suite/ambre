// ambre-trame/src/logic/tests/group25.rs
// Absolute references: an anchor holds an axis under a copy and a fill, and
// changes nothing else (`TRAME-367` to `TRAME-373`).

use super::*;
use crate::message::FillMode;
use ambre_core::crdt::CrdtName as _;

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: text.to_owned(),
    });
    // Seal the edit as its own undo item, as the UI's cell exit does.
    state.handle_command(TrameCommand::CommitEdit);
}

fn select(state: &mut TrameState, (row, col): (u32, u32), (row_end, col_end): (u32, u32)) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        corner_row: Pos::<Row>::new(row_end),
        corner_col: Pos::<Col>::new(col_end),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

/// A grid of 1 to 12 over A1:C4, row by row.
fn grid() -> TrameState {
    let mut state = TrameState::new();
    for row in 0..4 {
        for col in 0..3 {
            set(&mut state, row, col, &(row * 3 + col + 1).to_string());
        }
    }
    state
}

fn rect(row: u32, col: u32, row_end: u32, col_end: u32) -> crate::CellRect {
    crate::CellRect::spanning(at(row, col), at(row_end, col_end))
}

fn copy_paste(state: &mut TrameState, from: (u32, u32), to: (u32, u32)) {
    select(state, from, from);
    let out = state.handle_command(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST));
    let Some(TrameEvent::Clipboard(_, payload)) = out.display.into_iter().next() else {
        panic!("expected a Clipboard event");
    };
    state.handle_command(TrameCommand::PasteRange {
        target_row: Pos::<Row>::new(to.0),
        target_col: Pos::<Col>::new(to.1),
        payload,
    });
}

fn fill(state: &mut TrameState, src: crate::CellRect, dest: crate::CellRect) {
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::FillRange {
        sheet_id,
        src,
        dest,
        mode: FillMode::Auto,
    });
}

/// `TRAME-370`: each form is shown as typed, holds its anchors in the stored
/// text, and computes as the relative one.
#[test]
fn each_form_is_shown_as_typed_and_computes_as_the_relative_one() {
    let mut state = grid();
    for (typed, value) in [
        ("=$B$2", "5"),
        ("=$B2", "5"),
        ("=B$2", "5"),
        ("=SUM($A$1:B2)", "12"),
        ("=SUM($A:$A)", "22"),
        ("=SUM($1:1)", "6"),
        ("=Sheet1!$B$2", "5"),
        ("=$Z$99", ""),
    ] {
        set(&mut state, 6, 4, typed);
        assert_eq!(read_cell(&mut state, 6, 4), value, "{typed}");
        assert_eq!(read_raw(&mut state, 6, 4), typed);
        let stored = state.cell_raw(at(6, 4)).into_string();
        assert!(stored.contains('$'), "{typed} is stored as {stored}");
    }
}

/// `TRAME-367`: a paste moves the relative axes and holds the anchored ones.
#[test]
fn a_paste_holds_each_anchored_axis() {
    let mut state = grid();
    for (typed, pasted) in [
        ("=A1", "=B3"),
        ("=$A1", "=$A3"),
        ("=A$1", "=B$1"),
        ("=$A$1", "=$A$1"),
        ("=SUM(A$1:A1)", "=SUM(B$1:B3)"),
        ("=SUM($A:A)", "=SUM($A:B)"),
        ("=Sheet1!$A$1+A1", "=Sheet1!$A$1+B3"),
    ] {
        set(&mut state, 0, 4, typed);
        copy_paste(&mut state, (0, 4), (2, 5));
        assert_eq!(read_raw(&mut state, 2, 5), pasted, "{typed}");
        assert_eq!(read_raw(&mut state, 0, 4), typed, "the source stays");
    }
}

/// `TRAME-367`: a fill holds the anchored axis along the drag, each way.
#[test]
fn a_fill_holds_each_anchored_axis() {
    let mut state = grid();
    set(&mut state, 0, 4, "=SUM(A$1:A1)*$B$1");
    fill(&mut state, rect(0, 4, 0, 4), rect(0, 4, 3, 4));
    assert_eq!(read_raw(&mut state, 3, 4), "=SUM(A$1:A4)*$B$1");
    assert_eq!(read_cell(&mut state, 3, 4), "44", "(1+4+7+10)*2");
    set(&mut state, 5, 0, "=$A1+A$1");
    fill(&mut state, rect(5, 0, 5, 0), rect(5, 0, 5, 2));
    assert_eq!(read_raw(&mut state, 5, 2), "=$A1+C$1");
    // Upwards, past the first row of the relative corner.
    set(&mut state, 8, 4, "=SUM(A$3:A3)");
    fill(&mut state, rect(8, 4, 8, 4), rect(7, 4, 8, 4));
    assert_eq!(read_raw(&mut state, 7, 4), "=SUM(A2:A$3)", "TRAME-368");
    assert_eq!(read_cell(&mut state, 7, 4), "11");
}

/// `TRAME-369`: an insert, a delete and a sort carry an anchored reference as
/// they carry a relative one, and leave its anchors.
#[test]
fn a_structural_edit_moves_an_anchored_reference_with_its_cell() {
    let mut state = grid();
    set(&mut state, 3, 4, "=$B$2+SUM($A$2:A$4)");
    assert_eq!(read_cell(&mut state, 3, 4), "26");
    state.handle_command(TrameCommand::InsertRow {
        at: Pos::<Row>::new(0),
    });
    state.handle_command(TrameCommand::InsertColumn {
        at: Pos::<Col>::new(0),
    });
    assert_eq!(read_raw(&mut state, 4, 5), "=$C$3+SUM($B$3:B$5)");
    assert_eq!(read_cell(&mut state, 4, 5), "26");
    // The last row of the range goes, then the cell itself.
    state.handle_command(TrameCommand::DeleteRow {
        at: Pos::<Row>::new(3),
    });
    assert_eq!(read_raw(&mut state, 3, 5), "=$C$3+SUM($B$3:B$4)");
    assert_eq!(read_cell(&mut state, 3, 5), "19");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(read_raw(&mut state, 4, 5), "=$C$3+SUM($B$3:B$5)");
    state.handle_command(TrameCommand::DeleteRow {
        at: Pos::<Row>::new(2),
    });
    assert_eq!(read_raw(&mut state, 3, 5), "=#REF!+SUM($B$3:B$4)");
}

/// `TRAME-369`: a sort moves an anchored reference to a cell with its row.
/// It leaves an anchored range on its block, and each anchor on its corner.
#[test]
fn a_sort_moves_an_anchored_cell_and_keeps_an_anchored_range() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["3", "1", "2"]);
    set(&mut state, 4, 1, "=SUM($A$1:A2)");
    set(&mut state, 4, 2, "=$A$1");
    state.handle_command(TrameCommand::SortRange {
        sheet_id: default_sheet(),
        rect: rect(0, 0, 2, 0),
        sort_col: ambre_core::index::Len::<Col>::new(0),
        order: SortOrder::Ascending,
        header: HeaderRow::Absent,
    });
    assert_eq!(read_raw(&mut state, 4, 1), "=SUM($A$1:A2)");
    assert_eq!(read_cell(&mut state, 4, 1), "3");
    assert_eq!(read_raw(&mut state, 4, 2), "=$A$3");
    assert_eq!(read_cell(&mut state, 4, 2), "3");
}

/// `TRAME-370`: a reload and a peer read the anchors, and a later copy on the
/// peer still holds them. The undo gives back the form the edit replaced.
#[test]
fn a_reload_and_a_peer_keep_the_anchors() {
    let mut author = grid();
    set(&mut author, 0, 4, "=$A1*B$1");
    let mut peer = TrameState::new();
    peer.import_snapshot(&author.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    assert_eq!(read_raw(&mut peer, 0, 4), "=$A1*B$1");
    copy_paste(&mut peer, (0, 4), (1, 5));
    assert_eq!(read_raw(&mut peer, 1, 5), "=$A2*C$1");

    let edit = author.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(4),
        text: "=$A$1".to_owned(),
    });
    author.handle_command(TrameCommand::CommitEdit);
    peer.apply_remote(&edit.update.expect("the edit broadcasts"));
    assert_eq!(read_raw(&mut peer, 0, 4), "=$A$1");
    author.handle_command(TrameCommand::Undo);
    assert_eq!(read_raw(&mut author, 0, 4), "=$A1*B$1");
}

/// `TRAME-373`: a name typed with anchors, or without, names the same cells,
/// and a formula that reads it copies without moving it.
#[test]
fn a_name_reads_as_absolute() {
    let mut state = grid();
    for (reference, bare) in [("$A$1:$A$4", "A1:A4"), ("=Sheet1!A$1:$A4", "A1:A4")] {
        let name = crate::logic::test_support::name("TOTAL");
        let stored = |state: &mut TrameState, reference: &str| {
            state.handle_command(TrameCommand::DefineName {
                name: name.clone(),
                reference: reference.to_owned(),
            });
            state
                .doc
                .get_map(crate::logic::document::schema::Root::NamedRanges.as_str())
                .get(name.as_str())
                .map(|v| format!("{:?}", v.get_deep_value()))
        };
        let anchored = stored(&mut state, reference);
        assert!(anchored.is_some(), "{reference}");
        assert_eq!(anchored, stored(&mut state, bare), "{reference}");
    }
    set(&mut state, 0, 4, "=SUM(TOTAL)");
    copy_paste(&mut state, (0, 4), (2, 5));
    assert_eq!(read_raw(&mut state, 2, 5), "=SUM(TOTAL)");
    assert_eq!(read_cell(&mut state, 2, 5), "22");
}

/// `TRAME-367`: a conditional format reads each cell's own relative axis, and
/// every cell reads the anchored one.
#[test]
fn a_conditional_format_holds_an_anchored_axis() {
    use crate::logic::formula::text::{CellText, SourceForm};
    use crate::message::{CondFormatKind, CondStyle};
    let red = ambre_core::Rgb::from_bits(0xff_00_00);
    let mut state = grid();
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id: default_sheet(),
        range: rect(0, 0, 3, 0),
        rule: CondFormatKind::Formula(CellText::<SourceForm>::new("=A1>$B$2".to_owned())),
        style: CondStyle {
            fg: None,
            bg: Some(red),
            bold: ambre_core::Weight::Regular,
        },
        priority: ambre_core::Rank::new(0),
    });
    let drawn: Vec<bool> = state
        .pack_cells(rect(0, 0, 3, 0))
        .into_iter()
        .map(|cell| cell.bg == Some(red))
        .collect();
    assert_eq!(drawn, [false, false, true, true], "1, 4, 7, 10 against 5");
}

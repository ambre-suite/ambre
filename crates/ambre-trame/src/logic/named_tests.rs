use super::*;
use crate::logic::gestures;
use crate::logic::test_support::name;
use crate::message::{HeaderRow, SortOrder};
use ambre_bus::{Col, Row};
use ambre_core::index::Len;

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

/// A sheet whose A1:A4 hold 1, 2, 3 and 4 under the name `TOTAL`, with its
/// sum in C1.
fn with_total(peer: u64) -> TrameState {
    let mut state = TrameState::with_peer(ambre_core::PeerId::new(peer));
    for row in 0..4 {
        state.enter_text(Pos::new(row), Pos::new(0), (row + 1).to_string());
    }
    state.enter_text(Pos::new(5), Pos::new(2), "=SUM(TOTAL)".to_owned());
    state.handle_command(TrameCommand::DefineName {
        name: name("TOTAL"),
        reference: "A1:A4".to_owned(),
    });
    state
}

/// What the only formula of the sheet shows.
fn total(state: &TrameState) -> String {
    let whole = CellRect::spanning(at(0, 0), at(11, 5));
    let totals: Vec<String> = state
        .pack_cells(whole)
        .into_iter()
        .filter(|cell| cell.raw.starts_with("=SUM("))
        .map(|cell| cell.text)
        .collect();
    let [total] = &totals[..] else {
        panic!("one total, got {totals:?}");
    };
    total.clone()
}

/// The total as `state` shows it, and as a peer that opens the document does.
fn totals(state: &mut TrameState) -> (String, String) {
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&state.export_snapshot())
        .expect("the snapshot reads");
    (total(state), total(&reader))
}

fn both(text: &str) -> (String, String) {
    (text.to_owned(), text.to_owned())
}

/// `TRAME-403`: a row inserted above the cells of a name moves the name, and
/// one inserted inside widens it. One undo of each puts the name back.
#[test]
fn a_name_follows_the_rows_inserted_above_and_inside() {
    let mut state = with_total(1);
    state.act(gestures::insert(Pos::<Row>::new(0)));
    assert_eq!(totals(&mut state), both("10"), "above");
    state.act(gestures::insert(Pos::<Row>::new(2)));
    state.enter_text(Pos::new(2), Pos::new(0), "100".to_owned());
    assert_eq!(totals(&mut state), both("110"), "inside");
    for _ in 0..3 {
        state.handle_command(TrameCommand::Undo);
    }
    assert_eq!(totals(&mut state), both("10"));
    state.act(gestures::insert(Pos::<Col>::new(0)));
    assert_eq!(totals(&mut state), both("10"), "a column before");
}

/// `TRAME-403`: a name whose first or last row goes covers the rows left. A
/// name with no row left reads `#REF!`, and the undo brings it back.
#[test]
fn a_name_shrinks_with_its_rows_and_breaks_with_the_last() {
    let mut state = with_total(1);
    state.delete_line(Pos::<Row>::new(0));
    assert_eq!(totals(&mut state), both("9"), "the first row");
    state.delete_line(Pos::<Row>::new(2));
    assert_eq!(totals(&mut state), both("5"), "the last row");
    for _ in 0..2 {
        state.delete_line(Pos::<Row>::new(0));
    }
    assert_eq!(totals(&mut state), both("#REF!"));
    state.handle_command(TrameCommand::Undo);
    assert_eq!(totals(&mut state), both("3"));
}

/// `TRAME-403`: a name keeps its rectangle through a sort, as a range of a
/// formula does.
#[test]
fn a_name_keeps_its_rectangle_through_a_sort() {
    let mut state = with_total(1);
    state.handle_command(TrameCommand::DefineName {
        name: name("TOTAL"),
        reference: "A1:A2".to_owned(),
    });
    assert_eq!(totals(&mut state), both("3"));
    state.act(gestures::sort(
        CellRect::spanning(at(0, 0), at(3, 0)),
        Len::<Col>::new(0),
        SortOrder::Descending,
        HeaderRow::Absent,
    ));
    assert_eq!(totals(&mut state), both("7"), "4 and 3 stand in A1:A2");
}

/// `TRAME-406`: one user inserts a row above the cells while another renames
/// the name. Both read the same total.
#[test]
fn an_insert_and_a_rename_at_once_keep_the_total() {
    let mut a = with_total(1);
    let mut b = TrameState::with_peer(ambre_core::PeerId::new(2));
    b.import_snapshot(&a.export_snapshot()).expect("reads");
    let inserted = a.act(gestures::insert(Pos::<Row>::new(0)));
    let renamed = b.handle_command(TrameCommand::RenameName {
        from: name("TOTAL"),
        to: name("SALES"),
    });
    b.apply_remote(&inserted.update.expect("a delta"));
    a.apply_remote(&renamed.update.expect("a delta"));
    for state in [&mut a, &mut b] {
        assert_eq!(totals(state), both("10"));
        assert_eq!(state.cell_raw(at(6, 2)).as_str(), "=SUM(SALES)");
    }
}

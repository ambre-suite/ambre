//! The link a cell stores (`trame-cell-links`): where it sits, what it keeps
//! apart from the text, and what two peers converge to.

use super::*;
use crate::message::{CellRect, TrameEvent};
use crate::{TrameCommand, TrameOutcome};
use ambre_bus::{Col, Row};
use ambre_core::index::Pos;

/// The address every test links to.
const ADDRESS: &str = "https://example.com/report";

/// Move the active cell of `state` to `(row, col)`.
fn select(state: &mut TrameState, row: u32, col: u32) {
    let (row, col) = (Pos::<Row>::new(row), Pos::<Col>::new(col));
    state.handle_command(TrameCommand::SetActiveCell {
        row,
        col,
        corner_row: row,
        corner_col: col,
        extra: vec![],
        kind: crate::message::SelectionKind::Cells,
    });
}

/// Type `text` in cell `(row, col)`.
fn type_in(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(col), text.to_owned());
}

/// Set the link of cell `(row, col)` to `link`.
fn link(state: &mut TrameState, row: u32, col: u32, link: Option<&str>) -> TrameOutcome {
    select(state, row, col);
    state.handle_command(TrameCommand::SetCellLink {
        link: link.map(LinkUrl::from),
    })
}

/// The cell `(row, col)` as the viewport packs it.
fn shown(state: &mut TrameState, row: u32, col: u32) -> crate::DisplayCell {
    let at = CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    state
        .pack_cells(CellRect::spanning(at, at))
        .pop()
        .expect("a window of one cell packs one cell")
}

/// The address the cell `(row, col)` stores, as a string.
fn stored(state: &mut TrameState, row: u32, col: u32) -> Option<String> {
    shown(state, row, col)
        .link
        .map(|link| link.as_str().to_owned())
}

/// `TRAME-FEAT-076`, `TRAME-FEAT-079`: a link set on a cell that holds text
/// keeps the text.
/// The cell carries both, apart.
#[test]
fn a_link_set_on_a_cell_keeps_its_text() {
    let mut state = TrameState::new();
    type_in(&mut state, 1, 1, "Q3 report");
    let out = link(&mut state, 1, 1, Some(ADDRESS));
    assert!(out.update.is_some(), "the link writes the document");
    let cell = shown(&mut state, 1, 1);
    assert_eq!(cell.text, "Q3 report");
    assert_eq!(cell.link, Some(LinkUrl::from(ADDRESS)));
    // The panel reads the link of the active cell from the reply.
    assert!(out.display.iter().any(|event| matches!(
        event,
        TrameEvent::StyleApplied { link: Some(l), .. } if l.as_str() == ADDRESS
    )));
}

/// `TRAME-FEAT-077`: a link set on a cell with no text gives it the address
/// as its text, so the link shows.
#[test]
fn a_link_set_on_an_empty_cell_shows_its_address() {
    let mut state = TrameState::new();
    link(&mut state, 2, 0, Some(ADDRESS));
    let cell = shown(&mut state, 2, 0);
    assert_eq!(cell.text, ADDRESS);
    assert_eq!(cell.link, Some(LinkUrl::from(ADDRESS)));
}

/// `TRAME-FEAT-070`, `TRAME-FEAT-078`, `TRAME-FEAT-079`: an edit of the text
/// keeps the link, and taking the link off keeps the text.
#[test]
fn the_text_and_the_link_change_apart() {
    let mut state = TrameState::new();
    type_in(&mut state, 0, 0, "old");
    link(&mut state, 0, 0, Some(ADDRESS));
    type_in(&mut state, 0, 0, "new");
    assert_eq!(stored(&mut state, 0, 0).as_deref(), Some(ADDRESS));
    link(&mut state, 0, 0, None);
    let cell = shown(&mut state, 0, 0);
    assert_eq!(cell.text, "new");
    assert_eq!(cell.link, None);
}

/// `TRAME-FEAT-080`, `TRAME-FEAT-078`: a gesture that changes nothing writes
/// nothing, and a blank address takes the link off.
#[test]
fn a_link_that_changes_nothing_writes_nothing() {
    let mut state = TrameState::new();
    type_in(&mut state, 0, 0, "text");
    assert!(link(&mut state, 0, 0, None).update.is_none());
    link(&mut state, 0, 0, Some(ADDRESS));
    assert!(link(&mut state, 0, 0, Some(ADDRESS)).update.is_none());
    assert!(link(&mut state, 0, 0, Some("  ")).update.is_some());
    assert_eq!(stored(&mut state, 0, 0), None);
}

/// `TRAME-FEAT-075`: one gesture is one undo item. An undo takes the link
/// and the address it wrote as text off together.
#[test]
fn one_undo_takes_a_link_off_whole() {
    let mut state = TrameState::new();
    link(&mut state, 0, 0, Some(ADDRESS));
    state.handle_command(TrameCommand::Undo);
    let cell = shown(&mut state, 0, 0);
    assert_eq!(cell.text, "");
    assert_eq!(cell.link, None);
    state.handle_command(TrameCommand::Redo);
    assert_eq!(stored(&mut state, 0, 0).as_deref(), Some(ADDRESS));
}

/// `TRAME-FEAT-071`, `TRAME-FEAT-072`: the link is keyed by the cell. A row
/// inserted above carries it along, and a delete of its row takes it.
#[test]
fn a_link_follows_its_cell_and_goes_with_its_row() {
    let mut state = TrameState::new();
    type_in(&mut state, 3, 0, "kept");
    link(&mut state, 3, 0, Some(ADDRESS));
    state.insert_line(Pos::<Row>::new(0));
    assert_eq!(stored(&mut state, 3, 0), None);
    assert_eq!(stored(&mut state, 4, 0).as_deref(), Some(ADDRESS));
    state.delete_line(Pos::<Row>::new(4));
    assert_eq!(stored(&mut state, 4, 0), None);
    let mut later = TrameState::new();
    later
        .import_snapshot(&state.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    crate::logic::test_support::sweep(&mut later);
    let map = later.links_map(&later.active_sheet.clone());
    assert!(map.is_empty(), "the sweep purges the link of the row");
}

/// `TRAME-FEAT-073`: a merged block's link sits on its master, whichever of
/// its cells is active.
#[test]
fn a_merged_block_keeps_its_link_on_its_master() {
    let mut state = TrameState::new();
    type_in(&mut state, 0, 0, "block");
    let (top, end) = (
        CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
        CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)),
    );
    state.merge_rect(CellRect::spanning(top, end));
    link(&mut state, 1, 1, Some(ADDRESS));
    assert_eq!(stored(&mut state, 0, 0).as_deref(), Some(ADDRESS));
    assert_eq!(stored(&mut state, 1, 1), None, "a covered cell shows none");
}

/// `TRAME-UI-226`: a peer that takes the delta shows the link, and the
/// cell it repaints is the one that changed.
#[test]
fn a_peer_takes_a_link_and_repaints_its_cell() {
    let mut a = TrameState::new();
    let mut b = TrameState::new();
    type_in(&mut a, 0, 0, "text");
    b.apply_remote_snapshot(&a.export_snapshot());
    let update = link(&mut a, 0, 0, Some(ADDRESS))
        .update
        .expect("a link writes a delta");
    let events = b.apply_remote(&update);
    assert_eq!(stored(&mut b, 0, 0).as_deref(), Some(ADDRESS));
    assert!(
        events.iter().any(|event| matches!(
            event,
            TrameEvent::CellsChanged { .. } | TrameEvent::DataReset
        )),
        "the peer repaints the linked cell: {events:?}"
    );
}

/// `TRAME-FEAT-074`: two peers that link one cell at the same moment end on
/// the same one of the two links.
#[test]
fn two_peers_linking_one_cell_converge() {
    let mut a = TrameState::new();
    let mut b = TrameState::new();
    type_in(&mut a, 0, 0, "text");
    b.apply_remote_snapshot(&a.export_snapshot());
    let from_a = link(&mut a, 0, 0, Some("https://a.example"))
        .update
        .expect("a delta");
    let from_b = link(&mut b, 0, 0, Some("https://b.example"))
        .update
        .expect("a delta");
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    let (on_a, on_b) = (stored(&mut a, 0, 0), stored(&mut b, 0, 0));
    assert_eq!(on_a, on_b);
    assert!(
        matches!(
            on_a.as_deref(),
            Some("https://a.example" | "https://b.example")
        ),
        "one of the two links: {on_a:?}"
    );
}

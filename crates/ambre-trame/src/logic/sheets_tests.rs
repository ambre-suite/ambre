// ambre-trame/src/logic/sheets_tests.rs
// Hiding and showing a sheet (`trame-sheets`): the strip, the refusal, the
// reader a hide leaves, the show, and two peers hiding at once.

use super::*;
use crate::logic::test_support::sheet;
use crate::message::TrameRefusal;
use crate::{Col, Row};

/// Write `text` in a cell of the active sheet.
fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: text.to_owned(),
    });
    state.handle_command(TrameCommand::CommitEdit);
}

/// The text a cell of the active sheet shows.
fn read(state: &mut TrameState, row: u32, col: u32) -> String {
    let out = state.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(999),
        row_start: Pos::<Row>::new(row),
        row_end: Pos::<Row>::new(row),
        col_start: Pos::<Col>::new(col),
        col_end: Pos::<Col>::new(col),
    });
    match out.display.first() {
        Some(TrameEvent::ViewportData { cells, .. }) => cells[0].text.clone(),
        other => panic!("not a viewport: {other:?}"),
    }
}

/// The three sheets `Sheet1`, `Two` and `Three`, each holding a value and a
/// formula, the reader back on the first.
fn three_sheets(state: &mut TrameState) -> Vec<Id<Sheet>> {
    for name in ["Two", "Three"] {
        state.handle_command(TrameCommand::CreateSheet { name: sheet(name) });
    }
    let ids = state.sheet_order_ids();
    for id in &ids {
        state.handle_command(TrameCommand::ActivateSheet {
            sheet_id: id.clone(),
        });
        set(state, 0, 0, "4");
        set(state, 0, 1, "=A1*2");
    }
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[0].clone(),
    });
    ids
}

/// Hide or show `id`.
fn set_visibility(
    state: &mut TrameState,
    id: &Id<Sheet>,
    visibility: SheetVisibility,
) -> TrameOutcome {
    state.handle_command(TrameCommand::SetSheetVisibility {
        sheet_id: id.clone(),
        visibility,
    })
}

/// The ids of the shown tabs, of the hidden ones, and the active sheet.
fn strip(state: &TrameState) -> (Vec<Id<Sheet>>, Vec<Id<Sheet>>, Id<Sheet>) {
    match state.sheet_list_event() {
        TrameEvent::SheetList {
            sheets,
            hidden,
            active,
            ..
        } => (
            sheets.into_iter().map(|t| t.id).collect(),
            hidden.into_iter().map(|t| t.id).collect(),
            active,
        ),
        other => panic!("not a sheet list: {other:?}"),
    }
}

/// The ops the peer of `state` wrote.
fn own_ops(state: &TrameState) -> i32 {
    let peer = state.doc.peer_id();
    state.doc.oplog_vv().get(&peer).copied().unwrap_or(0)
}

/// The cells and the styles of every sheet in `ids`.
fn contents(state: &TrameState, ids: &[Id<Sheet>]) -> Vec<(LoroValue, LoroValue)> {
    ids.iter()
        .map(|id| {
            let read = |root| {
                state
                    .doc
                    .get_map(SheetContainer::of(root, id).as_str())
                    .get_value()
            };
            (read(SheetRoot::Cells), read(SheetRoot::CellStyle))
        })
        .collect()
}

/// Two peers forked from one snapshot of `base`.
fn two_peers(base: &TrameState) -> (TrameState, TrameState) {
    let snapshot = base.export_snapshot();
    let mut a = TrameState::with_peer(ambre_core::PeerId::new(11));
    a.import_snapshot(&snapshot).expect("the snapshot reads");
    let mut b = TrameState::with_peer(ambre_core::PeerId::new(22));
    b.import_snapshot(&snapshot).expect("the snapshot reads");
    (a, b)
}

/// `TRAME-344`: a hidden sheet leaves the strip, its name moves to the
/// hidden list, and a formula of a shown sheet still reads its cell.
#[test]
fn a_hidden_sheet_leaves_the_strip_and_keeps_its_formulas() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::CreateSheet { name: sheet("Two") });
    let ids = state.sheet_order_ids();
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[1].clone(),
    });
    set(&mut state, 0, 0, "5");
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[0].clone(),
    });
    set(&mut state, 0, 0, "=Two!A1+1");

    let out = set_visibility(&mut state, &ids[1], SheetVisibility::Hidden);
    assert!(out.update.is_some(), "the hide is a document write");
    assert_eq!(
        strip(&state),
        (vec![ids[0].clone()], vec![ids[1].clone()], ids[0].clone())
    );
    assert_eq!(read(&mut state, 0, 0), "6");
    // The hidden sheet's value still feeds the formula after a change.
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[1].clone(),
    });
    set(&mut state, 0, 0, "9");
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[0].clone(),
    });
    assert_eq!(read(&mut state, 0, 0), "10");
}

/// `TRAME-345`: the last shown sheet refuses a hide, with a message and no
/// write, whether it is the only sheet or the others are hidden.
#[test]
fn hiding_the_last_shown_sheet_is_refused() {
    let mut state = TrameState::new();
    let refused = |out: TrameOutcome| {
        assert!(out.update.is_none(), "a refused hide wrote");
        assert!(out.display.iter().any(|e| matches!(
            e,
            TrameEvent::Error {
                refusal: TrameRefusal::LastShownSheet
            }
        )));
    };
    state.flush_delta();
    let before = own_ops(&state);
    refused(set_visibility(
        &mut state,
        &default_sheet(),
        SheetVisibility::Hidden,
    ));
    assert_eq!(own_ops(&state), before);

    state.handle_command(TrameCommand::CreateSheet { name: sheet("Two") });
    let ids = state.sheet_order_ids();
    set_visibility(&mut state, &ids[0], SheetVisibility::Hidden);
    state.flush_delta();
    let before = own_ops(&state);
    refused(set_visibility(&mut state, &ids[1], SheetVisibility::Hidden));
    assert_eq!(own_ops(&state), before);
    assert_eq!(strip(&state).0, vec![ids[1].clone()]);
}

/// `TRAME-346`: hiding the sheet being read leaves the reader on the nearest
/// shown tab before it, whether the reader or a peer hides it. A delete
/// falls back past a hidden tab too.
#[test]
fn hiding_the_sheet_being_read_leaves_the_reader_on_a_shown_one() {
    let mut state = TrameState::new();
    let ids = three_sheets(&mut state);
    set_visibility(&mut state, &ids[1], SheetVisibility::Hidden);
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[2].clone(),
    });
    let out = set_visibility(&mut state, &ids[2], SheetVisibility::Hidden);
    assert_eq!(
        strip(&state).2,
        ids[0],
        "the reader stayed on a hidden sheet"
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, TrameEvent::DataReset)),
        "the grid did not reload the sheet it landed on"
    );

    // A peer hides the sheet this reader is on.
    let mut base = TrameState::new();
    let ids = three_sheets(&mut base);
    let (mut a, mut b) = two_peers(&base);
    b.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[1].clone(),
    });
    let from_a = set_visibility(&mut a, &ids[1], SheetVisibility::Hidden)
        .update
        .expect("the hide");
    b.apply_remote(&from_a);
    assert_eq!(strip(&b).2, ids[0]);

    // A delete of the sheet being read skips the hidden tab before it.
    b.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[2].clone(),
    });
    b.handle_command(TrameCommand::DeleteSheet {
        sheet_id: ids[2].clone(),
    });
    assert_eq!(strip(&b).2, ids[0]);
}

/// `TRAME-347`: a show puts the tab back at its slot and opens the sheet.
#[test]
fn showing_a_sheet_puts_its_tab_back_and_opens_it() {
    let mut state = TrameState::new();
    let ids = three_sheets(&mut state);
    set_visibility(&mut state, &ids[1], SheetVisibility::Hidden);
    let out = set_visibility(&mut state, &ids[1], SheetVisibility::Shown);
    assert!(out.update.is_some(), "the show is a document write");
    assert_eq!(strip(&state), (ids.clone(), Vec::new(), ids[1].clone()));
    assert_eq!(read(&mut state, 0, 1), "8");
    // A show of a shown sheet writes nothing.
    state.flush_delta();
    let out = set_visibility(&mut state, &ids[2], SheetVisibility::Shown);
    assert!(out.update.is_none());
}

/// `TRAME-349`, `TRAME-350`: a hide and a show change no cell, style,
/// formula or tab order.
#[test]
fn a_hide_or_a_show_changes_no_content_nor_order() {
    let mut state = TrameState::new();
    let ids = three_sheets(&mut state);
    let before = contents(&state, &ids);
    set_visibility(&mut state, &ids[1], SheetVisibility::Hidden);
    assert_eq!(state.sheet_order_ids(), ids);
    assert_eq!(contents(&state, &ids), before);
    set_visibility(&mut state, &ids[1], SheetVisibility::Shown);
    assert_eq!(state.sheet_order_ids(), ids);
    assert_eq!(contents(&state, &ids), before);
}

/// `TRAME-348`: two peers each hiding one of the last two shown sheets both
/// read the first tab shown, and the merge writes nothing.
#[test]
fn two_peers_hiding_the_last_two_shown_sheets_keep_one() {
    let mut base = TrameState::new();
    base.handle_command(TrameCommand::CreateSheet { name: sheet("Two") });
    let ids = base.sheet_order_ids();
    let (mut a, mut b) = two_peers(&base);
    a.flush_delta();
    b.flush_delta();
    b.handle_command(TrameCommand::ActivateSheet {
        sheet_id: ids[1].clone(),
    });
    let from_a = set_visibility(&mut a, &ids[1], SheetVisibility::Hidden)
        .update
        .expect("the hide");
    let from_b = set_visibility(&mut b, &ids[0], SheetVisibility::Hidden)
        .update
        .expect("the hide");
    let (ops_a, ops_b) = (own_ops(&a), own_ops(&b));
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    let one = (vec![ids[0].clone()], vec![ids[1].clone()], ids[0].clone());
    assert_eq!(strip(&a), one);
    assert_eq!(strip(&b), one);
    assert_eq!((own_ops(&a), own_ops(&b)), (ops_a, ops_b));
    assert!(a.flush_delta().is_none() && b.flush_delta().is_none());
}

use ambre_bus::CopyTicket;
use loro::LoroValue;

use super::super::*;
use crate::logic::test_support::{at, name, rect, span};
use crate::message::{
    CondFormatKind, CondStyle, NumberBounds, RangeBounds, TrameRefusal, ValidationKind,
    ValidationOnInvalid,
};
use crate::{SelectionKind, StylePatch};

/// A document of one sheet, a text per cell.
fn book(cells: &[(CellPos, &str)]) -> TrameState {
    let mut st = TrameState::with_peer(ambre_core::PeerId::new(1));
    for (at, text) in cells {
        write(&mut st, *at, text);
    }
    st
}

fn write(st: &mut TrameState, at: CellPos, text: &str) -> TrameOutcome {
    st.handle_command(TrameCommand::SetCellText {
        row: at.row,
        col: at.col,
        text: text.to_owned(),
    })
}

fn select(st: &mut TrameState, rect: CellRect, kind: SelectionKind) {
    st.handle_command(TrameCommand::SetActiveCell {
        row: rect.top_left.row,
        col: rect.top_left.col,
        corner_row: rect.bottom_right.row,
        corner_col: rect.bottom_right.col,
        extra: vec![],
        kind,
    });
}

/// Cut `rect` of the active sheet, and answer the payload.
fn cut(st: &mut TrameState, rect: CellRect) -> ClipboardPayload {
    select(st, rect, SelectionKind::Cells);
    payload(st.handle_command(TrameCommand::CutRange(CopyTicket::FIRST)))
}

fn payload(out: TrameOutcome) -> ClipboardPayload {
    assert!(out.update.is_none(), "a cut writes nothing");
    out.display
        .into_iter()
        .find_map(|e| match e {
            TrameEvent::Clipboard(_, payload) => Some(payload),
            _ => None,
        })
        .expect("a cut answers a payload")
}

fn paste(st: &mut TrameState, target: CellPos, payload: ClipboardPayload) -> TrameOutcome {
    st.handle_command(TrameCommand::PasteCut {
        ticket: CopyTicket::FIRST,
        target,
        payload,
    })
}

/// Cut `from` and paste it at `to`, on the active sheet.
fn shift(st: &mut TrameState, from: CellRect, to: CellPos) -> TrameOutcome {
    let payload = cut(st, from);
    paste(st, to, payload)
}

/// What the document stores. A read names a root container, so an empty one
/// counts for none.
fn content(st: &TrameState) -> std::collections::BTreeMap<String, LoroValue> {
    let LoroValue::Map(roots) = st.doc.get_deep_value() else {
        panic!("a document is a map of its roots");
    };
    roots
        .iter()
        .filter(|(_, value)| match value {
            LoroValue::Map(map) => !map.is_empty(),
            LoroValue::List(list) => !list.is_empty(),
            _ => true,
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// The text and the formula bar of a cell on screen.
fn shows(st: &mut TrameState, at: CellPos) -> (String, String) {
    let cell = display(st, at);
    (cell.text, cell.raw)
}

fn display(st: &mut TrameState, at: CellPos) -> DisplayCell {
    let out = st.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(999),
        row_start: at.row,
        row_end: at.row,
        col_start: at.col,
        col_end: at.col,
    });
    out.display
        .into_iter()
        .find_map(|e| match e {
            TrameEvent::ViewportData { cells, .. } => cells.into_iter().next(),
            _ => None,
        })
        .expect("a window")
}

fn shown(text: &str, raw: &str) -> (String, String) {
    (text.to_owned(), raw.to_owned())
}

fn finite(n: f64) -> Bounded<crate::message::CellFloat> {
    Bounded::new(n).expect("a finite number")
}

/// The error an outcome answers.
fn refusal(out: &TrameOutcome) -> Option<&TrameRefusal> {
    out.display.iter().find_map(|e| match e {
        TrameEvent::Error { refusal } => Some(refusal),
        _ => None,
    })
}

/// The values a fresh reader of the same document computes.
fn assert_reopens_alike(st: &mut TrameState, rows: u32, cols: u32) {
    let mut fresh = TrameState::new();
    fresh
        .import_snapshot(&st.export_snapshot())
        .expect("the snapshot imports");
    let sheet = st.active_sheet.clone();
    fresh.handle_command(TrameCommand::ActivateSheet { sheet_id: sheet });
    for cell in rect(0, 0, rows, cols).cells() {
        assert_eq!(shows(st, cell), shows(&mut fresh, cell), "at {cell:?}");
    }
}

/// `TRAME-391`, `TRAME-384`: the moved formula reads the cells it read, and
/// the readers of the block follow it. One undo and one redo each take the
/// whole move (`TRAME-385`).
#[test]
fn a_move_carries_the_references_in_one_step() {
    let mut st = book(&[
        (at(0, 0), "2"),
        (at(1, 0), "3"),
        (at(2, 0), "=A1*10"),
        (at(0, 1), "=A3+$A$3"),
        (at(1, 1), "=SUM(A2:A3)"),
        (at(5, 5), "9"),
        (at(3, 1), "=F6"),
    ]);
    let before = content(&st);
    let out = shift(&mut st, rect(2, 0, 2, 0), at(5, 5));
    assert!(out.update.is_some(), "the move broadcasts");
    let after = |st: &mut TrameState| {
        assert_eq!(shows(st, at(5, 5)), shown("20", "=A1*10"));
        assert_eq!(shows(st, at(2, 0)), shown("", ""));
        assert_eq!(shows(st, at(0, 1)), shown("40", "=F6+$F$6"));
        assert_eq!(shows(st, at(1, 1)), shown("3", "=SUM(A2:A3)"));
        assert_eq!(shows(st, at(3, 1)), shown("#REF!", "=#REF!"));
    };
    after(&mut st);
    assert_reopens_alike(&mut st, 6, 6);
    st.handle_command(TrameCommand::Undo);
    assert_eq!(content(&st), before, "one undo takes it all back");
    assert_eq!(shows(&mut st, at(0, 1)).0, "40");
    assert_eq!(shows(&mut st, at(3, 1)), shown("9", "=F6"));
    st.handle_command(TrameCommand::Redo);
    after(&mut st);
}

/// A move past the used range adds the lines it lands on, and is one step.
#[test]
fn a_move_past_the_used_range_is_one_step() {
    let mut st = book(&[(at(0, 0), "2"), (at(1, 0), "=A1")]);
    shift(&mut st, rect(0, 0, 0, 0), at(30, 12));
    assert_eq!(shows(&mut st, at(1, 0)), shown("2", "=M31"));
    st.handle_command(TrameCommand::Undo);
    assert_eq!(shows(&mut st, at(1, 0)), shown("2", "=A1"));
    assert_eq!(shows(&mut st, at(30, 12)).0, "");
}

/// A block that lands on a part of itself moves whole, and one that lands on
/// itself writes nothing.
#[test]
fn a_block_lands_on_a_part_of_itself() {
    let mut st = book(&[
        (at(0, 0), "1"),
        (at(1, 0), "=A1+1"),
        (at(2, 0), "=A2+1"),
        (at(3, 0), "50"),
        (at(0, 2), "=SUM(A1:A3)"),
    ]);
    let out = shift(&mut st, rect(0, 0, 2, 0), at(0, 0));
    assert!(out.update.is_none(), "a cut on itself writes nothing");
    let held = cut(&mut st, rect(0, 0, 2, 0));
    paste(&mut st, at(1, 0), held);
    assert_eq!(shows(&mut st, at(0, 0)), shown("", ""));
    assert_eq!(shows(&mut st, at(1, 0)), shown("1", "1"));
    assert_eq!(shows(&mut st, at(2, 0)), shown("2", "=A2+1"));
    assert_eq!(shows(&mut st, at(3, 0)), shown("3", "=A3+1"));
    assert_eq!(shows(&mut st, at(0, 2)), shown("6", "=SUM(A2:A4)"));
    assert_reopens_alike(&mut st, 4, 3);
}

/// A blank of the block empties the cell it lands on, and a cell with a text
/// brings its style. The source keeps its own.
#[test]
fn a_blank_of_the_block_empties_its_target() {
    let mut st = book(&[(at(0, 0), "1"), (at(4, 0), "7"), (at(5, 0), "8")]);
    select(&mut st, rect(0, 0, 0, 0), SelectionKind::Cells);
    st.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            bold: Some(Weight::Bold),
            ..Default::default()
        },
    });
    shift(&mut st, rect(0, 0, 1, 0), at(4, 0));
    let landed = display(&mut st, at(4, 0));
    assert_eq!((landed.text.as_str(), landed.bold), ("1", Weight::Bold));
    assert_eq!(shows(&mut st, at(5, 0)).0, "", "the blank landed");
    assert_eq!(display(&mut st, at(0, 0)).bold, Weight::Bold);
}

/// A blank block past the used range moves as any other: it empties what it
/// lands on, and the reference to it follows.
#[test]
fn a_blank_block_past_the_used_range_moves() {
    let mut st = book(&[(at(0, 0), "=SUM(H20:H21)"), (at(1, 0), "7")]);
    shift(&mut st, rect(19, 7, 20, 7), at(1, 0));
    assert_eq!(shows(&mut st, at(0, 0)), shown("0", "=SUM(A2:A3)"));
    assert_eq!(shows(&mut st, at(1, 0)).0, "");
}

/// A move to another sheet qualifies what the block leaves behind, and every
/// reader of the block, on each sheet, follows it.
#[test]
fn a_move_to_another_sheet_carries_the_references() {
    let mut st = book(&[(at(0, 0), "2"), (at(1, 0), "=A1*10"), (at(0, 1), "=A2+1")]);
    let first = st.active_sheet.clone();
    st.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Two"),
    });
    let second = st.sheet_order_ids().last().cloned().expect("two sheets");
    st.handle_command(TrameCommand::ActivateSheet {
        sheet_id: second.clone(),
    });
    write(&mut st, at(5, 0), "=Sheet1!A2*2");
    st.handle_command(TrameCommand::ActivateSheet {
        sheet_id: first.clone(),
    });
    let held = cut(&mut st, rect(1, 0, 1, 0));
    st.handle_command(TrameCommand::ActivateSheet { sheet_id: second });
    paste(&mut st, at(2, 2), held);
    assert_eq!(shows(&mut st, at(2, 2)), shown("20", "=Sheet1!A1*10"));
    assert_eq!(shows(&mut st, at(5, 0)), shown("40", "=C3*2"));
    assert_reopens_alike(&mut st, 6, 3);
    st.handle_command(TrameCommand::ActivateSheet { sheet_id: first });
    assert_eq!(shows(&mut st, at(0, 1)), shown("21", "=Two!C3+1"));
    assert_eq!(shows(&mut st, at(1, 0)).0, "", "the source is empty");
    st.handle_command(TrameCommand::Undo);
    assert_eq!(shows(&mut st, at(0, 1)), shown("21", "=A2+1"));
    assert_eq!(shows(&mut st, at(1, 0)), shown("20", "=A1*10"));
}

/// `TRAME-391`: a formula a merge covers follows the block too, on this sheet
/// and on another one. It reads the moved cell once the merge goes.
#[test]
fn a_formula_under_a_merge_follows_the_block() {
    for elsewhere in [false, true] {
        let mut st = book(&[(at(1, 0), "3")]);
        let first = st.active_sheet.clone();
        let mut second = first.clone();
        if elsewhere {
            st.handle_command(TrameCommand::CreateSheet {
                name: crate::logic::test_support::sheet("Two"),
            });
            second = st.sheet_order_ids().last().cloned().expect("two sheets");
            st.handle_command(TrameCommand::ActivateSheet {
                sheet_id: second.clone(),
            });
        }
        let rows = rect(6, 0, 7, 0);
        select(&mut st, rows, SelectionKind::Cells);
        st.handle_command(TrameCommand::MergeCells { rect: rows });
        write(&mut st, at(7, 0), "=Sheet1!A2*10");
        st.handle_command(TrameCommand::ActivateSheet { sheet_id: first });
        shift(&mut st, rect(1, 0, 1, 0), at(4, 4));
        st.handle_command(TrameCommand::ActivateSheet { sheet_id: second });
        st.handle_command(TrameCommand::UnmergeCells {
            row: Pos::new(6),
            col: Pos::ZERO,
        });
        let (value, text) = shows(&mut st, at(7, 0));
        assert_eq!(value, "30", "{text}, elsewhere: {elsewhere}");
    }
}

/// `TRAME-386`: the second paste of one cut, and a paste after the source
/// changed, are copies: the source stays, and a relative reference shifts.
#[test]
fn a_cut_that_can_no_longer_move_pastes_a_copy() {
    let cells = [(at(0, 0), "2"), (at(0, 1), "=A1")];
    let mut st = book(&cells);
    let held = cut(&mut st, rect(0, 1, 0, 1));
    paste(&mut st, at(2, 1), held.clone());
    paste(&mut st, at(0, 1), held.clone());
    assert_eq!(shows(&mut st, at(2, 1)), shown("2", "=A1"));
    assert_eq!(shows(&mut st, at(0, 1)), shown("2", "=A1"), "a copy landed");

    let mut st = book(&cells);
    let held = cut(&mut st, rect(0, 1, 0, 1));
    write(&mut st, at(0, 1), "5");
    paste(&mut st, at(2, 1), held);
    assert_eq!(shows(&mut st, at(0, 1)).0, "5", "the source stays");
    assert_eq!(shows(&mut st, at(2, 1)).1, "=A3", "a copy shifts");

    // The ticket of another cut moves nothing.
    let mut st = book(&cells);
    let held = cut(&mut st, rect(0, 1, 0, 1));
    st.handle_command(TrameCommand::PasteCut {
        ticket: CopyTicket::FIRST.next(),
        target: at(2, 1),
        payload: held,
    });
    assert_eq!(shows(&mut st, at(0, 1)).1, "=A1");
}

/// `TRAME-386`: the cut holds the lines of its block, so an insert above it
/// between the cut and the paste moves the same cells.
#[test]
fn a_cut_follows_its_lines_until_the_paste() {
    let mut st = book(&[(at(0, 0), "2"), (at(1, 0), "=A1"), (at(1, 1), "=A2")]);
    let held = cut(&mut st, rect(1, 0, 1, 0));
    st.handle_command(TrameCommand::InsertRow {
        at: Pos::<Row>::ZERO,
    });
    paste(&mut st, at(5, 5), held);
    assert_eq!(shows(&mut st, at(5, 5)), shown("2", "=A2"));
    assert_eq!(shows(&mut st, at(2, 1)), shown("2", "=F6"));
    // The references bind to lines: an insert after the move moves them.
    st.handle_command(TrameCommand::InsertRow {
        at: Pos::<Row>::ZERO,
    });
    assert_eq!(shows(&mut st, at(6, 5)), shown("2", "=A3"));
    assert_eq!(shows(&mut st, at(3, 1)), shown("2", "=F7"));
}

/// Whole columns move with the references to them, `A:A` included.
#[test]
fn whole_columns_move_with_their_references() {
    let mut st = book(&[(at(0, 0), "2"), (at(1, 0), "3"), (at(0, 2), "=SUM(A:A)")]);
    select(&mut st, rect(0, 0, 0, 0), SelectionKind::Cols);
    let held = payload(st.handle_command(TrameCommand::CutRange(CopyTicket::FIRST)));
    paste(&mut st, at(0, 4), held);
    assert_eq!(shows(&mut st, at(1, 4)).0, "3");
    assert_eq!(shows(&mut st, at(0, 2)), shown("5", "=SUM(E:E)"));
}

/// `TRAME-387`: a merge an edge of either rectangle cuts refuses the move, a
/// merge of the block moves, and one the block covers goes.
#[test]
fn a_merge_moves_whole_or_refuses_the_move() {
    let mut st = book(&[(at(0, 0), "1"), (at(6, 0), "7")]);
    for master in [at(0, 0), at(6, 0)] {
        st.handle_command(TrameCommand::MergeCells {
            rect: span(1, 2).block_at(master),
        });
    }
    let before = content(&st);
    for (from, to, why) in [
        (rect(0, 0, 0, 0), at(3, 0), "a part of a merge leaves"),
        (rect(3, 3, 3, 3), at(6, 1), "the block lands in a merge"),
    ] {
        let out = shift(&mut st, from, to);
        assert_eq!(refusal(&out), Some(&TrameRefusal::MoveSplitsMerge), "{why}");
        assert_eq!(content(&st), before, "{why}: nothing is written");
    }
    // The same cut still moves where it fits.
    let held = cut(&mut st, rect(0, 0, 0, 1));
    assert!(refusal(&paste(&mut st, at(6, 1), held.clone())).is_some());
    paste(&mut st, at(6, 0), held);
    assert_eq!(shows(&mut st, at(6, 0)).0, "1");
    let merges: Vec<CellRect> = st
        .merges
        .iter()
        .map(|(master, end)| CellRect::spanning(*master, *end))
        .collect();
    assert_eq!(merges, vec![span(1, 2).block_at(at(6, 0))]);
    assert_reopens_alike(&mut st, 7, 3);
}

/// The rule that admits a number from 0 to `max`.
fn upto(max: f64) -> ValidationKind {
    ValidationKind::NumberRange {
        limits: NumberBounds::new(finite(0.0), finite(max)).expect("lowest first"),
        bounds: RangeBounds::Inclusive,
    }
}

/// `TRAME-387`: a data rule the block lands on judges each value, and refuses
/// the whole move. The rules of the block move with it.
#[test]
fn a_data_rule_judges_the_move_and_moves_with_its_block() {
    let mut st = book(&[(at(0, 0), "1"), (at(1, 0), "50")]);
    let sheet_id = st.active_sheet.clone();
    st.handle_command(TrameCommand::AddValidation {
        sheet_id: sheet_id.clone(),
        range: rect(4, 0, 6, 0),
        kind: upto(9.0),
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    });
    let before = content(&st);
    let out = shift(&mut st, rect(0, 0, 1, 0), at(4, 0));
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, TrameEvent::ValidationError { .. })),
        "the rule is named: {:?}",
        out.display
    );
    assert_eq!(content(&st), before, "nothing is written");

    st.handle_command(TrameCommand::AddValidation {
        sheet_id: sheet_id.clone(),
        range: rect(0, 0, 1, 0),
        kind: upto(99.0),
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    });
    shift(&mut st, rect(0, 0, 1, 0), at(0, 3));
    let rules: Vec<CellRect> = st.validations().iter().map(|r| r.rect).collect();
    assert!(rules.contains(&rect(0, 3, 1, 3)), "{rules:?}");
    assert!(!rules.contains(&rect(0, 0, 1, 0)), "{rules:?}");
}

/// `TRAME-387`: the rule of a block never judges it, not even where the block
/// lands on a part of its own old place.
#[test]
fn the_rule_of_a_block_does_not_judge_its_own_move() {
    let mut st = book(&[(at(0, 0), "100"), (at(1, 0), "50")]);
    let sheet_id = st.active_sheet.clone();
    st.handle_command(TrameCommand::AddValidation {
        sheet_id,
        range: rect(0, 0, 1, 0),
        kind: upto(60.0),
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    });
    shift(&mut st, rect(0, 0, 1, 0), at(1, 0));
    assert_eq!(shows(&mut st, at(1, 0)).0, "100");
    assert_eq!(shows(&mut st, at(2, 0)).0, "50");
    let rules: Vec<CellRect> = st.validations().iter().map(|r| r.rect).collect();
    assert_eq!(rules, vec![rect(1, 0, 2, 0)]);
}

/// `TRAME-388`: a rule that lands replaces the ones the paste covers, and a
/// wider one that opens on the same cell stays. A block with no rule leaves
/// the rules of its target.
#[test]
fn a_landing_rule_replaces_the_rules_it_covers() {
    let ruled = |target: CellRect, own: Option<CellRect>| {
        let mut st = book(&[(at(0, 0), "1"), (at(1, 0), "2")]);
        for range in own.into_iter().chain([target]) {
            let sheet_id = st.active_sheet.clone();
            st.handle_command(TrameCommand::AddValidation {
                sheet_id,
                range,
                kind: upto(60.0),
                on_invalid: ValidationOnInvalid::Reject,
                message: String::new(),
            });
        }
        shift(&mut st, rect(0, 0, 1, 0), at(4, 0));
        let mut rules: Vec<CellRect> = st.validations().iter().map(|r| r.rect).collect();
        rules.sort_by_key(|r| (r.top_left.row, r.bottom_right.row));
        rules
    };
    let own = Some(rect(0, 0, 1, 0));
    assert_eq!(ruled(rect(5, 0, 5, 0), own), vec![rect(4, 0, 5, 0)]);
    assert_eq!(ruled(rect(4, 0, 8, 0), own), vec![rect(4, 0, 8, 0)]);
    assert_eq!(ruled(rect(5, 0, 5, 0), None), vec![rect(5, 0, 5, 0)]);
}

/// `TRAME-388`: a defined name follows its cells, and reads `#REF!` once the
/// paste covers them.
#[test]
fn a_defined_name_follows_its_cells() {
    let mut st = book(&[
        (at(0, 0), "2"),
        (at(1, 0), "3"),
        (at(0, 3), "=SUM(TOTAL)"),
        (at(1, 3), "=PIVOT+1"),
        (at(8, 0), "4"),
    ]);
    for (n, target) in [("TOTAL", "A1:A2"), ("PIVOT", "A9")] {
        st.handle_command(TrameCommand::DefineName {
            name: name(n),
            reference: target.to_owned(),
        });
    }
    shift(&mut st, rect(0, 0, 1, 0), at(4, 1));
    assert_eq!(shows(&mut st, at(0, 3)), shown("5", "=SUM(TOTAL)"));
    shift(&mut st, rect(4, 1, 5, 1), at(7, 0));
    assert_eq!(shows(&mut st, at(0, 3)).0, "5");
    assert_eq!(shows(&mut st, at(1, 3)).0, "#REF!");
    assert_reopens_alike(&mut st, 9, 4);
    st.handle_command(TrameCommand::Undo);
    assert_eq!(shows(&mut st, at(1, 3)).0, "5");
}

/// `TRAME-388`: a conditional format of the block moves with it, and the
/// operand of any other one follows the cell it reads.
#[test]
fn a_conditional_format_follows_its_cells() {
    let mut st = book(&[(at(0, 0), "5"), (at(0, 1), "3"), (at(4, 4), "9")]);
    let sheet_id = st.active_sheet.clone();
    for range in [rect(0, 0, 0, 0), rect(4, 4, 4, 4)] {
        st.handle_command(TrameCommand::AddCondFormat {
            sheet_id: sheet_id.clone(),
            range,
            rule: CondFormatKind::GreaterThan("=$B$1".to_owned()),
            style: CondStyle {
                fg: None,
                bg: None,
                bold: Weight::Bold,
            },
            priority: ambre_core::Rank::new(0),
        });
    }
    // The operand's cell moves: both rules still compare with it.
    shift(&mut st, rect(0, 1, 0, 1), at(7, 2));
    write(&mut st, at(7, 2), "7");
    assert_eq!(display(&mut st, at(0, 0)).bold, Weight::Regular, "5 > 7");
    assert_eq!(display(&mut st, at(4, 4)).bold, Weight::Bold, "9 > 7");
    // The first rule moves with its cell.
    write(&mut st, at(0, 0), "8");
    shift(&mut st, rect(0, 0, 0, 0), at(2, 2));
    assert_eq!(display(&mut st, at(2, 2)).bold, Weight::Bold);
    write(&mut st, at(0, 0), "8");
    assert_eq!(display(&mut st, at(0, 0)).bold, Weight::Regular);
}

/// `TRAME-389`: a comment thread follows its cell, and the undo of the move
/// brings it back.
#[test]
fn a_comment_thread_follows_its_cell() {
    let mut st = book(&[(at(0, 0), "5")]);
    st.set_user_id(ambre_core::id::Id::<ambre_core::id::User>::from_bytes(
        [1; 16],
    ));
    st.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::try_from("Ada".to_owned())
            .expect("a name"),
    );
    st.handle_command(TrameCommand::AddComment {
        text: "why".to_owned(),
        now: ambre_core::Instant::new(1_000),
    });
    let place = |st: &TrameState| {
        st.threads_of(&st.active_sheet, &st.index)
            .first()
            .and_then(|thread| thread.at)
    };
    shift(&mut st, rect(0, 0, 0, 0), at(3, 3));
    assert_eq!(place(&st), Some(at(3, 3)));
    st.handle_command(TrameCommand::Undo);
    assert_eq!(place(&st), Some(at(0, 0)));
    assert_eq!(shows(&mut st, at(0, 0)).0, "5");
    st.handle_command(TrameCommand::Redo);
    assert_eq!(place(&st), Some(at(3, 3)));
}

/// `TRAME-391`: a formula of a deleted row the document still holds follows
/// the block too, so the undo of the delete reads the moved cell.
#[test]
fn a_formula_of_a_hidden_row_follows_the_block() {
    let mut st = book(&[(at(3, 0), "2"), (at(1, 0), "8"), (at(0, 0), "=A4")]);
    let base = st.export_snapshot();
    let mut peer = TrameState::with_peer(ambre_core::PeerId::new(2));
    peer.import_snapshot(&base).expect("the snapshot imports");
    select(&mut peer, rect(0, 0, 1, 0), SelectionKind::Cells);
    let deleted = peer.handle_command(TrameCommand::DeleteSelectedRows);
    st.apply_remote(&deleted.update.expect("a delta"));
    shift(&mut st, rect(1, 0, 1, 0), at(1, 3));
    peer.import_snapshot(&st.export_snapshot())
        .expect("the snapshot imports");
    peer.handle_command(TrameCommand::Undo);
    assert_eq!(shows(&mut peer, at(0, 0)), shown("2", "=D4"));
}

/// `TRAME-386`: a cut whose sheet is deleted before the paste pastes a copy.
#[test]
fn a_cut_of_a_deleted_sheet_pastes_a_copy() {
    let mut st = book(&[(at(0, 0), "2")]);
    let first = st.active_sheet.clone();
    st.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Two"),
    });
    let held = cut(&mut st, rect(0, 0, 0, 0));
    st.handle_command(TrameCommand::DeleteSheet { sheet_id: first });
    let out = paste(&mut st, at(1, 1), held);
    assert!(out.update.is_some());
    assert_eq!(shows(&mut st, at(1, 1)).0, "2");
    st.handle_command(TrameCommand::Undo);
    assert_eq!(shows(&mut st, at(1, 1)).0, "");
}

/// Two peers over the same cells.
fn two(cells: &[(CellPos, &str)]) -> (TrameState, TrameState) {
    let ada = book(cells);
    let mut bob = TrameState::with_peer(ambre_core::PeerId::new(2));
    bob.import_snapshot(&ada.export_snapshot())
        .expect("the snapshot imports");
    (ada, bob)
}

/// Each peer takes what the other wrote, and both show one grid, as a reopen
/// does.
fn meet(ada: &mut TrameState, bob: &mut TrameState) {
    let (from_ada, from_bob) = (ada.export_snapshot(), bob.export_snapshot());
    ada.import_snapshot(&from_bob).expect("it imports");
    bob.import_snapshot(&from_ada).expect("it imports");
    for cell in rect(0, 0, 9, 6).cells() {
        assert_eq!(shows(ada, cell), shows(bob, cell), "at {cell:?}");
    }
    assert_reopens_alike(ada, 9, 6);
}

const GRID: [(u32, u32, &str); 5] = [
    (0, 0, "2"),
    (1, 0, "3"),
    (2, 0, "4"),
    (0, 1, "=A2*10"),
    (5, 5, "7"),
];

fn grid() -> Vec<(CellPos, &'static str)> {
    GRID.iter()
        .map(|(r, c, text)| (at(*r, *c), *text))
        .collect()
}

/// `TRAME-390`: Bob types a formula that reads a cell while Ada moves that
/// cell. No operation records a move, so his formula reads the cell he named,
/// now empty. Every screen shows the same.
#[test]
fn a_formula_typed_during_a_move_reads_the_cell_it_named() {
    let (mut ada, mut bob) = two(&grid());
    shift(&mut ada, rect(1, 0, 1, 0), at(4, 4));
    write(&mut bob, at(2, 1), "=A2+1");
    meet(&mut ada, &mut bob);
    assert_eq!(shows(&mut bob, at(0, 1)), shown("30", "=E5*10"));
    assert_eq!(shows(&mut bob, at(2, 1)), shown("1", "=A2+1"));
}

/// `TRAME-390`: two peers cut one block to two places. It stands at both, the
/// source is empty, and each reader follows one of the two.
#[test]
fn two_peers_that_cut_one_block_leave_it_at_both_places() {
    let (mut ada, mut bob) = two(&grid());
    shift(&mut ada, rect(1, 0, 1, 0), at(4, 4));
    shift(&mut bob, rect(1, 0, 1, 0), at(4, 6));
    meet(&mut ada, &mut bob);
    assert_eq!(shows(&mut ada, at(4, 4)).0, "3");
    assert_eq!(shows(&mut ada, at(4, 6)).0, "3");
    assert_eq!(shows(&mut ada, at(1, 0)).0, "");
    let reader = shows(&mut ada, at(0, 1));
    assert!(
        reader == shown("30", "=E5*10") || reader == shown("30", "=G5*10"),
        "{reader:?}"
    );
}

/// `TRAME-390`: a peer deletes a row of the source, and the block it moved
/// from stands at the target. A peer deletes a row of the target, and what
/// landed there goes with it.
#[test]
fn a_row_deleted_during_a_move_takes_its_own_cells_alone() {
    let (mut ada, mut bob) = two(&grid());
    shift(&mut ada, rect(1, 0, 1, 0), at(5, 4));
    bob.handle_command(TrameCommand::DeleteRow { at: Pos::new(1) });
    meet(&mut ada, &mut bob);
    assert_eq!(shows(&mut ada, at(4, 4)).0, "3", "the value left the row");

    let (mut ada, mut bob) = two(&grid());
    shift(&mut ada, rect(1, 0, 1, 0), at(5, 4));
    bob.handle_command(TrameCommand::DeleteRow { at: Pos::new(5) });
    meet(&mut ada, &mut bob);
    let reader = shows(&mut ada, at(0, 1)).0;
    assert_eq!(reader, "#REF!", "the reader names a gone row");
}

/// `TRAME-385`: the undo of a move keeps what a peer typed since, and puts
/// every other cell back.
#[test]
fn the_undo_of_a_move_keeps_a_later_write_of_a_peer() {
    let (mut ada, mut bob) = two(&grid());
    shift(&mut ada, rect(1, 0, 2, 0), at(4, 4));
    meet(&mut ada, &mut bob);
    write(&mut bob, at(4, 4), "50");
    meet(&mut ada, &mut bob);
    assert_eq!(shows(&mut ada, at(0, 1)).0, "500");
    ada.handle_command(TrameCommand::Undo);
    meet(&mut ada, &mut bob);
    assert_eq!(shows(&mut bob, at(4, 4)).0, "50", "the peer's value stands");
    assert_eq!(shows(&mut bob, at(1, 0)).0, "3");
    assert_eq!(shows(&mut bob, at(2, 0)).0, "4");
    assert_eq!(shows(&mut bob, at(5, 4)).0, "");
    assert_eq!(shows(&mut bob, at(0, 1)), shown("30", "=A2*10"));
}

/// `TRAME-387`: a move that would pass the last row writes nothing, and the
/// cut still waits for a paste.
#[test]
fn a_move_past_the_grid_writes_nothing() {
    let mut st = book(&[(at(0, 0), "1"), (at(1, 0), "2")]);
    let before = content(&st);
    let held = cut(&mut st, rect(0, 0, 1, 0));
    let last = CellPos::new(crate::LAST_ROW, Pos::ZERO);
    let out = paste(&mut st, last, held.clone());
    assert!(
        out.display.iter().any(|event| matches!(
            event,
            TrameEvent::Error {
                refusal: TrameRefusal::BeyondCap(cells)
            } if cells.get() == 2
        )),
        "the move names what it could not place"
    );
    assert_eq!(content(&st), before);
    paste(&mut st, at(4, 4), held);
    assert_eq!(shows(&mut st, at(5, 4)).0, "2");
}

/// `TRAME-388`: the list of a data rule follows the range it reads its values
/// from.
#[test]
fn a_list_rule_follows_the_range_it_reads() {
    let mut st = book(&[(at(0, 0), "red"), (at(1, 0), "blue")]);
    let sheet_id = st.active_sheet.clone();
    st.handle_command(TrameCommand::AddValidation {
        sheet_id: sheet_id.clone(),
        range: rect(4, 4, 4, 4),
        kind: ValidationKind::ListRange {
            sheet: sheet_id.clone(),
            range: rect(0, 0, 1, 0),
        },
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    });
    shift(&mut st, rect(0, 0, 1, 0), at(2, 2));
    write(&mut st, at(4, 4), "blue");
    assert_eq!(shows(&mut st, at(4, 4)).0, "blue", "the list holds it");
    write(&mut st, at(4, 4), "green");
    assert_eq!(shows(&mut st, at(4, 4)).0, "blue", "the rule still judges");
}

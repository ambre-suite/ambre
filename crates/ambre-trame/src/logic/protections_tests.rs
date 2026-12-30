use super::*;
use crate::logic::gestures;
use crate::logic::test_support::{at, rect};
use ambre_core::authorship::SessionNonce;
use ambre_core::{Count, DisplayName, FixedBytes, PeerId, Validated};

const OWNER: u8 = 1;
const ANA: u8 = 2;
const BOB: u8 = 3;

fn user(n: u8) -> Id<User> {
    Id::from_bytes([n; 16])
}

fn role_of(who: u8) -> Role {
    if who == OWNER {
        Role::Owner
    } else {
        Role::Editor
    }
}

fn member(who: u8) -> DocumentMember {
    DocumentMember {
        user_id: user(who),
        name: Validated::<DisplayName>::try_from(format!("user {who}")).expect("a name"),
        role: role_of(who),
    }
}

/// A workbook of `who`, in a document `OWNER` owns.
fn session(who: u8) -> TrameState {
    let mut state = TrameState::with_peer(PeerId::new(u64::from(who)));
    state.set_user_id(user(who));
    drop(state.set_own_role(role_of(who)));
    drop(state.set_members([OWNER, ANA, BOB].map(member).to_vec()));
    state
}

/// `to` takes the whole workbook of `from`, and each knows who signs for the
/// other.
fn join(from: &mut TrameState, to: &mut TrameState) {
    to.apply_remote_snapshot(&from.export_snapshot());
    let nonce = FixedBytes::<SessionNonce>::from_array([0; 16]);
    to.admit_signer(PeerId::new(from.doc.peer_id()), from.my_user_id, nonce);
    from.admit_signer(PeerId::new(to.doc.peer_id()), to.my_user_id, nonce);
}

fn terms(allowed: &[u8]) -> ProtectionTerms {
    ProtectionTerms {
        allowed: allowed.iter().map(|n| user(*n)).collect(),
        description: "Agreed with the bank".to_owned(),
    }
}

fn protect(state: &mut TrameState, range: CellRect, allowed: &[u8]) -> TrameOutcome {
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::Protection(ProtectionWrite::Add {
        sheet_id,
        range,
        terms: terms(allowed),
    }))
}

/// Six rows of three columns that hold `r{row}c{col}`, where Ana protected
/// B2:B4 and lets nobody else write. Ana's session, then Bob's.
fn closed_to_bob() -> (TrameState, TrameState) {
    let mut ana = session(ANA);
    for cell in rect(0, 0, 5, 2).cells() {
        let text = format!("r{}c{}", cell.row.get(), cell.col.get());
        ana.enter_text(cell.row, cell.col, text);
    }
    protect(&mut ana, rect(1, 1, 3, 1), &[]);
    let mut bob = session(BOB);
    join(&mut ana, &mut bob);
    (ana, bob)
}

/// The refusals `outcome` tells: the range and the cells left. Each names
/// Ana, who protected the range.
fn refusals(outcome: &TrameOutcome) -> Vec<(CellRect, Count<ambre_core::Cells>)> {
    outcome
        .display
        .iter()
        .filter_map(|event| match event {
            TrameEvent::ProtectionDenied {
                range,
                left,
                author,
                description,
                ..
            } => {
                let ana = author.as_ref().map(|name| name.as_str().to_owned());
                assert_eq!(ana, Some(format!("user {ANA}")));
                assert_eq!(description, "Agreed with the bank");
                Some((*range, *left))
            }
            _ => None,
        })
        .collect()
}

fn select(state: &mut TrameState, range: CellRect) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: range.top_left.row,
        col: range.top_left.col,
        corner_row: range.bottom_right.row,
        corner_col: range.bottom_right.col,
        extra: vec![],
        kind: crate::message::SelectionKind::Cells,
    });
}

fn ranges(state: &TrameState) -> Vec<CellRect> {
    state.protections().into_iter().map(|p| p.rect).collect()
}

fn text(state: &TrameState, row: u32, col: u32) -> String {
    state.cell_raw(at(row, col)).as_str().to_owned()
}

/// `TRAME-FEAT-048`: a command that moves or joins cells of a closed range
/// writes nothing, and tells the range and its reason.
#[test]
fn a_command_over_a_closed_range_is_refused_whole() {
    use TrameCommand as C;
    let row = Pos::<Row>::new;
    let col = Pos::<Col>::new;
    let cases: Vec<(&str, CellRect, TrameCommand)> = vec![
        ("rows deleted", rect(3, 0, 5, 0), C::DeleteSelectedRows),
        ("columns deleted", rect(0, 1, 0, 2), C::DeleteSelectedCols),
        ("a row inserted inside", rect(2, 0, 2, 0), C::InsertRowAbove),
        (
            "a row inserted inside, below",
            rect(1, 0, 1, 0),
            C::InsertRowBelow,
        ),
        ("a sort", rect(2, 0, 5, 2), C::SortSelectionAsc),
        ("a sort of the sheet", rect(0, 0, 0, 0), C::SortSheetDesc),
        ("a merge", rect(3, 1, 4, 1), C::MergeSelection),
        ("a link", rect(1, 1, 1, 1), C::SetCellLink { link: None }),
        (
            "a closed row moved out",
            rect(0, 0, 0, 0),
            C::MoveRow {
                from: row(2),
                to: row(5),
            },
        ),
        (
            "a row moved in, from above",
            rect(0, 0, 0, 0),
            C::MoveRow {
                from: row(0),
                to: row(1),
            },
        ),
        (
            "a row moved in, from below",
            rect(0, 0, 0, 0),
            C::MoveRow {
                from: row(5),
                to: row(3),
            },
        ),
        (
            "the closed column moved",
            rect(0, 0, 0, 0),
            C::MoveColumn {
                from: col(1),
                to: col(0),
            },
        ),
        (
            "the sheet deleted",
            rect(0, 0, 0, 0),
            C::DeleteSheet {
                sheet_id: crate::logic::document::schema::default_sheet(),
            },
        ),
    ];
    for (what, selection, command) in cases {
        let (_ana, mut bob) = closed_to_bob();
        select(&mut bob, selection);
        let before = bob.doc.oplog_vv();
        let outcome = bob.handle_command(command);
        assert!(outcome.update.is_none(), "{what}");
        assert_eq!(bob.doc.oplog_vv(), before, "{what} writes nothing");
        assert_eq!(
            refusals(&outcome),
            [(rect(1, 1, 3, 1), Count::ZERO)],
            "{what}"
        );
    }
}

/// `TRAME-FEAT-048`: lines inserted or moved beside a closed range land.
#[test]
fn a_command_beside_a_closed_range_lands() {
    use TrameCommand as C;
    let row = Pos::<Row>::new;
    for (what, selection, command) in [
        ("a row above", rect(1, 0, 1, 0), C::InsertRowAbove),
        ("a row below", rect(3, 0, 3, 0), C::InsertRowBelow),
        ("a delete below", rect(4, 0, 5, 0), C::DeleteSelectedRows),
        (
            "a row moved past it",
            rect(0, 0, 0, 0),
            C::MoveRow {
                from: row(5),
                to: row(0),
            },
        ),
    ] {
        let (_ana, mut bob) = closed_to_bob();
        select(&mut bob, selection);
        let outcome = bob.handle_command(command);
        assert!(refusals(&outcome).is_empty(), "{what}");
        assert!(outcome.update.is_some(), "{what}");
        let held: Vec<String> = ranges(&bob)
            .into_iter()
            .flat_map(CellRect::cells)
            .map(|c| bob.cell_raw(c).as_str().to_owned())
            .collect();
        assert_eq!(held, ["r1c1", "r2c1", "r3c1"], "{what}");
    }
}

/// `TRAME-FEAT-048`: a value typed in a closed cell is refused, and the cell
/// is drawn back.
#[test]
fn a_typed_value_is_refused_in_a_closed_cell() {
    let (_ana, mut bob) = closed_to_bob();
    let outcome = bob.enter_text(Pos::new(1), Pos::new(1), "mine".to_owned());
    assert!(outcome.update.is_none());
    assert_eq!(refusals(&outcome), [(rect(1, 1, 3, 1), Count::ZERO)]);
    assert!(
        outcome
            .display
            .iter()
            .any(|e| matches!(e, TrameEvent::CellsChanged { .. } | TrameEvent::DataReset))
    );
    assert_eq!(text(&bob, 1, 1), "r1c1");
}

/// `TRAME-FEAT-102`: a batch leaves the closed cells, writes the others and
/// counts what it left.
#[test]
fn a_batch_writes_the_open_cells_and_counts_the_others() {
    use TrameCommand as C;
    let find = || {
        Some(ambre_bus::app::find::FindQuery {
            text: ambre_bus::app::find::FindText::new("c1".to_owned()).expect("a query"),
            options: FindOptions::default(),
        })
    };
    let batch = rect(0, 1, 5, 1)
        .cells()
        .map(|c| (c, "x".to_owned()))
        .collect::<Vec<_>>();
    let style = StylePatch {
        bold: Some(Weight::Bold),
        ..StylePatch::default()
    };
    let cases: Vec<(&str, TrameCommand)> = vec![
        ("typed in a selection", C::SetCellsBatch { cells: batch }),
        (
            "a paste",
            gestures::paste_text(at(0, 1), "x\nx\nx\nx\nx\nx"),
        ),
        (
            "a fill",
            C::FillRange {
                sheet_id: crate::logic::document::schema::default_sheet(),
                src: rect(0, 1, 0, 1),
                dest: rect(0, 1, 5, 1),
                mode: crate::message::FillMode::Auto,
            },
        ),
        (
            "a replace",
            C::ReplaceAll {
                query: find(),
                replacement: "x".to_owned(),
            },
        ),
        ("a style", C::SetCellStyle { patch: style }),
        (
            "a toggle",
            C::ToggleCellStyle {
                toggle: crate::message::StyleToggle::Bold,
            },
        ),
    ];
    for (what, command) in cases {
        let (_ana, mut bob) = closed_to_bob();
        select(&mut bob, rect(0, 1, 5, 1));
        let outcome = bob.handle_command(command);
        assert!(outcome.update.is_some(), "{what}");
        assert_eq!(
            refusals(&outcome),
            [(rect(1, 1, 3, 1), Count::new(3))],
            "{what}"
        );
        for row in 1..=3 {
            assert_eq!(text(&bob, row, 1), format!("r{row}c1"), "{what}");
            assert!(!bob.bold.contains(&at(row, 1)), "{what}");
        }
        assert!(
            text(&bob, 5, 1) != "r5c1" || bob.bold.contains(&at(5, 1)),
            "{what} reaches the open cells"
        );
    }
}

/// `TRAME-FEAT-048`: a cut takes no closed cell away, and lands on none.
#[test]
fn a_cut_leaves_and_reaches_no_closed_cell() {
    for (from, to) in [(rect(1, 1, 1, 1), at(5, 2)), (rect(5, 2, 5, 2), at(1, 1))] {
        let (_ana, mut bob) = closed_to_bob();
        select(&mut bob, from);
        let mut refused = Vec::new();
        for command in crate::logic::test_support::move_commands(from, to, None) {
            refused.extend(refusals(&bob.handle_command(command)));
        }
        assert_eq!(refused, [(rect(1, 1, 3, 1), Count::ZERO)]);
        assert_eq!(text(&bob, 1, 1), "r1c1");
        assert_eq!(text(&bob, 5, 2), "r5c2");
    }
}

/// `TRAME-FEAT-104`: the author, a user the author allows and an owner of the
/// document write. The rest do not, and a session with no user does not.
#[test]
fn the_author_the_allowed_and_an_owner_write() {
    for (who, writes) in [(OWNER, true), (ANA, true), (BOB, true), (9, false)] {
        let mut ana = session(ANA);
        ana.enter_text(Pos::new(0), Pos::new(0), "a".to_owned());
        protect(&mut ana, rect(0, 0, 0, 0), &[BOB]);
        let mut reader = session(who);
        join(&mut ana, &mut reader);
        let outcome = reader.enter_text(Pos::new(0), Pos::new(0), "b".to_owned());
        assert_eq!(refusals(&outcome).is_empty(), writes, "{who}");
        assert_eq!(text(&reader, 0, 0), if writes { "b" } else { "a" }, "{who}");
    }
}

/// `TRAME-FEAT-105`: the author and an owner change and remove a protection.
/// A user allowed to write does not. The author stays through a change.
#[test]
fn the_author_and_an_owner_alone_change_a_protection() {
    for (who, edits) in [(OWNER, true), (ANA, true), (BOB, false)] {
        let mut ana = session(ANA);
        protect(&mut ana, rect(0, 0, 1, 0), &[BOB]);
        let mut state = session(who);
        join(&mut ana, &mut state);
        let held = state.protections().remove(0);
        let sheet_id = state.active_sheet.clone();
        let update = TrameCommand::Protection(ProtectionWrite::Update {
            sheet_id: sheet_id.clone(),
            id: held.id.clone(),
            range: rect(0, 0, 4, 0),
            terms: terms(&[]),
        });
        let outcome = state.handle_command(update);
        assert_eq!(outcome.update.is_some(), edits, "{who}");
        if edits {
            assert_eq!(ranges(&state), [rect(0, 0, 4, 0)]);
            assert_eq!(state.protections()[0].author, user(ANA));
        } else {
            assert_eq!(refusals(&outcome).len(), 1);
            assert_eq!(state.protections(), std::slice::from_ref(&held));
        }
        let remove = TrameCommand::Protection(ProtectionWrite::Remove {
            sheet_id,
            id: held.id,
        });
        state.handle_command(remove);
        assert_eq!(state.protections().is_empty(), edits, "{who}");
    }
}

/// `TRAME-FEAT-106`: no undo takes a protection back.
#[test]
fn an_undo_leaves_a_protection() {
    let mut ana = session(ANA);
    ana.enter_text(Pos::new(0), Pos::new(0), "a".to_owned());
    protect(&mut ana, rect(0, 0, 0, 0), &[]);
    ana.handle_command(TrameCommand::Undo);
    assert_eq!(text(&ana, 0, 0), "", "the undo reached the value");
    assert_eq!(ranges(&ana), [rect(0, 0, 0, 0)]);
}

/// `TRAME-FEAT-103`: a range follows its lines through each edit of its
/// author, and the undo puts it back. One with no line left goes.
#[test]
fn a_range_follows_its_lines() {
    use TrameCommand as C;
    let row = Pos::<Row>::new;
    let above = rect(0, 0, 0, 0);
    for (what, selection, command, after) in [
        ("above", above, C::InsertRowAbove, Some(rect(2, 1, 4, 1))),
        (
            "inside",
            rect(2, 0, 2, 0),
            C::InsertRowAbove,
            Some(rect(1, 1, 4, 1)),
        ),
        ("a column", above, C::InsertColLeft, Some(rect(1, 2, 3, 2))),
        (
            "its first row gone",
            rect(1, 0, 1, 0),
            C::DeleteSelectedRows,
            Some(rect(1, 1, 2, 1)),
        ),
        (
            "its last row gone",
            rect(3, 0, 4, 0),
            C::DeleteSelectedRows,
            Some(rect(1, 1, 2, 1)),
        ),
        (
            "every row gone",
            rect(1, 0, 3, 0),
            C::DeleteSelectedRows,
            None,
        ),
        (
            "a sort",
            rect(0, 0, 5, 2),
            C::SortSelectionDesc,
            Some(rect(1, 1, 3, 1)),
        ),
        (
            "a row moved past it",
            above,
            C::MoveRow {
                from: row(5),
                to: row(0),
            },
            Some(rect(2, 1, 4, 1)),
        ),
        (
            "a row moved in",
            above,
            C::MoveRow {
                from: row(5),
                to: row(2),
            },
            Some(rect(1, 1, 4, 1)),
        ),
    ] {
        let (mut ana, _bob) = closed_to_bob();
        select(&mut ana, selection);
        let mut reader = session(BOB);
        join(&mut ana, &mut reader);
        let outcome = ana.handle_command(command);
        assert_eq!(ranges(&ana), Vec::from_iter(after), "{what}");
        reader.apply_remote(&outcome.update.expect("a delta"));
        assert_eq!(ranges(&reader), Vec::from_iter(after), "{what}, to a peer");
        ana.handle_command(TrameCommand::Undo);
        assert_eq!(ranges(&ana), [rect(1, 1, 3, 1)], "{what}, undone");
    }
}

/// `TRAME-FEAT-103`: a protection over whole columns covers the grid whatever
/// rows go, and one past the used range moves with the lines before it.
#[test]
fn a_range_over_whole_columns_stays_whole() {
    let mut ana = session(ANA);
    for row in 0..4 {
        ana.enter_text(Pos::new(row), Pos::new(0), "a".to_owned());
    }
    let columns = CellRect::spanning(at(0, 1), CellPos::new(crate::LAST_ROW, Pos::new(2)));
    protect(&mut ana, columns, &[]);
    protect(&mut ana, rect(10, 0, 20, 0), &[]);
    select(&mut ana, rect(0, 0, 1, 0));
    ana.handle_command(TrameCommand::DeleteSelectedRows);
    assert_eq!(ranges(&ana), [columns, rect(8, 0, 18, 0)]);
}

/// `TRAME-FEAT-107`: a row a peer inserts while the author protects a range
/// moves the range on both, and two protections made at once both stay.
#[test]
fn a_protection_and_a_peer_edit_at_once_converge() {
    let (mut ana, mut bob) = closed_to_bob();
    select(&mut bob, rect(0, 0, 0, 0));
    let inserted = bob.handle_command(TrameCommand::InsertRowAbove);
    let by_bob = protect(&mut bob, rect(6, 0, 6, 0), &[]);
    let by_ana = protect(&mut ana, rect(5, 0, 5, 0), &[]);
    for outcome in [inserted, by_bob] {
        ana.apply_remote(&outcome.update.expect("a delta"));
    }
    bob.apply_remote(&by_ana.update.expect("a delta"));
    assert_eq!(ana.protections(), bob.protections());
    assert_eq!(
        ranges(&ana)
            .iter()
            .filter(|r| **r == rect(6, 0, 6, 0))
            .count(),
        2
    );
    assert!(ranges(&ana).contains(&rect(2, 1, 4, 1)));
}

/// `TRAME-FEAT-022`, `TRAME-FEAT-050`: a write a modified client makes under
/// a protection lands, and the others are told who wrote. A write of an owner
/// tells nothing.
#[test]
fn a_peer_write_under_a_protection_lands_and_warns() {
    for (who, warns) in [(BOB, true), (OWNER, false)] {
        let (mut ana, _) = closed_to_bob();
        let mut peer = session(who);
        join(&mut ana, &mut peer);
        // The peer's own gate is off, as in a modified client.
        drop(peer.set_own_role(Role::Owner));
        let outcome = peer.enter_text(Pos::new(1), Pos::new(1), "forced".to_owned());
        let events = ana.apply_remote(&outcome.update.expect("a delta"));
        assert_eq!(text(&ana, 1, 1), "forced");
        let told: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                TrameEvent::ProtectionViolationWarning {
                    range,
                    from_user_id,
                    ..
                } => Some((*range, *from_user_id)),
                _ => None,
            })
            .collect();
        let expected = warns.then_some((rect(1, 1, 3, 1), user(who)));
        assert_eq!(told, Vec::from_iter(expected), "{who}");
    }
}

/// The panel lists each protection with what it lets the reader do, and again
/// once the role of the reader changes.
#[test]
fn the_panel_lists_what_each_protection_allows() {
    let hold = |events: &[TrameEvent]| {
        events.iter().find_map(|e| match e {
            TrameEvent::DataRules { protections, .. } => Some(
                protections
                    .entries
                    .iter()
                    .map(|p| p.hold)
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
    };
    let mut ana = session(ANA);
    let added = protect(&mut ana, rect(0, 0, 0, 0), &[BOB]);
    assert_eq!(hold(&added.display), Some(vec![ProtectionHold::Edits]));
    let mut bob = session(BOB);
    let events = bob.apply_remote_snapshot(&ana.export_snapshot());
    assert_eq!(hold(&events), Some(vec![ProtectionHold::Writes]));
    let promoted = bob.set_own_role(Role::Owner);
    assert_eq!(hold(&promoted), Some(vec![ProtectionHold::Edits]));
}

/// `TRAME-471`: a press of the duplicate rows, or of a split, that would write
/// a closed cell writes nothing, and names the range.
#[test]
fn a_tidy_press_over_a_closed_range_writes_nothing() {
    use crate::message::{Separator, TidyAsk};
    let (mut ana, mut bob) = closed_to_bob();
    for (row, col, text) in [(4, 0, "same"), (5, 0, "same"), (1, 0, "a,b")] {
        ana.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(col), text.to_owned());
    }
    join(&mut ana, &mut bob);
    let rows = |range| TidyAsk::Duplicates {
        range: Some(range),
        header: HeaderRow::Absent,
        left_out: vec![],
    };
    let split = TidyAsk::Split {
        range: Some(rect(1, 0, 1, 0)),
        separator: Some(Separator::Comma),
    };
    // Closed cells above the first row that goes stay where they are.
    let cases = [
        (split, vec![rect(1, 1, 3, 1)]),
        (rows(rect(1, 0, 5, 0)), vec![]),
    ];
    for (ask, refused) in cases {
        let answer = bob.handle_command(TrameCommand::TryTidy(ask));
        let seen = answer.display.into_iter().find_map(|event| match event {
            TrameEvent::Tidy(view) => view,
            _ => None,
        });
        let seen = seen.expect("the tool answers");
        let outcome = bob.handle_command(TrameCommand::Tidy { seen });
        let ranges: Vec<_> = refusals(&outcome).into_iter().map(|(r, _)| r).collect();
        assert_eq!(ranges, refused);
        assert_eq!(outcome.update.is_none(), !refused.is_empty());
    }
    assert_eq!(text(&bob, 1, 0), "a,b");
}

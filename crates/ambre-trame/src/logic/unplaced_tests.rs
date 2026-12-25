// ambre-trame/src/logic/unplaced_tests.rs
// ============================================================================
// A formula under a line another peer removed (`TRAME-382`).
//
// Such a formula places on no cell. A structural edit keeps its references to
// the lines the sheet lacks, so the undo of the delete shows it as it was. A
// formula on a cell still freezes them (`TRAME-277`).
// ============================================================================

use ambre_core::index::Pos;
use proptest::prelude::*;

use super::TrameState;
use super::remote_tests::unplaced;
use super::structural::StructuralPath;
use super::structural_tests::{Step, commands, same_values, seeded, step, stored, write};
use crate::{CellPos, Col, Row, TrameCommand};
use loro::LoroValue;

/// Documents that receive each other's deltas in one order, as the relay
/// gives them.
pub(super) struct Room {
    pub(super) members: Vec<TrameState>,
    /// Each delta, with the member that wrote it.
    log: Vec<(usize, ambre_core::Payload<ambre_core::DeltaBytes>)>,
    /// How much of the log each member has read.
    read: Vec<usize>,
}

impl Room {
    /// `n` members over the document of `first`, which keeps its history.
    pub(super) fn of(first: TrameState, n: usize) -> Self {
        let shared = first.export_snapshot();
        let mut members = vec![first];
        for peer in 1..n {
            members.push(opened(100 + peer as u64, &shared));
        }
        Self {
            read: vec![0; n],
            members,
            log: Vec::new(),
        }
    }

    pub(super) fn act(&mut self, who: usize, command: TrameCommand) {
        if let Some(delta) = self.members[who].handle_command(command).update {
            self.log.push((who, delta));
        }
    }

    /// `who` reads the next `n` deltas of the log.
    fn receive(&mut self, who: usize, n: usize) {
        let to = self.log.len().min(self.read[who] + n);
        for (from, delta) in &self.log[self.read[who]..to] {
            if *from != who {
                self.members[who].apply_remote(delta);
            }
        }
        self.read[who] = to;
    }

    pub(super) fn sync(&mut self) {
        for who in 0..self.members.len() {
            self.receive(who, usize::MAX - self.read[who]);
        }
    }

    /// One command, and every member reads it.
    pub(super) fn act_then_sync(&mut self, who: usize, command: TrameCommand) {
        self.act(who, command);
        self.sync();
    }
}

pub(super) fn opened(
    peer: u64,
    snapshot: &ambre_core::Payload<ambre_core::SnapshotBytes>,
) -> TrameState {
    let mut st = TrameState::with_peer(ambre_core::PeerId::new(peer));
    st.import_snapshot(snapshot)
        .expect("a snapshot this build wrote reads back");
    st
}

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

fn delete_row(at: u32) -> TrameCommand {
    TrameCommand::DeleteRow {
        at: Pos::<Row>::new(at),
    }
}

/// What the first `rows` cells of column B show.
fn column_b(st: &TrameState, rows: u32) -> Vec<String> {
    (0..rows).map(|row| st.cell_text(at(row, 1))).collect()
}

/// One pastes four rows and undoes it. Another deletes the last of them, and
/// the first pastes again: its formula there sits under the removed row.
fn pasted_under_a_removed_row(members: usize) -> Room {
    let mut first = seeded(StructuralPath::Carry);
    first.handle_command(TrameCommand::Undo);
    let mut room = Room::of(first, members);
    room.act_then_sync(1, delete_row(3));
    room.act_then_sync(0, TrameCommand::Redo);
    assert_eq!(
        unplaced(&room.members[0]).len(),
        1,
        "the formula has no cell"
    );
    room
}

/// The short form: two people, and no block delete before it. The first
/// deletes another row, by either delete, and the second undoes its own.
#[test]
fn a_formula_under_a_removed_row_comes_back_with_its_references() {
    let one_line = vec![delete_row(0)];
    let block = commands(&Step::DeleteRows { from: 0, to: 0 });
    for delete in [one_line, block] {
        let mut room = pasted_under_a_removed_row(2);
        for command in delete {
            room.act_then_sync(0, command);
        }
        room.act_then_sync(1, TrameCommand::Undo);
        for member in &room.members {
            assert_eq!(column_b(member, 3), ["4", "6", "8"]);
        }
    }
}

/// A snapshot taken between the delete and its undo holds the references. The
/// one who opens it may edit the lines, and reads the row once it is back.
#[test]
fn a_snapshot_between_a_delete_and_its_undo_keeps_the_references() {
    let mut room = pasted_under_a_removed_row(2);
    let between = room.members[0].export_snapshot();
    let mut late = opened(900, &between);
    assert_eq!(unplaced(&late), unplaced(&room.members[0]));
    let edit = late
        .handle_command(delete_row(0))
        .update
        .expect("the delete writes");
    // A second compaction, by the one who opened the first.
    let mut later = opened(901, &late.export_snapshot());
    for member in &mut room.members {
        member.apply_remote(&edit);
    }
    let undo = room.members[1]
        .handle_command(TrameCommand::Undo)
        .update
        .expect("the undo writes");
    for reader in [&mut room.members[0], &mut late, &mut later] {
        reader.apply_remote(&undo);
    }
    for reader in [&room.members[0], &room.members[1], &late, &later] {
        assert_eq!(column_b(reader, 3), ["4", "6", "8"]);
    }
}

/// The state where a formula is back and a row it names is not. The formula is
/// `=A1+A4` in `C4`, and row 1 is removed, so it sits in `C3`.
fn back_without_its_other_row() -> Room {
    let mut first = seeded(StructuralPath::Carry);
    first.handle_command(write(3, 2, "=A1+A4"));
    first.handle_command(TrameCommand::Undo);
    let mut room = Room::of(first, 2);
    room.act_then_sync(1, delete_row(3));
    room.act_then_sync(0, TrameCommand::Redo);
    room.act_then_sync(0, delete_row(0));
    room.act_then_sync(1, TrameCommand::Undo);
    room
}

/// The formula is back on its cell, and a row it names is still gone. It reads
/// `#REF!`, in the bar too, and the next edit of the lines freezes it. So no
/// formula on a cell names a removed line for long.
#[test]
fn a_formula_back_on_its_cell_freezes_at_the_next_edit() {
    let mut room = back_without_its_other_row();
    for member in &room.members {
        assert_eq!(member.cell_text(at(2, 2)), "#REF!");
        assert_eq!(member.cell_source(at(2, 2)).as_str(), "=#REF!+A3");
        let text = member.cell_raw(at(2, 2));
        assert!(!text.as_str().contains("#REF!"), "not frozen yet: {text:?}");
    }
    room.act_then_sync(
        1,
        TrameCommand::InsertRow {
            at: Pos::<Row>::new(0),
        },
    );
    for member in &room.members {
        let text = member.cell_raw(at(3, 2));
        assert!(text.as_str().starts_with("=#REF!+{"), "{text:?}");
    }
}

/// A copy in that state carries `#REF!`, and no name of a line.
#[test]
fn a_copy_of_a_formula_that_names_a_removed_row_carries_ref() {
    let mut room = back_without_its_other_row();
    let st = &mut room.members[0];
    st.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(2),
        col: Pos::<Col>::new(2),
        corner_row: Pos::<Row>::new(2),
        corner_col: Pos::<Col>::new(2),
        extra: Vec::new(),
        kind: crate::SelectionKind::Cells,
    });
    let out = st.handle_command(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST));
    let Some(crate::TrameEvent::Clipboard(_, payload)) = out.display.into_iter().next() else {
        panic!("a copy answers its payload");
    };
    let raw: Vec<&str> = payload.cells.iter().map(|c| c.raw.as_str()).collect();
    assert_eq!(raw, ["=#REF!+A3"]);
}

/// An export in that state writes `#REF!`, to Excel and to OpenDocument.
#[test]
fn an_export_of_a_formula_that_names_a_removed_row_writes_ref() {
    let mut room = back_without_its_other_row();
    let st = &mut room.members[0];
    super::xlsx_tests::formula_leaves_as(st, "C3", "#REF!+A3");
}

/// A formula an older build froze under a removed row stays frozen.
#[test]
fn a_formula_frozen_before_stays_frozen() {
    let mut room = pasted_under_a_removed_row(2);
    let st = &room.members[0];
    let [key] = &unplaced(st)[..] else {
        panic!("one formula has no cell");
    };
    let key = key
        .split_once(':')
        .expect("a sheet, then a key")
        .1
        .to_owned();
    let cells = super::SheetContainer::of(super::SheetRoot::Cells, &st.active_sheet);
    st.doc
        .get_map(cells.as_str())
        .insert(&key, "=#REF!*2")
        .expect("the write lands");
    st.doc.commit();
    let mut late = opened(900, &st.export_snapshot());
    late.handle_command(delete_row(0));
    let undo = room.members[1]
        .handle_command(TrameCommand::Undo)
        .update
        .expect("the undo writes");
    late.apply_remote(&undo);
    assert_eq!(column_b(&late, 3), ["4", "6", "#REF!"]);
}

/// A row three people reach at once shows once (`TRAME-303`). One sorts, one
/// deletes the row alone and undoes it, and one deletes a block over it and
/// undoes that. The list then holds the row twice under one element.
#[test]
fn a_row_moved_and_put_back_shows_once_when_its_block_returns() {
    let mut room = Room::of(seeded(StructuralPath::Carry), 3);
    for command in commands(&Step::Sort {
        order: crate::message::SortOrder::Descending,
    }) {
        room.act(1, command);
    }
    for command in commands(&Step::DeleteRows { from: 0, to: 2 }) {
        room.act(2, command);
    }
    room.act(0, delete_row(1));
    room.act(0, TrameCommand::Undo);
    room.sync();
    room.act_then_sync(2, TrameCommand::Undo);
    for member in &room.members {
        let shown: Vec<String> = (0..5).map(|row| member.cell_text(at(row, 0))).collect();
        assert_eq!(shown, ["4", "3", "2", "1", ""]);
        assert_eq!(
            member.index,
            member.axes().index(),
            "the layout is the lists'"
        );
    }
}

/// Two people add one row at once (`TRAME-303`). The first writes a value in it
/// and hides it, and the row stays through the element of the second. The value
/// under the hidden element leaves every screen, and every total.
#[test]
fn a_value_hidden_in_a_shared_new_row_leaves_every_total() {
    let mut room = Room::of(seeded(StructuralPath::Carry), 2);
    room.act(0, write(4, 2, "5"));
    for command in commands(&Step::DeleteRows { from: 4, to: 4 }) {
        room.act(0, command);
    }
    room.act(1, write(4, 3, "7"));
    room.act(1, write(0, 3, "=SUM(C1:C9)"));
    room.sync();
    let fresh = opened(900, &room.members[0].export_snapshot());
    for member in room.members.iter().chain([&fresh]) {
        assert_eq!(member.cell_text(at(4, 3)), "7", "the row stays");
        assert_eq!(member.cell_text(at(4, 2)), "", "the value is hidden");
        assert_eq!(member.cell_text(at(0, 3)), "0", "and counts nowhere");
    }
}

/// How many `#REF!` each formula that places on no cell holds, by its key.
fn broken_unplaced(st: &TrameState) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (sheet, keys) in &st.unplaced {
        let cells = super::SheetContainer::of(super::SheetRoot::Cells, sheet);
        let map = st.doc.get_map(cells.as_str());
        for key in keys {
            if let Some(LoroValue::String(text)) = map.get(key.as_str()).map(|v| v.get_deep_value())
            {
                found.push((key.as_str().to_owned(), text.matches("#REF!").count()));
            }
        }
    }
    found.sort();
    found
}

/// One step of a room: a member acts, reads a part of the log, or all do.
#[derive(Debug, Clone)]
enum Act {
    Edit { who: usize, step: Step },
    Receive { who: usize, n: usize },
    Sync,
}

/// Whether `step` opens a gap this module does not hold. A write into a cell a
/// merge covers reads apart on its author's screen. A loop through another
/// sheet, once cleared, stays on the screen of one who received it. Both last
/// until the engine reseeds, and neither concerns a removed line.
fn reads_apart(step: &Step) -> bool {
    match step {
        Step::Merge { .. } => true,
        Step::Write { text, .. } => text.contains("Sheet2"),
        _ => false,
    }
}

fn acts(members: usize) -> impl Strategy<Value = Vec<Act>> {
    let edit = prop_oneof![
        3 => step().prop_filter("a gap of the engine", |step| !reads_apart(step)),
        3 => Just(Step::Undo),
        2 => Just(Step::Redo),
        2 => (0u32..6).prop_map(|at| Step::DeleteRow { at }),
    ];
    let act = prop_oneof![
        6 => (0..members, edit).prop_map(|(who, step)| Act::Edit { who, step }),
        2 => (0..members, 1usize..4).prop_map(|(who, n)| Act::Receive { who, n }),
        2 => Just(Act::Sync),
    ];
    proptest::collection::vec(act, 1..16)
}

/// Every member reads the same once it has read the log, and the same as one
/// who opens the document then. No edit of the lines breaks a reference of a
/// formula that places on no cell.
fn converge(members: usize, program: &[Act]) -> Result<(), TestCaseError> {
    let mut room = Room::of(seeded(StructuralPath::Carry), members);
    for act in program.iter().chain([&Act::Sync]) {
        match act {
            Act::Edit { who, step } => {
                for command in commands(step) {
                    let writes = matches!(command, TrameCommand::Undo | TrameCommand::Redo);
                    let before = broken_unplaced(&room.members[*who]);
                    room.act(*who, command);
                    let after = broken_unplaced(&room.members[*who]);
                    for (key, n) in &after {
                        let was = before.iter().find(|(k, _)| k == key);
                        prop_assert!(
                            writes || was.is_none_or(|(_, was)| n <= was),
                            "{:?} breaks a reference of {}",
                            step,
                            key
                        );
                    }
                }
            }
            Act::Receive { who, n } => room.receive(*who, *n),
            Act::Sync => {
                room.sync();
                let fresh = opened(900, &room.members[0].export_snapshot());
                for member in &room.members {
                    prop_assert_eq!(stored(member), stored(&fresh), "the text differs");
                    prop_assert_eq!(unplaced(member), unplaced(&fresh), "the set differs");
                    let same = same_values(member, &fresh);
                    prop_assert!(same.is_ok(), "a value differs: {:?}", same);
                }
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn two_peers_read_the_same_over_removed_lines(program in acts(2)) {
        converge(2, &program)?;
    }

    #[test]
    fn three_peers_read_the_same_over_removed_lines(program in acts(3)) {
        converge(3, &program)?;
    }
}

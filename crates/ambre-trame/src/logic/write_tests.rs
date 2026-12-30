// ambre-trame/src/logic/write_tests.rs
// ============================================================================
// A local write, read by its author as a reopen reads it.
//
// A value under a merge counts nowhere (`TRAME-020`), and a loop leaves no
// error once it is cleared (`TRAME-281`). Every member of a room reads the
// same, and the same as one who opens the document then.
// ============================================================================

use super::structural::StructuralPath;
use super::structural_tests::{Step, at, commands, same_values, seeded, write};
use super::test_support::sheet;
use super::unplaced_tests::{Room, opened};
use crate::message::{ClipboardCell, ClipboardPayload, TrameEvent};
use crate::{CellRect, TrameCommand};
use ambre_core::index::{Len, Pos};

/// Every member reads the values one who opens the document reads.
fn all_read_as_reopened(room: &Room, step: &str) {
    let fresh = opened(900, &room.members[0].export_snapshot());
    for (who, member) in room.members.iter().enumerate() {
        assert_eq!(same_values(member, &fresh), Ok(()), "{step}: member {who}");
    }
}

/// Two members, a merge over C2:D3, and a total over D1:D4 in A5.
fn merged_room() -> Room {
    let mut room = Room::of(seeded(StructuralPath::Carry), 2);
    for command in commands(&Step::Merge { row: 1, col: 2 }) {
        room.act_then_sync(0, command);
    }
    room.act_then_sync(0, write(4, 0, "=SUM(D1:D4)"));
    room
}

/// A paste of three cells `5` down column D, from row 1.
fn pasted() -> TrameCommand {
    let cells = (0..3)
        .map(|row| ClipboardCell {
            dr: Len::new(row),
            dc: Len::ZERO,
            raw: "5".to_owned(),
            ..ClipboardCell::default()
        })
        .collect();
    TrameCommand::PasteRange {
        target_row: Pos::ZERO,
        target_col: Pos::new(3),
        payload: ClipboardPayload {
            origin: crate::message::PayloadOrigin::Sheet,
            src_row: Pos::ZERO,
            src_col: Pos::ZERO,
            rows: Len::new(3),
            cols: Len::new(1),
            cells,
            blanks: Vec::new(),
        },
    }
}

/// One cell, a batch, a paste and a fill into a merge. The total of the author
/// counts what the others count. An unmerge then counts the value for all.
#[test]
fn a_value_written_under_a_merge_counts_for_nobody() {
    let batch = TrameCommand::SetCellsBatch {
        cells: (0..3).map(|row| (at(row, 3), "5".to_owned())).collect(),
    };
    let fill = TrameCommand::FillRange {
        sheet_id: super::default_sheet(),
        src: CellRect::spanning(at(0, 3), at(0, 3)),
        dest: CellRect::spanning(at(0, 3), at(2, 3)),
        mode: crate::message::FillMode::Auto,
    };
    for (name, command, total, freed) in [
        ("write", write(1, 3, "5"), "0", "5"),
        ("batch", batch, "5", "15"),
        ("paste", pasted(), "5", "15"),
        ("fill", fill, "5", "15"),
    ] {
        let mut room = merged_room();
        if name == "fill" {
            room.act_then_sync(0, write(0, 3, "5"));
        }
        room.act_then_sync(0, command);
        for member in &room.members {
            assert_eq!(member.cell_text(at(4, 0)), total, "{name}");
        }
        all_read_as_reopened(&room, name);
        for command in commands(&Step::Unmerge { row: 1, col: 2 }) {
            room.act_then_sync(1, command);
        }
        for member in &room.members {
            assert_eq!(member.cell_text(at(4, 0)), freed, "{name}, then freed");
        }
    }
}

/// The author hears of the value the merge hides, once, as the others do.
#[test]
fn a_write_under_a_merge_tells_its_author_once() {
    let mut room = merged_room();
    let told = |events: Vec<TrameEvent>| {
        events
            .iter()
            .filter(|event| matches!(event, TrameEvent::MergeConflictDetected { .. }))
            .count()
    };
    let author = &mut room.members[0];
    assert_eq!(told(author.handle_command(write(1, 3, "5")).display), 1);
    assert_eq!(told(author.handle_command(write(1, 3, "6")).display), 0);
    assert_eq!(told(author.handle_command(write(0, 0, "7")).display), 0);
}

/// A loop one member closes, another clears (`TRAME-383`). No cell keeps the
/// error, whether the loop crosses a sheet or not, and whichever cell is cleared.
#[test]
fn a_loop_its_reader_clears_leaves_no_error() {
    for (name, close, clear) in [
        (
            "another sheet",
            write(1, 0, "=Sheet2!A1+1"),
            write(1, 0, "0"),
        ),
        ("emptied", write(1, 0, "=Sheet2!A1+1"), write(1, 0, "")),
        ("one sheet", write(1, 0, "=B2+1"), write(1, 0, "0")),
        ("its other cell", write(1, 0, "=B2+1"), write(1, 1, "0")),
        ("a new formula", write(1, 0, "=B2+1"), write(1, 0, "=A1")),
        ("an escape", write(1, 0, "=IFERROR(B2,7)"), write(1, 1, "0")),
    ] {
        let mut room = Room::of(seeded(StructuralPath::Carry), 2);
        room.act_then_sync(1, close);
        all_read_as_reopened(&room, &format!("{name}, closed"));
        room.act_then_sync(0, write(3, 0, "9"));
        all_read_as_reopened(&room, &format!("{name}, a value elsewhere"));
        room.act_then_sync(0, clear);
        all_read_as_reopened(&room, &format!("{name}, cleared"));
    }
}

/// An error another sheet reads goes with its cause. So it does through a
/// rename and a delete of the sheet that held it.
#[test]
fn an_error_cleared_through_another_sheet_leaves_every_reader() {
    let second = |room: &Room| {
        room.members[0]
            .sheet_name_to_id(&sheet("Sheet2"))
            .expect("the seed holds the sheet")
    };
    for text in ["=1/0", "=NOPE()", "=(", "=Sheet2!A1+1"] {
        let mut room = Room::of(seeded(StructuralPath::Carry), 2);
        room.act_then_sync(1, write(1, 0, text));
        room.act_then_sync(0, write(1, 0, "3"));
        all_read_as_reopened(&room, text);

        let mut room = Room::of(seeded(StructuralPath::Carry), 2);
        let id = second(&room);
        room.act_then_sync(1, write(1, 0, text));
        room.act_then_sync(
            0,
            TrameCommand::RenameSheet {
                sheet_id: id,
                name: sheet("Other"),
            },
        );
        all_read_as_reopened(&room, &format!("{text}, renamed"));
        room.act_then_sync(0, write(1, 0, "3"));
        all_read_as_reopened(&room, &format!("{text}, renamed and cleared"));

        let mut room = Room::of(seeded(StructuralPath::Carry), 2);
        let id = second(&room);
        room.act_then_sync(1, write(1, 0, text));
        room.act_then_sync(0, TrameCommand::DeleteSheet { sheet_id: id });
        all_read_as_reopened(&room, &format!("{text}, sheet deleted"));
        room.act_then_sync(0, write(1, 0, "3"));
        all_read_as_reopened(&room, &format!("{text}, sheet deleted and cleared"));
    }
}

/// Each cell of a loop shows `#CIRCULAR!`, one that hides the error included,
/// whichever tab the reader has in view. A cell outside the loop may turn the
/// error into a value (`TRAME-281`).
#[test]
fn a_loop_reads_the_same_from_each_tab() {
    let mut room = Room::of(seeded(StructuralPath::Carry), 2);
    // `Sheet2!A1` reads `Sheet1!A2`.
    room.act_then_sync(0, write(1, 0, "=IFERROR(Sheet2!A1,7)"));
    room.act_then_sync(0, write(2, 0, "=IFERROR(A2,8)"));
    for second in [true, false] {
        for command in commands(&Step::Tab { second }) {
            room.act_then_sync(1, command);
        }
        all_read_as_reopened(&room, &format!("the second tab in view: {second}"));
        // The author keeps the first tab.
        let author = &room.members[0];
        assert_eq!(author.cell_text(at(1, 0)), "#CIRCULAR!");
        assert_eq!(author.cell_text(at(2, 0)), "8");
    }
}

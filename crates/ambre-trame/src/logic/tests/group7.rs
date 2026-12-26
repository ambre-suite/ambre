// ambre-trame/src/logic/tests/group7.rs
// TrameState unit tests (group 7/7). Helpers via `use super::*`;
// logic-module items are reached with `super::super::` paths.

use super::*;
use crate::CellRect;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};

/// The cell at `row`, `col`.
fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

const COL_1: Pos<Col> = Pos::<Col>::new(1);

/// The user's real scenario: type 6 columns x 10 rows (A1:F10), then export.
/// The output must be exactly 6 columns wide, no trailing empties.
#[test]
fn csv_export_typed_6x10_has_no_trailing_columns() {
    let mut state = TrameState::new();
    for row in 0..10u32 {
        for col in 0..6u32 {
            state.handle_command(TrameCommand::SetCellText {
                row: Pos::<Row>::new(row),
                col: Pos::<Col>::new(col),
                text: (14 + col).to_string(),
            });
        }
    }
    let out = state.convert(TrameCommand::export(crate::message::TrameExport::Csv {
        sheet_id: None,
        delimiter: None,
        range: None,
    }));
    let text = String::from_utf8(export_bytes(&out)).unwrap();
    for line in text.lines() {
        assert_eq!(
            line, "14,15,16,17,18,19",
            "line had trailing empties: {line:?}"
        );
    }
}

/// Export emits formula results, not the formula source.
#[test]
fn csv_export_evaluates_formulas() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "2".to_owned(),
    });
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(1),
        text: "=A1*3".to_owned(),
    });
    let out = state.convert(TrameCommand::export(crate::message::TrameExport::Csv {
        sheet_id: Some(Id::<Sheet>::from_text("s0".to_owned())),
        delimiter: None,
        range: None,
    }));
    let bytes = export_bytes(&out);
    assert_eq!(String::from_utf8(bytes).unwrap(), "2,6\n");
}

/// Repro: a brand-new document where the author types a value, then autofills a
/// numeric series down. A peer that re-opens the document hydrates from the
/// replayed incremental `SendUpdate` deltas, not a full snapshot. That replay is
/// what "going back to the home page and reopening" does on the wire. The
/// reopened peer must see the full filled series, not just the seed cell.
#[test]
fn autofill_series_survives_incremental_delta_replay() {
    use crate::message::FillMode;

    let mut author = TrameState::new();

    // A1 = 1 (the seed).
    let u1 = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "1".to_owned(),
        })
        .update
        .expect("seed write produces a delta");

    // Autofill A1 down to A4: Auto mode on a single number -> 1,2,3,4.
    let u2 = author
        .handle_command(TrameCommand::FillRange {
            sheet_id: Id::<Sheet>::from_text("s0".to_owned()),
            src: crate::CellRect::spanning(
                crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
                crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
            ),
            dest: crate::CellRect::spanning(
                crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
                crate::CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(0)),
            ),
            mode: FillMode::Inverted,
        })
        .update
        .expect("fill produces a delta");

    // Author sees the full series locally.
    assert_eq!(read_cell(&mut author, 0, 0), "1");
    assert_eq!(read_cell(&mut author, 1, 0), "2");
    assert_eq!(read_cell(&mut author, 2, 0), "3");
    assert_eq!(read_cell(&mut author, 3, 0), "4");

    // Reopen: a fresh peer replays the broadcast deltas in order.
    let mut reopened = TrameState::new();
    reopened.apply_remote(&u1);
    reopened.apply_remote(&u2);

    assert_eq!(read_cell(&mut reopened, 0, 0), "1", "seed survives reopen");
    assert_eq!(read_cell(&mut reopened, 1, 0), "2", "A2 survives reopen");
    assert_eq!(read_cell(&mut reopened, 2, 0), "3", "A3 survives reopen");
    assert_eq!(read_cell(&mut reopened, 3, 0), "4", "A4 survives reopen");
}

/// Generalized guard against the autofill-class bug: any batched command that
/// formats cells must broadcast a self-contained incremental delta. The
/// convergence proptest exchanges full snapshots, so it cannot catch an
/// incremental delta that drops ops. That is the failure mode where a per-cell
/// helper flushed mid-batch and dropped the delta. Here a single author formats
/// a 3x3 selection whose rows/columns are NOT yet materialized, forcing
/// `persist_format` to scaffold lines mid-loop. A fresh peer then replays only
/// the broadcast delta. Every formatted cell must survive the reopen.
#[test]
fn batched_formatting_broadcasts_complete_delta() {
    let mut author = TrameState::new();

    // Select A1:C3 on an empty sheet: nothing is materialized yet, so the bold
    // pass must create rows 0..2 and columns 0..2 as it goes.
    author.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(2),
        corner_col: Pos::<Col>::new(2),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    let delta = author
        .handle_command(TrameCommand::SetCellStyle {
            patch: bold_patch(),
        })
        .update
        .expect("formatting a selection produces a delta");

    // Reopen: a fresh peer replays only the broadcast delta.
    let mut reopened = TrameState::new();
    reopened.apply_remote(&delta);

    for row in 0..=2 {
        for col in 0..=2 {
            assert_eq!(
                read_display(&mut reopened, row, col).bold,
                ambre_core::Weight::Bold,
                "bold on ({row},{col}) must survive an incremental reopen"
            );
        }
    }
}

/// Repro: edits made AFTER a reopen must broadcast a causally self-contained
/// delta. A reopened session starts from a fresh `LoroDoc` (new random PeerID)
/// whose constructor mints local genesis ops, THEN imports the document history.
/// If the export cursor is advanced past those never-broadcast local ops, a
/// later edit's delta depends on them. That is a dangling causal dependency a
/// third peer, the next reopen, cannot apply, so the edit silently vanishes.
/// `TRAME-231`: a reader that has sent nothing holds exactly its author's
/// history. Its scaffolding is the author's, so a later change finds no
/// concurrent operation to import against.
#[test]
fn a_reader_that_sent_nothing_holds_no_history_of_its_own() {
    let mut author = TrameState::new();
    author.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "1".to_owned(),
    });
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&author.export_snapshot())
        .expect("the snapshot imports");
    assert_eq!(
        reader.doc.oplog_vv(),
        author.doc.oplog_vv(),
        "the scaffolding is shared"
    );
    let delta = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(1),
            col: Pos::<Col>::new(0),
            text: "2".to_owned(),
        })
        .update
        .expect("a write produces a delta");
    reader.apply_remote(&delta);
    assert_eq!(reader.doc.oplog_vv(), author.doc.oplog_vv());
    assert_eq!(read_cell(&mut reader, 1, 0), "2");
}

#[test]
fn edit_after_reopen_broadcasts_causally_complete_delta() {
    // Original author creates the doc and writes A1.
    let mut author = TrameState::new();
    let u_a1 = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "1".to_owned(),
        })
        .update
        .expect("A1 write produces a delta");

    // Reopen #1: fresh peer hydrates from the broadcast history, then writes A2.
    let mut reopened = TrameState::new();
    reopened.apply_remote(&u_a1);
    let u_a2 = reopened
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(1),
            col: Pos::<Col>::new(0),
            text: "1".to_owned(),
        })
        .update
        .expect("A2 write produces a delta");

    // Reopen #2: another fresh peer replays the full broadcast history.
    let mut reopened2 = TrameState::new();
    reopened2.apply_remote(&u_a1);
    reopened2.apply_remote(&u_a2);

    assert_eq!(
        read_cell(&mut reopened2, 0, 0),
        "1",
        "A1 survives reopen #2"
    );
    assert_eq!(
        read_cell(&mut reopened2, 1, 0),
        "1",
        "A2 survives reopen #2"
    );
}

/// A server history replay applied as a batch repaints once. `apply_remote_batch`
/// merges every delta, then emits a single `DataReset` rather than one per delta,
/// while reconstructing the full grid. This is the fix for the reopen flicker
/// where a cell present only in the last delta flashed in across N intermediate
/// renders.
#[test]
fn apply_remote_batch_repaints_once_over_the_cells_it_changed() {
    let mut author = TrameState::new();
    let u1 = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "1".to_owned(),
        })
        .update
        .expect("A1 delta");
    let u2 = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(1),
            col: Pos::<Col>::new(0),
            text: "2".to_owned(),
        })
        .update
        .expect("A2 delta");

    let mut reopened = TrameState::new();
    let events = reopened.apply_remote_batch(&[u1, u2]);

    let repaints: Vec<&TrameEvent> = events
        .iter()
        .filter(|e| matches!(e, TrameEvent::DataReset | TrameEvent::CellsChanged { .. }))
        .collect();
    assert_eq!(repaints.len(), 1, "the whole replay repaints exactly once");
    let TrameEvent::CellsChanged { range, .. } = repaints[0] else {
        panic!("a carried batch repaints what it changed, not the whole window: {repaints:?}");
    };
    for row in [0, 1] {
        assert!(
            range.contains(at(row, 0)),
            "the range names A{}: {range:?}",
            row + 1
        );
    }
    assert!(
        !range.contains(at(0, 1)),
        "and no cell beside them: {range:?}"
    );

    assert_eq!(read_cell(&mut reopened, 0, 0), "1");
    assert_eq!(read_cell(&mut reopened, 1, 0), "2");
}

/// A batch the engine reseeds for repaints once, over the whole window
/// (`TRAME-167`): a rename reaches every qualifier.
#[test]
fn a_remote_batch_that_reseeds_repaints_the_whole_window_once() {
    let mut author = TrameState::new();
    author.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "1".to_owned(),
    });
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&author.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    let rename = author
        .handle_command(TrameCommand::RenameSheet {
            sheet_id: default_sheet(),
            name: crate::logic::test_support::sheet("Data"),
        })
        .update
        .expect("a rename sends a delta");
    let events = reader.apply_remote_batch(&[rename]);
    let repaints: Vec<&TrameEvent> = events
        .iter()
        .filter(|e| matches!(e, TrameEvent::DataReset | TrameEvent::CellsChanged { .. }))
        .collect();
    assert!(
        matches!(repaints.as_slice(), [TrameEvent::DataReset]),
        "{repaints:?}"
    );
}

/// A cell write names the cell it wrote and each formula it fed, and asks
/// for no whole-window repaint (`TRAME-284`).
#[test]
fn a_cell_write_names_the_cells_it_changed() {
    let mut st = TrameState::new();
    st.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(4),
        col: Pos::<Col>::new(3),
        text: "=B2*2".to_owned(),
    });
    st.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "9".to_owned(),
    });
    let out = st.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(1),
        col: Pos::<Col>::new(1),
        text: "5".to_owned(),
    });
    assert!(
        !out.display
            .iter()
            .any(|e| matches!(e, TrameEvent::DataReset))
    );
    let ranges: Vec<CellRect> = out
        .display
        .iter()
        .filter_map(|e| match e {
            TrameEvent::CellsChanged { range, .. } => Some(*range),
            _ => None,
        })
        .collect();
    let [range] = ranges.as_slice() else {
        panic!("one ranged repaint: {:?}", out.display);
    };
    assert!(range.contains(at(1, 1)), "the written cell: {range:?}");
    assert!(range.contains(at(4, 3)), "the formula it fed: {range:?}");
    assert!(
        !range.contains(at(0, 0)),
        "not a cell the write left alone: {range:?}"
    );
}

/// A write of the text a cell already holds still names that cell
/// (`TRAME-284`). The view drew it already, and only an answer clears its
/// mark.
#[test]
fn a_write_of_the_same_text_still_names_its_cell() {
    let mut st = TrameState::new();
    let write = || TrameCommand::SetCellText {
        row: Pos::<Row>::new(2),
        col: Pos::<Col>::new(2),
        text: "7".to_owned(),
    };
    st.handle_command(write());
    let out = st.handle_command(write());
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            TrameEvent::CellsChanged { range, .. } if range.contains(at(2, 2))
        )),
        "{:?}",
        out.display
    );
}

/// A remote batch names each cell it wrote and each formula that read one
/// (`TRAME-284`).
#[test]
fn a_remote_batch_names_the_cells_it_changed() {
    let mut author = TrameState::new();
    for (row, col, text) in [(0, 0, "3"), (5, 2, "=A1*2"), (3, 4, "8")] {
        author.handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(row),
            col: Pos::<Col>::new(col),
            text: text.to_owned(),
        });
    }
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&author.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    let delta = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "4".to_owned(),
        })
        .update
        .expect("a write sends a delta");
    let events = reader.apply_remote_batch(&[delta]);
    let ranges: Vec<CellRect> = events
        .iter()
        .filter_map(|e| match e {
            TrameEvent::CellsChanged { range, .. } => Some(*range),
            _ => None,
        })
        .collect();
    let [range] = ranges.as_slice() else {
        panic!("one ranged repaint: {events:?}");
    };
    assert!(
        range.contains(at(0, 0)) && range.contains(at(5, 2)),
        "{range:?}"
    );
    assert!(
        !range.contains(at(3, 4)),
        "not the cell the batch left alone: {range:?}"
    );
    assert_eq!(read_cell(&mut reader, 5, 2), "8");
}

#[test]
fn resize_col_round_trips_through_viewport() {
    let mut state = TrameState::new();
    let evts = state.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::nth(1),
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(1),
        width: ambre_core::Px::<ambre_core::Doc>::new(150.0),
    });
    assert!(
        matches!(evts.display.first(), Some(TrameEvent::DataReset)),
        "resize replies a DataReset so the UI re-fetches"
    );
    assert!(
        evts.update.is_some(),
        "resize is a synchronised CRDT mutation"
    );

    // Columns 0..=2: only col 1 carries the new width; the rest stay default.
    let (widths, _) = viewport_metrics(&mut state, 0, 0, 0, 2);
    let d = crate::COL_WIDTH.get();
    assert_eq!(widths, vec![d, 150.0, d]);
}

#[test]
fn resize_row_round_trips_and_clamps_to_minimum() {
    let mut state = TrameState::new();
    // A sub-minimum request is pinned to MIN_ROW_HEIGHT (12.0).
    state.handle_command(TrameCommand::ResizeRow {
        version: ambre_core::Seq::nth(1),
        sheet_id: default_sheet(),
        row: Pos::<Row>::new(2),
        height: ambre_core::Px::<ambre_core::Doc>::new(1.0),
    });
    let (_, heights) = viewport_metrics(&mut state, 0, 3, 0, 0);
    let d = crate::ROW_HEIGHT.get();
    assert_eq!(heights, vec![d, d, 12.0, d]);
}

#[test]
fn resize_survives_snapshot_roundtrip() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::nth(1),
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(0),
        width: ambre_core::Px::<ambre_core::Doc>::new(200.0),
    });
    let snapshot = state.export_snapshot();
    let mut restored = TrameState::new();
    restored
        .import_snapshot(&snapshot)
        .expect("a snapshot this build wrote reads back at the current schema");
    let (widths, _) = viewport_metrics(&mut restored, 0, 0, 0, 0);
    assert_eq!(widths, vec![200.0], "the persisted width reloads");
}

#[test]
fn concurrent_resize_of_same_col_converges_lww() {
    // Two peers resize the same column to different widths, then exchange full
    // snapshots both ways: LWW must leave them on one identical value.
    let mut a = TrameState::new();
    let mut b = TrameState::new();
    a.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::nth(1),
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(0),
        width: ambre_core::Px::<ambre_core::Doc>::new(120.0),
    });
    b.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::nth(1),
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(0),
        width: ambre_core::Px::<ambre_core::Doc>::new(300.0),
    });
    let (sa, sb) = (a.export_snapshot(), b.export_snapshot());
    a.import_snapshot(&sb)
        .expect("a snapshot this build wrote reads back at the current schema");
    b.import_snapshot(&sa)
        .expect("a snapshot this build wrote reads back at the current schema");
    let (wa, _) = viewport_metrics(&mut a, 0, 0, 0, 0);
    let (wb, _) = viewport_metrics(&mut b, 0, 0, 0, 0);
    assert_eq!(wa, wb, "both peers converge to one width");
    assert!(
        wa[0] == 120.0 || wa[0] == 300.0,
        "converged on one of the writes"
    );
}

/// `CopyRange` builds the clipboard payload from the whole document, not a
/// viewport cache (`trame-clipboard`). The selection spans a range far larger
/// than any single viewport, with a populated cell near its bottom edge. The
/// authoritative Logic-side build must include it, proving the old best-effort
/// out-of-viewport limit is gone.
#[test]
fn copy_range_covers_the_full_selection_not_a_viewport() {
    let mut state = TrameState::new();
    // Two literals far apart: A1 (0,0) and a cell hundreds of rows down.
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "top".to_owned(),
    });
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(500),
        col: Pos::<Col>::new(3),
        text: "bottom".to_owned(),
    });
    // Select the whole rectangle spanning both (top-left A1 -> row 500, col 3).
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(500),
        corner_col: Pos::<Col>::new(3),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });

    let out = state.handle_command(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST));
    let TrameEvent::Clipboard(_, payload) = &out.display[0] else {
        panic!("expected a Clipboard event");
    };
    assert_eq!(payload.src_row, Pos::<Row>::new(0));
    assert_eq!(payload.src_col, Pos::<Col>::new(0));
    assert_eq!(payload.rows, Len::<Row>::new(501));
    assert_eq!(payload.cols, Len::<Col>::new(4));
    // Both non-empty cells are present, including the far one a viewport-based
    // build would have dropped; blanks in between are omitted.
    assert_eq!(payload.cells.len(), 2);
    let top = payload
        .cells
        .iter()
        .find(|c| c.dr == Len::<Row>::new(0) && c.dc == Len::<Col>::new(0))
        .unwrap();
    assert_eq!(top.raw, "top");
    let bottom = payload
        .cells
        .iter()
        .find(|c| c.dr == Len::<Row>::new(500) && c.dc == Len::<Col>::new(3))
        .unwrap();
    assert_eq!(bottom.raw, "bottom");
    // Non-mutating: no CRDT delta emitted.
    assert!(out.update.is_none(), "copy must not mutate the document");
}

/// A1 holds 0.5 shown as a percentage with one decimal.
fn percent_sheet() -> TrameState {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "0.5".to_owned(),
    });
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::message::StylePatch {
            format: Some(crate::message::CellFormat::Percent),
            decimals: Some(ambre_core::Bounded::new(1)),
            ..Default::default()
        },
    });
    state
}

/// Find reads a cell as the grid shows it (`TRAME-UI-078`, `TRAME-108`). The
/// percentage is found by what the user reads, not by the value behind it.
#[test]
fn find_matches_the_formatted_value() {
    let mut state = percent_sheet();
    let hits = |state: &mut TrameState, query: &str| {
        let out = state.handle_command(TrameCommand::FindNext {
            direction: ambre_core::StepDirection::Forward,
            query: find_query(
                query.to_owned(),
                crate::FindOptions {
                    extent: crate::MatchExtent::WholeCell,
                    ..Default::default()
                },
            ),
        });
        match &out.display[..] {
            [TrameEvent::FindResult { matches, .. }] => matches.len(),
            other => panic!("expected FindResult, got {other:?}"),
        }
    };
    assert_eq!(hits(&mut state, "50.0%"), 1);
    assert_eq!(hits(&mut state, "0.5"), 0);
}

/// CSV export writes a cell as the grid shows it (`TRAME-108`).
#[test]
fn csv_export_writes_the_formatted_value() {
    let mut state = percent_sheet();
    let out = state.convert(TrameCommand::export(crate::message::TrameExport::Csv {
        sheet_id: Some(Id::<Sheet>::from_text("s0".to_owned())),
        delimiter: None,
        range: None,
    }));
    assert_eq!(String::from_utf8(export_bytes(&out)).unwrap(), "50.0%\n");
}

/// An import reports the records it could not read (`TRAME-IO-039`): the
/// readable ones land, and the user is told how many were skipped.
#[test]
fn import_reports_unreadable_records() {
    let mut state = TrameState::new();
    let out = state.convert(TrameCommand::import_csv(crate::message::CsvImport {
        data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
            b"a,b\n\xff\xfe,c\nd,e\n".to_vec(),
        ),
        delimiter: None,
        header: HeaderRow::Absent,
        target_sheet_id: Some(Id::<Sheet>::from_text("s0".to_owned())),
        start_row: Pos::<Row>::new(0),
        start_col: Pos::<Col>::new(0),
    }));
    assert_eq!(
        import_report(&out)
            .count(TrameConstruct::UnreadableRecord, Outcome::Dropped)
            .get(),
        1,
        "the skipped record is reported: {:?}",
        out.display
    );
    assert_eq!(read_cell(&mut state, 0, 0), "a");
    assert_eq!(read_cell(&mut state, 1, 0), "d");
}

/// An import stops at the edge of the grid and says how much it left out
/// (`TRAME-IO-050`). Here one record lies past the last row, and one field
/// past the last column. The records between hold empty fields alone, which write no cell,
/// so the test stays fast.
#[test]
fn an_import_past_the_grid_edge_is_cut_and_said() {
    let mut data = b"a,b,c\n".to_vec();
    data.extend(b",\n".repeat(crate::TOTAL_ROWS.to_usize() - 1));
    data.extend(b"z\n");
    let mut state = TrameState::new();
    let out = state.convert(TrameCommand::import_csv(crate::message::CsvImport {
        data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(data),
        delimiter: None,
        header: HeaderRow::Absent,
        target_sheet_id: Some(Id::<Sheet>::from_text("s0".to_owned())),
        start_row: Pos::<Row>::new(0),
        start_col: crate::LAST_COL.prev().expect("a column before the last"),
    }));
    let report = import_report(&out);
    assert_eq!(
        (
            report
                .count(TrameConstruct::RecordPastLastRow, Outcome::Dropped)
                .get(),
            report
                .count(TrameConstruct::FieldPastLastColumn, Outcome::Dropped)
                .get(),
        ),
        (1, 1),
        "the cut is reported: {report:?}"
    );
    assert_eq!(
        report.count(TrameConstruct::Row, Outcome::Carried).get(),
        crate::TOTAL_ROWS.get()
    );
    assert_eq!(
        report.count(TrameConstruct::Column, Outcome::Carried).get(),
        2
    );
    assert_eq!(state.index.col_len(), crate::TOTAL_COLS);
    assert_eq!(read_cell(&mut state, 0, crate::LAST_COL.get()), "b");
}

/// An import that starts past the edge of the grid cuts every field. It
/// leaves the document untouched and says so (`TRAME-IO-050`).
#[test]
fn an_import_starting_past_the_grid_edge_writes_nothing() {
    let mut state = TrameState::new();
    state.flush_delta();
    let sheets = state.all_sheet_ids().len();
    for (start_row, start_col) in [
        (crate::TOTAL_ROWS.as_end(), Pos::<Col>::new(0)),
        (Pos::<Row>::new(0), crate::TOTAL_COLS.as_end()),
    ] {
        let out = state.convert(TrameCommand::import_csv(crate::message::CsvImport {
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(b"a,b\n".to_vec()),
            delimiter: None,
            header: HeaderRow::Absent,
            target_sheet_id: None,
            start_row,
            start_col,
        }));
        assert!(out.update.is_none(), "{:?}", out.display);
        assert!(
            matches!(
                out.display.as_slice(),
                [TrameEvent::Interop(InteropAnswer::Failed(InteropFailure {
                    error: InteropError::Stopped(ambre_core::StopCause::PastBound),
                    ..
                }))]
            ),
            "{:?}",
            out.display
        );
        assert_eq!(state.all_sheet_ids().len(), sheets);
    }
}

/// `TRAME-IO-090`: a CSV file one byte past the bound fails as too large and
/// writes nothing, and a file at the bound imports. Blank lines pad the file,
/// so the one record lands and the test writes a single row.
#[test]
fn a_csv_file_past_the_bound_is_refused_and_one_at_it_imports() {
    let bound = usize::try_from(ambre_convert::CSV_MAX_SIZE.get()).expect("the bound fits");
    let file = |size: usize| {
        let mut bytes = b"a,b\n".to_vec();
        bytes.resize(size, b'\n');
        TrameCommand::import_csv(crate::message::CsvImport {
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
            delimiter: None,
            header: HeaderRow::Absent,
            target_sheet_id: None,
            start_row: Pos::<Row>::new(0),
            start_col: Pos::<Col>::new(0),
        })
    };
    let mut state = TrameState::new();
    let sheets = state.all_sheet_ids().len();
    let past = state.convert(file(bound + 1));
    assert!(past.update.is_none(), "{:?}", past.display);
    assert!(
        matches!(
            past.display.as_slice(),
            [TrameEvent::Interop(InteropAnswer::Failed(InteropFailure {
                direction: Direction::Import,
                error: InteropError::TooLarge(size),
            }))] if *size > ambre_convert::CSV_MAX_SIZE
        ),
        "{:?}",
        past.display
    );
    assert_eq!(state.all_sheet_ids().len(), sheets);
    let at = state.convert(file(bound));
    let (sheet_id, rows, cols) = import_result(&at);
    assert_eq!((rows, cols), (1, 2));
    assert_eq!(state.active_sheet, sheet_id);
    assert_eq!(read_cell(&mut state, 0, 1), "b");
}

/// `INTEROP-029`: an Excel or an OpenDocument workbook past the bound of a
/// file fails as too large and owes the module nothing. One at the bound
/// leaves for the module.
#[test]
fn a_workbook_past_the_file_bound_is_refused_before_the_module() {
    let bound = usize::try_from(ambre_convert::FILE_MAX_SIZE.get()).expect("the bound fits");
    let workbook = |size: usize, ods: bool| {
        let import = crate::message::WorkbookImport {
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![0; size]),
        };
        TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(if ods {
            crate::message::TrameImport::Ods(import)
        } else {
            crate::message::TrameImport::Xlsx(import)
        }))
    };
    let mut state = TrameState::new();
    for ods in [false, true] {
        let past = state.handle_conversion(workbook(bound + 1, ods));
        assert!(past.update.is_none(), "{:?}", past.display);
        assert!(
            matches!(
                past.display.as_slice(),
                [TrameEvent::Interop(InteropAnswer::Failed(InteropFailure {
                    direction: Direction::Import,
                    error: InteropError::TooLarge(size),
                }))] if *size > ambre_convert::FILE_MAX_SIZE
            ),
            "{:?}",
            past.display
        );
        assert!(state.take_file_requests().is_empty());
        let _ = state.handle_conversion(workbook(bound, ods));
        assert_eq!(state.take_file_requests().len(), 1);
    }
}

/// An export with nothing to write says so (`TRAME-IO-041`): an empty sheet
/// and an unknown one each answer with a notice, never with silence.
#[test]
fn export_with_nothing_to_write_says_so() {
    let mut state = TrameState::new();
    for sheet_id in ["s0", "nope"] {
        let out = state.convert(TrameCommand::export(crate::message::TrameExport::Csv {
            sheet_id: Some(Id::<Sheet>::from_text(sheet_id.to_owned())),
            delimiter: None,
            range: None,
        }));
        assert!(
            matches!(
                &out.display[..],
                [TrameEvent::Interop(InteropAnswer::Failed(InteropFailure {
                    direction: Direction::Export,
                    ..
                }))]
            ),
            "{sheet_id}: {:?}",
            out.display
        );
    }
}

/// An auto-fit measures the whole column (`TRAME-UI-128`): the content Logic
/// returns reaches the rows no viewport has loaded, and leaves out the blanks.
#[test]
fn column_content_reaches_every_row() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(1),
        text: "top".to_owned(),
    });
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(900),
        col: Pos::<Col>::new(1),
        text: "a long label far below the loaded window".to_owned(),
    });
    let out = state.handle_command(TrameCommand::RequestColumnContent {
        col: Pos::<Col>::new(1),
    });
    assert!(out.update.is_none(), "a query writes nothing");
    let [TrameEvent::ColumnContent { col: COL_1, cells }] = &out.display[..] else {
        panic!("expected ColumnContent, got {:?}", out.display)
    };
    let rows: Vec<u32> = cells.iter().map(|c| c.row.get()).collect();
    assert_eq!(rows, vec![0, 900]);
}

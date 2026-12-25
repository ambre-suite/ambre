//! Moves of a block on three peers, and the undo of each move
//! (`TRAME-383`, `TRAME-385`, `TRAME-390`).

use std::collections::BTreeMap;

use loro::LoroValue;
use proptest::prelude::*;

use super::structural::StructuralPath;
use super::structural_tests::{COLS, ROWS, Step, at, block_move, commands, seeded, step, write};
use super::test_support::move_commands;
use super::{SheetContainer, SheetRoot, TrameState};
use crate::{CellPos, CellRect, TrameCommand};
use ambre_core::id::{Id, Sheet};

/// One edit of one peer.
#[derive(Debug, Clone)]
enum Edit {
    /// An edit of the first sheet.
    Here(Step),
    /// A move, to the first sheet or to the second.
    Move {
        from: CellRect,
        to: CellPos,
        over: bool,
    },
}

fn moves() -> impl Strategy<Value = Edit> {
    (block_move(), any::<bool>()).prop_map(|((from, to), over)| Edit::Move { from, to, over })
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![3 => step().prop_map(Edit::Here), 2 => moves()]
}

/// The two sheets of the seed, the first one first.
fn sheets(st: &TrameState) -> [Id<Sheet>; 2] {
    ["Sheet1", "Sheet2"].map(|name| {
        st.sheet_name_to_id(&crate::logic::test_support::sheet(name))
            .expect("the seed holds both sheets")
    })
}

/// Run `edit` on `st`, and come back to the first sheet.
fn run(st: &mut TrameState, edit: &Edit) {
    let [first, second] = sheets(st);
    let commands = match edit {
        Edit::Here(Step::Remote { row, col, text }) => vec![write(*row, *col, text)],
        Edit::Here(step) => commands(step),
        Edit::Move { from, to, over } => move_commands(*from, *to, over.then_some(second)),
    };
    for command in commands {
        st.handle_command(command);
    }
    if st.active_sheet != first {
        st.handle_command(TrameCommand::ActivateSheet { sheet_id: first });
    }
}

/// What each sheet shows: the value and the formula bar of each cell.
fn screens(st: &mut TrameState) -> Vec<(CellPos, String, String)> {
    let [first, second] = sheets(st);
    let mut seen = Vec::new();
    for sheet_id in [second, first] {
        st.handle_command(TrameCommand::ActivateSheet { sheet_id });
        let window = CellRect::spanning(at(0, 0), at(ROWS + 6, COLS + 4));
        seen.extend(
            st.pack_cells(window)
                .into_iter()
                .map(|cell| (CellPos::new(cell.row, cell.col), cell.text, cell.raw)),
        );
    }
    seen
}

/// A peer that opens what `st` holds.
fn reopened(st: &TrameState, peer: u64) -> TrameState {
    let mut fresh = TrameState::with_peer(ambre_core::PeerId::new(peer));
    fresh
        .import_snapshot(&st.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    fresh
}

/// The cells, styles, merges, links and names the document stores.
fn stored(st: &TrameState) -> BTreeMap<String, LoroValue> {
    let mut all = BTreeMap::new();
    for sheet in sheets(st) {
        for root in [
            SheetRoot::Cells,
            SheetRoot::CellStyle,
            SheetRoot::Merges,
            SheetRoot::Links,
        ] {
            let name = SheetContainer::of(root, &sheet);
            let value = st.doc.get_map(name.as_str()).get_deep_value();
            all.insert(name.as_str().to_owned(), value);
        }
    }
    let names = st
        .doc
        .get_map(ambre_core::crdt::CrdtName::as_str(super::Root::NamedRanges));
    all.insert("names".to_owned(), names.get_deep_value());
    all
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// Three peers edit and move blocks apart from each other, and exchange in
    /// any order. Each shows the same values and the same formulas on each
    /// sheet, and so does a peer that opens the document (`TRAME-390`).
    #[test]
    fn three_peers_that_move_blocks_converge(
        program in proptest::collection::vec((0..3usize, edit()), 0..10),
        late in proptest::collection::vec((0..3usize, edit()), 0..4),
    ) {
        let base = seeded(StructuralPath::Carry);
        let mut peers = [31, 32, 33].map(|peer| reopened(&base, peer));
        for (round, programs) in [program, late].iter().enumerate() {
            for (who, edit) in programs {
                run(&mut peers[*who], edit);
            }
            let sent = [0, 1, 2].map(|who: usize| peers[who].export_snapshot());
            for (who, peer) in peers.iter_mut().enumerate() {
                for hop in 1..3 {
                    peer.import_snapshot(&sent[(who + hop) % 3])
                        .expect("a snapshot this build wrote reads back");
                }
            }
            let shown = screens(&mut peers[0]);
            for (who, peer) in peers.iter_mut().enumerate().skip(1) {
                prop_assert_eq!(&screens(peer), &shown, "peer {} differs, round {}", who, round);
            }
            let mut fresh = reopened(&peers[0], 40 + round as u64);
            prop_assert_eq!(&screens(&mut fresh), &shown, "a reopen differs, round {}", round);
        }
    }

    /// One undo after a move puts the document and every value back, and one
    /// redo makes the move again (`TRAME-385`). The live peer shows what a
    /// reopen shows after each.
    #[test]
    fn one_undo_takes_a_whole_move_back(
        program in proptest::collection::vec(step(), 0..8),
        moved in moves(),
    ) {
        let mut st = seeded(StructuralPath::Carry);
        for step in program {
            run(&mut st, &Edit::Here(step));
        }
        let (before, shown) = (stored(&st), screens(&mut st));
        run(&mut st, &moved);
        let (after, landed) = (stored(&st), screens(&mut st));
        prop_assert_eq!(&screens(&mut reopened(&st, 50)), &landed, "a reopen differs");
        // A refused move, or one of blanks onto blanks, is no step.
        if before == after {
            return Ok(());
        }
        st.handle_command(TrameCommand::Undo);
        prop_assert_eq!(&stored(&st), &before, "the undo left something");
        prop_assert_eq!(&screens(&mut st), &shown, "a value differs after the undo");
        st.handle_command(TrameCommand::Redo);
        prop_assert_eq!(&stored(&st), &after, "the redo left something");
        prop_assert_eq!(&screens(&mut st), &landed, "a value differs after the redo");
    }
}

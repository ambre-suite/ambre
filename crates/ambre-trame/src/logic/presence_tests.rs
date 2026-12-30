//! The presence of a workbook between two peers: what a move sends, and where
//! the cell of the other one stands.

use super::*;
use crate::logic::gestures;

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const BOB: Id<User> = Id::from_bytes([2; 16]);

fn cell(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

/// The sample a move onto `at` sends.
fn stand_on(state: &mut TrameState, at: CellPos) -> Option<Payload<EphemeralBytes>> {
    state
        .handle_command(gestures::select(CellRect::cell(at)))
        .ephemeral
}

/// Alice's workbook of five rows, and Bob's copy of it.
fn pair() -> (TrameState, TrameState) {
    let mut alice = TrameState::new();
    for row in 0..5 {
        alice.enter_text(Pos::new(row), Pos::new(0), row.to_string());
    }
    let mut bob = TrameState::new();
    bob.import_snapshot(&alice.export_snapshot())
        .expect("a snapshot this build wrote");
    (alice, bob)
}

/// The cells `events` place the collaborators on, when they say so.
fn told(events: &[TrameEvent]) -> Option<Vec<(Id<User>, CellPos)>> {
    events.iter().rev().find_map(|event| match event {
        TrameEvent::RemoteCursors { cursors } => {
            Some(cursors.iter().map(|c| (c.user_id, c.at)).collect())
        }
        _ => None,
    })
}

/// `PRESENCE-016`, `TRAME-UI-130`: a move sends the active cell as a sample and
/// nothing else, once, and the peer places it.
#[test]
fn a_move_sends_the_active_cell_and_the_peer_places_it() {
    let (mut alice, mut bob) = pair();
    let ops = alice.doc.len_ops();
    let out = alice.handle_command(gestures::select(CellRect::spanning(cell(3, 0), cell(4, 0))));
    assert!(out.update.is_none(), "no delta");
    assert_eq!(alice.doc.len_ops(), ops, "nothing written");
    let sample = out.ephemeral.expect("a sample");
    assert!(
        stand_on(&mut alice, cell(3, 0)).is_none(),
        "the same cell is no news"
    );
    let before = bob.doc.len_ops();
    let events = bob.apply_ephemeral(ALICE, &sample);
    assert_eq!(told(&events), Some(vec![(ALICE, cell(3, 0))]));
    assert_eq!(events.len(), 1, "no repaint of the cells");
    assert_eq!(bob.doc.len_ops(), before);
}

/// `PRESENCE-007`: the cell of a peer follows its line through an edit of
/// either one, and that is no step of theirs.
#[test]
fn a_cell_follows_its_line_through_an_edit() {
    let (mut alice, mut bob) = pair();
    let sample = stand_on(&mut alice, cell(3, 0)).expect("a sample");
    bob.apply_ephemeral(ALICE, &sample);
    let step = bob.presence.told[0].step;
    let own = bob.insert_line(Pos::<Row>::new(1));
    assert_eq!(told(&own.display), Some(vec![(ALICE, cell(4, 0))]));
    let theirs = alice.insert_line(Pos::<Row>::new(0));
    let delta = theirs.update.expect("a delta");
    assert_eq!(
        told(&bob.apply_remote(&delta)),
        Some(vec![(ALICE, cell(5, 0))])
    );
    assert_eq!(
        bob.presence.told[0].step, step,
        "the lines moved, not Alice"
    );
    let next = stand_on(&mut alice, cell(2, 0)).expect("a sample");
    bob.apply_ephemeral(ALICE, &next);
    assert_ne!(bob.presence.told[0].step, step, "Alice moved");
}

/// A cell past the last line has no line to name, and still shows.
#[test]
fn a_cell_past_the_used_range_shows() {
    let (mut alice, mut bob) = pair();
    let sample = stand_on(&mut alice, cell(80, 9)).expect("a sample");
    let events = bob.apply_ephemeral(ALICE, &sample);
    assert_eq!(told(&events), Some(vec![(ALICE, cell(80, 9))]));
}

/// `PRESENCE-008`: a cell on a line the peer lacks draws nothing, and shows
/// once the delta lands.
#[test]
fn a_cell_of_an_unknown_line_waits_for_its_delta() {
    let (mut alice, mut bob) = pair();
    let delta = alice
        .enter_text(Pos::new(7), Pos::new(0), "late".to_owned())
        .update
        .expect("a delta");
    let sample = stand_on(&mut alice, cell(7, 0)).expect("a sample");
    assert_eq!(told(&bob.apply_ephemeral(ALICE, &sample)), None);
    let events = bob.apply_remote(&delta);
    assert_eq!(told(&events), Some(vec![(ALICE, cell(7, 0))]));
}

/// `PRESENCE-009`: the set travels whole, so a peer who left, or who went to
/// another sheet, is absent from it.
#[test]
fn a_peer_who_leaves_the_sheet_leaves_the_set() {
    let (mut alice, mut bob) = pair();
    let sample = stand_on(&mut alice, cell(1, 0)).expect("a sample");
    bob.apply_ephemeral(ALICE, &sample);
    bob.apply_ephemeral(BOB, &sample);
    assert_eq!(bob.presence.told.len(), 2);
    assert_eq!(
        told(&bob.drop_live(BOB)),
        Some(vec![(ALICE, cell(1, 0))]),
        "the one who stays"
    );
    alice.handle_command(TrameCommand::CreateSheet {
        name: SheetName::new("Next").expect("a name"),
    });
    let sheets = alice.sheet_order_ids();
    let sheet_id = sheets.into_iter().last().expect("the new sheet");
    let away = alice.handle_command(TrameCommand::ActivateSheet { sheet_id });
    assert_eq!(
        told(&bob.apply_ephemeral(ALICE, &away.ephemeral.expect("the sheet moved the cell"))),
        Some(Vec::new())
    );
}

/// `PRESENCE-013`: bytes no sample gives are dropped, and a line past the grid
/// draws nothing.
#[test]
fn a_malformed_sample_is_dropped() {
    let (_, mut bob) = pair();
    let junk = Payload::<EphemeralBytes>::new(vec![0xff, 1, 2, 3]);
    assert!(bob.apply_ephemeral(ALICE, &junk).is_empty());
    let far = PresencePayload {
        cell: Some(CellAnchor {
            sheet: bob.active_sheet.clone(),
            row: LineAnchor::Past(LAST_ROW.next()),
            col: LineAnchor::Past(Pos::ZERO),
        }),
        display_name: None,
    };
    let far = Payload::new(postcard::to_allocvec(&far).expect("encodes"));
    assert_eq!(told(&bob.apply_ephemeral(ALICE, &far)), None);
}

/// A session whose view named no cell yet says it runs, and no more. Once it
/// named one, a newcomer hears of it.
#[test]
fn an_announce_carries_the_cell_the_view_named() {
    let (mut alice, mut bob) = pair();
    let silent = alice.announce().expect("a sample");
    assert_eq!(told(&bob.apply_ephemeral(ALICE, &silent)), None);
    assert_eq!(bob.live_peers(), vec![ALICE]);
    stand_on(&mut alice, cell(2, 0));
    alice.note_live(BOB);
    let greeting = alice.take_greeting().expect("a greeting");
    assert_eq!(
        told(&bob.apply_ephemeral(ALICE, &greeting)),
        Some(vec![(ALICE, cell(2, 0))])
    );
}

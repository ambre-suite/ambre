use super::*;
use crate::TrameCommand;
use ambre_bus::{Col, Row};
use ambre_core::index::Pos;
use ambre_core::{Authored, DisplayName, FixedBytes, Instant, PeerId, Validated};

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const CAROL: Id<User> = Id::from_bytes([3; 16]);

fn signed_in(peer: u64, user: Id<User>, name: &str) -> TrameState {
    let mut state = TrameState::with_peer(PeerId::new(peer));
    state.set_user_id(user);
    state.set_display_name(Validated::<DisplayName>::parse(name).expect("a name"));
    state
}

fn put(state: &mut TrameState, row: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::ZERO, text.to_owned());
    state.handle_command(TrameCommand::CommitEdit);
}

/// What the cell of `row` shows in the first column.
fn read(state: &mut TrameState, row: u32) -> String {
    let (row, col) = (Pos::<Row>::new(row), Pos::<Col>::ZERO);
    let outcome = state.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: row,
        row_end: row,
        col_start: col,
        col_end: col,
    });
    let Some(crate::TrameEvent::ViewportData { cells, .. }) = outcome.display.first() else {
        panic!("the cells of a line: {:?}", outcome.display);
    };
    cells[0].text.clone()
}

fn copy_of(source: &TrameState) -> TrameState {
    copy_with(source, &Pictures::default())
}

/// The copy of `source`, each picture under the address `pictures` gives it.
fn copy_with(source: &TrameState, pictures: &Pictures) -> TrameState {
    let copy = signed_in(3, CAROL, "Carol");
    let mut read = TrameState::new();
    read.import_snapshot(&source.export_snapshot())
        .expect("this build reads it");
    let mut signers = source.signers.clone();
    signers.admit(
        PeerId::new(source.doc.peer_id()),
        source.my_user_id,
        FixedBytes::from_array([0; 16]),
    );
    read.clean_for_copy(signers);
    read.write_copy(&copy.doc, CAROL, pictures)
        .expect("the copy is written");
    copy.doc.commit();
    // A client shows the copy as it opens it, from its snapshot.
    let mut opened = signed_in(4, CAROL, "Carol");
    opened
        .import_snapshot(&copy.export_snapshot())
        .expect("the copy opens");
    opened.admit_signer(PeerId::new(3), Some(CAROL), FixedBytes::from_array([0; 16]));
    opened
}

/// The bytes of every operation `state` holds.
fn holds(state: &TrameState, word: &[u8]) -> bool {
    state
        .doc
        .export(loro::ExportMode::all_updates())
        .expect("an export")
        .windows(word.len())
        .any(|w| w == word)
}

/// `DUP-004`: the thread is in the copy under the name of Alice, and as a
/// write of Carol, who copied it.
#[test]
fn a_thread_keeps_its_names_and_binds_to_the_copier() {
    let mut alice = signed_in(1, ALICE, "Alice");
    alice.handle_command(TrameCommand::AddComment {
        text: "check this".to_owned(),
        now: Instant::<Authored>::new(42),
    });
    let copy = copy_of(&alice);
    let threads = copy.threads_of(&copy.active_sheet.clone(), &copy.index);
    assert_eq!(threads.len(), 1);
    let reply = &threads[0].replies[0];
    assert_eq!(reply.text, "check this");
    assert_eq!(reply.user, CAROL);
    assert_eq!(reply.author.as_ref().map(|n| n.as_str()), Some("Alice"));
    assert_eq!(reply.created_at, Instant::<Authored>::new(42));
}

/// `DUP-005`: a reply whose session this device never verified shows to
/// nobody, and the copy does not hold it.
#[test]
fn an_unbound_reply_stays_out_of_the_copy() {
    let mut alice = signed_in(1, ALICE, "Alice");
    alice.handle_command(TrameCommand::AddComment {
        text: "SECRETWORD".to_owned(),
        now: Instant::<Authored>::new(42),
    });
    let mut carol = signed_in(9, CAROL, "Carol");
    carol
        .import_snapshot(&alice.export_snapshot())
        .expect("the workbook imports");
    assert!(holds(&carol, b"SECRETWORD"));
    assert!(!holds(&copy_of(&carol), b"SECRETWORD"));
}

/// `DUP-011`: a value typed over and a row an ended session deleted are in no
/// byte of the copy. A formula computes there as it did.
#[test]
fn what_was_deleted_is_not_copied() {
    let mut alice = signed_in(1, ALICE, "Alice");
    put(&mut alice, 0, "OVERWRITTEN");
    put(&mut alice, 0, "20");
    put(&mut alice, 1, "=A1+1");
    put(&mut alice, 2, "SECRETWORD");
    let (row, col) = (Pos::<Row>::new(2), Pos::<Col>::ZERO);
    alice.handle_command(TrameCommand::SetActiveCell {
        row,
        col,
        corner_row: row,
        corner_col: col,
        extra: Vec::new(),
        kind: crate::SelectionKind::Cells,
    });
    alice.handle_command(TrameCommand::DeleteSelectedRows);
    let mut copy = copy_of(&alice);
    assert!(holds(&alice, b"OVERWRITTEN"));
    assert!(!holds(&copy, b"OVERWRITTEN"));
    assert!(!holds(&copy, b"SECRETWORD"));
    assert_eq!(read(&mut copy, 1), "21");
    assert_eq!(read(&mut copy, 2), "");
}

/// `TRAME-UI-407`: the key of a workbook makes the addresses of its files, so
/// a copy shows each picture under the address its own key made.
#[test]
fn a_copy_names_its_own_picture_files() {
    use crate::logic::floating::media::tests::{add_picture, address};

    let mut source = signed_in(1, ALICE, "Alice");
    add_picture(&mut source, 'a');
    assert_eq!(source.picture_addresses(), [address('a')]);
    let mut pictures = Pictures::default();
    pictures.moved(address('a'), address('b'));
    let copy = copy_with(&source, &pictures);
    assert_eq!(copy.picture_addresses(), [address('b')]);
}

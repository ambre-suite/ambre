//! The comment threads of a sheet (`trame-cell-comments`): where a thread
//! sits, who wrote each reply, and what two peers converge to.

use super::*;
use crate::TrameCommand;
use crate::logic::document::schema::SheetContainer;
use ambre_bus::{CellPos, Col, Row};
use ambre_core::index::Pos;
use ambre_core::{FixedBytes, Payload, PeerId, SessionNonce};

/// A workbook signed in as `user`, named `name`.
fn workbook(user: Id<User>, name: &str) -> TrameState {
    let mut state = TrameState::new();
    state.set_user_id(user);
    state.set_display_name(Validated::<DisplayName>::try_from(name.to_owned()).expect("a name"));
    state
}

/// `to` takes the whole workbook `from` holds. Each then resolves the other's
/// PeerID to its user, as the Logic thread does for a signed delta
/// (`AUTHOR-039`).
fn join(from: &mut TrameState, to: &mut TrameState) {
    to.apply_remote_snapshot(&from.export_snapshot());
    admit(from, to);
}

/// Each of `a` and `b` resolves the other's PeerID to its user.
fn admit(a: &mut TrameState, b: &mut TrameState) {
    let nonce = FixedBytes::<SessionNonce>::from_array([0; 16]);
    b.admit_signer(PeerId::new(a.doc.peer_id()), a.my_user_id, nonce);
    a.admit_signer(PeerId::new(b.doc.peer_id()), b.my_user_id, nonce);
}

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
fn type_in(
    state: &mut TrameState,
    row: u32,
    col: u32,
    text: &str,
) -> Option<Payload<ambre_core::DeltaBytes>> {
    state
        .enter_text(Pos::<Row>::new(row), Pos::<Col>::new(col), text.to_owned())
        .update
}

/// Open a thread holding `text` on cell `(row, col)`, and return its delta.
fn comment(
    state: &mut TrameState,
    row: u32,
    col: u32,
    text: &str,
) -> Payload<ambre_core::DeltaBytes> {
    select(state, row, col);
    state
        .handle_command(TrameCommand::AddComment {
            text: text.to_owned(),
            now: Instant::<Authored>::from_i64(1_000),
        })
        .update
        .expect("a comment writes the document")
}

/// The threads of the active sheet of `state`.
fn threads(state: &TrameState) -> Vec<CellThread> {
    state.threads_of(&state.active_sheet.clone(), &state.index)
}

/// What two members share of `threads`: all but which replies are theirs.
fn shared(threads: &[CellThread]) -> Vec<CellThread> {
    let mut threads = threads.to_vec();
    for reply in threads.iter_mut().flat_map(|t| &mut t.replies) {
        reply.owner = ReplyOwner::Another;
    }
    threads
}

/// The cell of the one thread of `state`.
fn the_cell(state: &TrameState) -> Option<CellPos> {
    let all = threads(state);
    assert_eq!(all.len(), 1, "one thread: {all:?}");
    all[0].at
}

fn cell(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

/// The bodies of the replies of `thread`.
fn bodies(thread: &CellThread) -> Vec<&str> {
    thread.replies.iter().map(|r| r.text.as_str()).collect()
}

/// `TRAME-FEAT-058`, `TRAME-FEAT-053`: a comment opens a thread on the active
/// cell, with one reply in the session's name, open.
#[test]
fn a_comment_opens_a_thread_on_the_active_cell() {
    let user = Id::<User>::mint();
    let mut state = workbook(user, "Ada");
    let outcome = {
        select(&mut state, 2, 3);
        state.handle_command(TrameCommand::AddComment {
            text: "check this".to_owned(),
            now: Instant::<Authored>::from_i64(42),
        })
    };
    assert!(outcome.update.is_some());
    let Some(TrameEvent::SheetComments(sent)) = outcome.display.first() else {
        panic!("the threads of the sheet: {:?}", outcome.display);
    };
    assert_eq!(sent, &threads(&state));
    let thread = &sent[0];
    assert_eq!(thread.at, Some(cell(2, 3)));
    assert_eq!(thread.state, ThreadState::Open);
    assert_eq!(bodies(thread), ["check this"]);
    let reply = &thread.replies[0];
    assert_eq!(reply.user, user);
    assert_eq!(reply.author.as_ref().map(|n| n.as_str()), Some("Ada"));
    assert_eq!(reply.created_at, Instant::<Authored>::from_i64(42));
}

/// `TRAME-FEAT-059`: an empty text, and a session with no user, write nothing.
#[test]
fn an_empty_comment_or_no_user_writes_nothing() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    select(&mut state, 0, 0);
    let empty = state.handle_command(TrameCommand::AddComment {
        text: String::new(),
        now: Instant::<Authored>::from_i64(1),
    });
    assert!(empty.update.is_none());
    let mut anonymous = TrameState::new();
    let none = anonymous.handle_command(TrameCommand::AddComment {
        text: "hi".to_owned(),
        now: Instant::<Authored>::from_i64(1),
    });
    assert!(none.update.is_none());
    assert!(threads(&state).is_empty() && threads(&anonymous).is_empty());
}

/// `TRAME-FEAT-060`: a comment changes neither the value nor the style of its
/// cell.
#[test]
fn a_comment_leaves_the_cell_value_as_it_was() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    type_in(&mut state, 1, 1, "=1+2");
    select(&mut state, 1, 1);
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::message::StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            ..Default::default()
        },
    });
    let before = (state.cell_text(cell(1, 1)), state.bold.clone());
    comment(&mut state, 1, 1, "why 3?");
    assert_eq!((state.cell_text(cell(1, 1)), state.bold.clone()), before);
}

/// `TRAME-FEAT-051`: a thread follows its cell through a sort, a move and an
/// insert above it.
#[test]
fn a_comment_follows_its_cell_through_a_sort_and_a_move() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    for (row, text) in ["c", "a", "b"].iter().enumerate() {
        type_in(&mut state, row as u32, 0, text);
    }
    comment(&mut state, 0, 0, "on c");
    select(&mut state, 0, 0);
    state.handle_command(TrameCommand::SortSheetAsc);
    assert_eq!(state.cell_text(cell(2, 0)), "c");
    assert_eq!(the_cell(&state), Some(cell(2, 0)));
    state.handle_command(TrameCommand::MoveRow {
        from: Pos::<Row>::new(2),
        to: Pos::<Row>::new(0),
    });
    assert_eq!(state.cell_text(cell(0, 0)), "c");
    assert_eq!(the_cell(&state), Some(cell(0, 0)));
    state.insert_line(Pos::<Row>::new(0));
    assert_eq!(the_cell(&state), Some(cell(1, 0)));
}

/// `TRAME-FEAT-052`: a thread whose row is deleted stays, with no cell, and
/// the delete command still removes it.
#[test]
fn a_comment_whose_row_is_deleted_stays_without_a_cell() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    comment(&mut state, 4, 1, "orphan");
    state.delete_line(Pos::<Row>::new(4));
    assert_eq!(the_cell(&state), None);
    let id = threads(&state)[0].id.clone();
    let outcome = state.handle_command(TrameCommand::DeleteComment { thread: id });
    assert!(outcome.update.is_some());
    assert!(threads(&state).is_empty());
}

/// `TRAME-FEAT-061`, `TRAME-FEAT-063`: a reply appends at the end and reopens
/// a resolved thread; resolve and reopen flip the state, and a second resolve
/// writes nothing.
#[test]
fn a_reply_appends_and_reopens_a_resolved_thread() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    comment(&mut state, 0, 0, "first");
    let id = threads(&state)[0].id.clone();
    let resolve = |state: &mut TrameState| {
        state.handle_command(TrameCommand::SetCommentState {
            thread: id.clone(),
            state: ThreadState::Resolved,
        })
    };
    assert!(resolve(&mut state).update.is_some());
    assert_eq!(threads(&state)[0].state, ThreadState::Resolved);
    assert!(resolve(&mut state).update.is_none());
    state.handle_command(TrameCommand::ReplyComment {
        thread: id.clone(),
        text: "second".to_owned(),
        now: Instant::<Authored>::from_i64(2_000),
    });
    let thread = &threads(&state)[0];
    assert_eq!(bodies(thread), ["first", "second"]);
    assert_eq!(thread.state, ThreadState::Open);
}

/// `TRAME-FEAT-062`: a reply, a resolve and a delete on a thread the sheet does
/// not hold write nothing.
#[test]
fn a_command_on_a_missing_thread_writes_nothing() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    let ghost = Id::<Thread>::mint_from(PeerId::new(7), ambre_core::IdCounter::ZERO);
    let commands = [
        TrameCommand::ReplyComment {
            thread: ghost.clone(),
            text: "hi".to_owned(),
            now: Instant::<Authored>::from_i64(1),
        },
        TrameCommand::SetCommentState {
            thread: ghost.clone(),
            state: ThreadState::Resolved,
        },
        TrameCommand::DeleteComment { thread: ghost },
    ];
    for command in commands {
        assert!(state.handle_command(command).update.is_none());
    }
}

/// `TRAME-FEAT-055`: two peers commenting on one cell at once keep two
/// threads, the same two on both sides.
#[test]
fn two_peers_commenting_on_one_cell_keep_two_threads() {
    let mut a = workbook(Id::<User>::mint(), "Ada");
    let mut b = workbook(Id::<User>::mint(), "Bob");
    type_in(&mut a, 1, 1, "x");
    join(&mut a, &mut b);
    let from_a = comment(&mut a, 1, 1, "from a");
    let from_b = comment(&mut b, 1, 1, "from b");
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    let (on_a, on_b) = (threads(&a), threads(&b));
    assert_eq!(shared(&on_a), shared(&on_b));
    assert_eq!(on_a.len(), 2);
    assert!(on_a.iter().all(|t| t.at == Some(cell(1, 1))));
}

/// `TRAME-FEAT-056`: two replies at once on one thread converge in one order
/// on both peers, and neither is lost.
#[test]
fn two_replies_at_once_converge_in_one_order() {
    let mut a = workbook(Id::<User>::mint(), "Ada");
    let mut b = workbook(Id::<User>::mint(), "Bob");
    comment(&mut a, 0, 0, "root");
    join(&mut a, &mut b);
    let id = threads(&a)[0].id.clone();
    let reply = |state: &mut TrameState, text: &str| {
        state
            .handle_command(TrameCommand::ReplyComment {
                thread: id.clone(),
                text: text.to_owned(),
                now: Instant::<Authored>::from_i64(5),
            })
            .update
            .expect("a reply writes")
    };
    let from_a = reply(&mut a, "a says");
    let from_b = reply(&mut b, "b says");
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    let (on_a, on_b) = (threads(&a), threads(&b));
    assert_eq!(shared(&on_a), shared(&on_b));
    let mut seen = bodies(&on_a[0]);
    assert_eq!(seen.remove(0), "root");
    seen.sort_unstable();
    assert_eq!(seen, ["a says", "b says"]);
}

/// `TRAME-FEAT-054`: a reply whose fields another user rewrote shows to no
/// reader, while the untouched replies still show.
#[test]
fn a_reply_another_user_rewrote_is_not_shown() {
    let mut a = workbook(Id::<User>::mint(), "Ada");
    let mut b = workbook(Id::<User>::mint(), "Bob");
    comment(&mut a, 0, 0, "mine");
    join(&mut a, &mut b);
    let sheet = b.active_sheet.clone();
    let root = b
        .doc
        .get_map(SheetContainer::of(SheetRoot::Comments, &sheet).as_str());
    let before = b.doc.oplog_vv();
    let thread = root
        .keys()
        .next()
        .and_then(|id| root.get(&id))
        .and_then(|v| v.into_container().ok()?.into_map().ok())
        .expect("the thread");
    let replies = thread
        .get(ThreadKey::Replies.as_str())
        .and_then(|v| v.into_container().ok()?.into_list().ok())
        .expect("the replies");
    let reply = replies
        .get(0)
        .and_then(|v| v.into_container().ok()?.into_map().ok())
        .expect("the reply");
    reply
        .insert(ReplyKey::Author.as_str(), "Ada (forged by Bob)")
        .expect("a write");
    b.doc.commit();
    let forged = b
        .doc
        .export(loro::ExportMode::updates(&before))
        .expect("an export");
    a.apply_remote(&Payload::<ambre_core::DeltaBytes>::new(forged));
    assert!(threads(&a)[0].replies.is_empty());
    assert!(threads(&b)[0].replies.is_empty());
    // A reply Bob writes in his own name still shows.
    let id = threads(&a)[0].id.clone();
    let honest = b
        .handle_command(TrameCommand::ReplyComment {
            thread: id,
            text: "mine too".to_owned(),
            now: Instant::<Authored>::from_i64(9),
        })
        .update
        .expect("a reply writes");
    a.apply_remote(&honest);
    let shown = &threads(&a)[0];
    assert_eq!(bodies(shown), ["mine too"]);
    assert_eq!(shown.replies[0].user, b.my_user_id.expect("a user"));
}

/// `TRAME-FEAT-057`: one undo takes back the last cell edit and never a
/// comment written after it.
#[test]
fn undo_takes_back_the_edit_and_never_the_comment() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    type_in(&mut state, 0, 0, "kept?");
    comment(&mut state, 0, 0, "stays");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(state.cell_text(cell(0, 0)), "");
    assert_eq!(bodies(&threads(&state)[0]), ["stays"]);
    state.handle_command(TrameCommand::Redo);
    assert_eq!(state.cell_text(cell(0, 0)), "kept?");
    assert_eq!(threads(&state).len(), 1);
}

/// `TRAME-UI-223`: a window answer carries the threads again only once the
/// workbook or the sheet moved.
#[test]
fn a_window_answer_sends_the_threads_only_after_a_change() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    let scroll = |state: &mut TrameState| {
        state
            .handle_command(TrameCommand::ScrollViewport {
                version: ambre_core::Seq::nth(1),
                row_start: Pos::<Row>::new(0),
                row_end: Pos::<Row>::new(10),
                col_start: Pos::<Col>::new(0),
                col_end: Pos::<Col>::new(5),
            })
            .display
            .into_iter()
            .any(|event| matches!(event, TrameEvent::SheetComments(_)))
    };
    assert!(scroll(&mut state));
    assert!(!scroll(&mut state));
    comment(&mut state, 0, 0, "new");
    state.insert_line(Pos::<Row>::new(0));
    assert!(scroll(&mut state));
    assert!(!scroll(&mut state));
}

/// `TRAME-UI-223`: a peer's thread, and a peer's move of a commented line,
/// send the threads of the active sheet with the batch. A batch that touches
/// neither sends none.
#[test]
fn a_peer_change_sends_the_threads_again() {
    let mut a = workbook(Id::<User>::mint(), "Ada");
    let mut b = workbook(Id::<User>::mint(), "Bob");
    type_in(&mut a, 0, 0, "x");
    join(&mut a, &mut b);
    let sent = |events: &[TrameEvent]| {
        events.iter().find_map(|event| match event {
            TrameEvent::SheetComments(threads) => Some(threads.clone()),
            _ => None,
        })
    };
    let delta = comment(&mut a, 0, 0, "hello");
    let on_b = sent(&b.apply_remote(&delta)).expect("the threads");
    assert_eq!(on_b.len(), 1);
    assert_eq!(on_b[0].at, Some(cell(0, 0)));
    let edit = type_in(&mut a, 0, 0, "y").expect("an edit");
    assert!(sent(&b.apply_remote(&edit)).is_none());
    let insert = a.insert_line(Pos::<Row>::new(0)).update.expect("an insert");
    let moved = sent(&b.apply_remote(&insert)).expect("the threads");
    assert_eq!(moved[0].at, Some(cell(1, 0)));
}

/// `TRAME-FEAT-065`: resolving, reopening and deleting a thread leave the
/// value and the style of its cell as they were.
#[test]
fn settling_a_thread_leaves_its_cell_alone() {
    let mut state = workbook(Id::<User>::mint(), "Ada");
    type_in(&mut state, 1, 1, "=1+2");
    select(&mut state, 1, 1);
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::message::StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            ..Default::default()
        },
    });
    comment(&mut state, 1, 1, "why 3?");
    let before = (state.cell_text(cell(1, 1)), state.bold.clone());
    let id = threads(&state)[0].id.clone();
    for command in [
        TrameCommand::SetCommentState {
            thread: id.clone(),
            state: ThreadState::Resolved,
        },
        TrameCommand::SetCommentState {
            thread: id.clone(),
            state: ThreadState::Open,
        },
        TrameCommand::DeleteComment { thread: id },
    ] {
        assert!(state.handle_command(command).update.is_some());
        assert_eq!((state.cell_text(cell(1, 1)), state.bold.clone()), before);
    }
}

/// `TRAME-FEAT-068`: a workbook that lands from a file shows each reply under
/// the name the file gives, written by the user who opens it. Nothing leaves
/// for the relay, no undo takes the claim back, and a second claim writes
/// nothing.
#[test]
fn the_replies_of_an_opened_file_show_under_their_names_as_the_openers() {
    let mut writer = workbook(Id::<User>::mint(), "Ada");
    comment(&mut writer, 1, 1, "from the file");
    let mut opener = workbook(Id::<User>::mint(), "Bob");
    opener
        .import_snapshot(&writer.export_snapshot())
        .expect("a workbook this build wrote");
    assert!(threads(&opener)[0].replies.is_empty(), "no reply binds yet");
    opener.claim_landed_review();
    let shown = &threads(&opener)[0];
    assert_eq!(bodies(shown), ["from the file"]);
    let reply = &shown.replies[0];
    assert_eq!(reply.author.as_ref().map(|n| n.as_str()), Some("Ada"));
    assert_eq!(reply.user, opener.my_user_id.expect("a user"));
    assert_eq!(reply.created_at, Instant::<Authored>::from_i64(1_000));
    assert!(opener.flush_delta().is_none(), "the claim owes nothing");
    let after = opener.doc.oplog_vv();
    opener.claim_landed_review();
    assert_eq!(
        opener.doc.oplog_vv(),
        after,
        "a claimed reply is not claimed again"
    );
    opener.handle_command(TrameCommand::Undo);
    assert_eq!(bodies(&threads(&opener)[0]), ["from the file"]);
}

/// Ask for `text` in place of the first reply of the one thread of `state`.
fn correct(state: &mut TrameState, text: &str) -> Option<Payload<ambre_core::DeltaBytes>> {
    let thread = threads(state).remove(0);
    state
        .handle_command(TrameCommand::EditReply {
            thread: thread.id,
            reply: thread.replies[0].id,
            text: text.to_owned(),
            now: Instant::<Authored>::from_i64(5_000),
        })
        .update
}

/// `TRAME-FEAT-108`, `TRAME-FEAT-109`, `TRAME-FEAT-111`: the author corrects a reply. Both
/// members read the new text and when it was corrected, under the first stamp.
/// The thread stays resolved, the second reply as it was, and no undo takes
/// the correction back.
#[test]
fn the_author_corrects_a_reply_and_it_says_so() {
    let mut a = workbook(Id::<User>::mint(), "Ada");
    let mut b = workbook(Id::<User>::mint(), "Bob");
    type_in(&mut a, 0, 0, "x");
    comment(&mut a, 0, 0, "tipo");
    let id = threads(&a)[0].id.clone();
    a.handle_command(TrameCommand::ReplyComment {
        thread: id.clone(),
        text: "second".to_owned(),
        now: Instant::<Authored>::from_i64(2_000),
    });
    a.handle_command(TrameCommand::SetCommentState {
        thread: id,
        state: ThreadState::Resolved,
    });
    join(&mut a, &mut b);
    assert_eq!(threads(&a)[0].replies[0].owner, ReplyOwner::Me);
    assert_eq!(threads(&b)[0].replies[0].owner, ReplyOwner::Another);
    let delta = correct(&mut a, "typo").expect("the author writes");
    b.apply_remote(&delta);
    assert_eq!(shared(&threads(&a)), shared(&threads(&b)));
    a.handle_command(TrameCommand::Undo);
    let thread = threads(&a).remove(0);
    assert_eq!(bodies(&thread), ["typo", "second"]);
    assert_eq!(thread.state, ThreadState::Resolved);
    let [first, second] = &thread.replies[..] else {
        panic!("two replies");
    };
    assert_eq!(first.created_at, Instant::<Authored>::from_i64(1_000));
    assert_eq!(first.edited_at, Some(Instant::<Authored>::from_i64(5_000)));
    assert_eq!(second.edited_at, None);
    assert_eq!(b.cell_text(cell(0, 0)), "x");
}

/// `TRAME-FEAT-110`: another member, a blank text, the same text and a reply
/// that is gone write nothing, and the reply never says it was corrected.
#[test]
fn a_correction_that_changes_nothing_writes_nothing() {
    let mut a = workbook(Id::<User>::mint(), "Ada");
    let mut b = workbook(Id::<User>::mint(), "Bob");
    comment(&mut a, 0, 0, "mine");
    join(&mut a, &mut b);
    assert!(correct(&mut b, "yours").is_none());
    for text in ["", "  \n", "mine"] {
        assert!(correct(&mut a, text).is_none(), "{text:?}");
    }
    let thread = threads(&a).remove(0);
    let gone = ReplyId {
        peer: PeerId::new(7),
        counter: ambre_core::OpCounter::new(0),
    };
    let outcome = a.handle_command(TrameCommand::EditReply {
        thread: thread.id,
        reply: gone,
        text: "ghost".to_owned(),
        now: Instant::<Authored>::from_i64(5_000),
    });
    assert!(outcome.update.is_none());
    assert_eq!(threads(&a)[0].replies[0].edited_at, None);
    assert_eq!(bodies(&threads(&a)[0]), ["mine"]);
}

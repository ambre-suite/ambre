use super::*;
use crate::message::DocChar;
use crate::message::{BlockId, CommentThread, ProseCommand};
use ambre_core::id::User;
use ambre_core::{Authored, DisplayName, Instant, Validated};
use proptest::prelude::*;

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const BOB: Id<User> = Id::from_bytes([2; 16]);

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

/// A one-paragraph document holding `text`, written by `user`.
fn document(peer: ambre_core::PeerId, user: Id<User>, text: &str) -> (ProseState, BlockId) {
    let mut state = ProseState::with_peer(peer).expect("a document");
    state.set_user_id(user);
    state.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::parse(format!("user {peer}")).unwrap(),
    );
    let id = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: id,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
    (state, id)
}

/// A second peer holding `from`'s document, signed in as `user`.
/// Each side resolves the other's PeerID to its user, as the Logic thread
/// does for each signed delta it accepts (`AUTHOR-039`).
fn join(from: &mut ProseState, peer: ambre_core::PeerId, user: Id<User>) -> ProseState {
    let mut state = ProseState::with_peer(peer).expect("a document");
    state.set_user_id(user);
    state
        .import_snapshot(&from.export_snapshot())
        .expect("the seed imports");
    let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
    state.admit_signer(from.peer, from.my_user_id, nonce);
    from.admit_signer(peer, Some(user), nonce);
    state
}

fn send(from: &mut ProseState, to: &mut ProseState, command: ProseCommand) -> ProseOutcome {
    let outcome = from.handle_command(command);
    if let Some(delta) = &outcome.update {
        to.apply_remote(delta);
    }
    outcome
}

fn open(state: &mut ProseState, block: BlockId, range: (u32, u32), text: &str) -> Id<Comment> {
    let before: Vec<Id<Comment>> = state.comments().iter().map(|t| t.comment_id).collect();
    state.handle_command(ProseCommand::AddComment {
        block_id: block,
        range: index::Span::<DocChar>::new(
            Pos::<DocChar>::new(range.0),
            Pos::<DocChar>::new(range.1),
        ),
        text: text.to_owned(),
        now: Instant::<Authored>::new(10),
    });
    state
        .comments()
        .into_iter()
        .map(|t| t.comment_id)
        .find(|id| !before.contains(id))
        .expect("a new thread")
}

fn thread(state: &ProseState, id: Id<Comment>) -> CommentThread {
    state
        .comments()
        .into_iter()
        .find(|t| t.comment_id == id)
        .expect("the thread")
}

fn span(state: &ProseState, id: Id<Comment>) -> (u32, u32) {
    let t = thread(state, id);
    (t.anchor_start.get(), t.anchor_end.get())
}

fn reply(
    state: &mut ProseState,
    id: Id<Comment>,
    text: &str,
    now: Instant<Authored>,
) -> ProseOutcome {
    state.handle_command(ProseCommand::ReplyToComment {
        comment_id: id,
        text: text.to_owned(),
        now,
    })
}

fn texts(state: &ProseState, id: Id<Comment>) -> Vec<String> {
    thread(state, id)
        .replies
        .into_iter()
        .map(|r| r.text)
        .collect()
}

fn cache(state: &ProseState, id: Id<Comment>) -> Option<Span> {
    comment::entry(&state.doc, &state.roots, &id).and_then(|entry| comment::cached(&entry))
}

/// Opening a thread writes one entry, and a mark over the range and no
/// character outside it (`PROSE-FEAT-188`).
#[test]
fn a_thread_marks_its_range_and_no_character_outside_it() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello brave world");
    let id = open(&mut state, block, (6, 11), "Why brave?");
    let runs: Vec<(u32, u32)> =
        comment::runs(&state.doc, &comment::text_blocks(&state.doc, &state.roots))
            .into_iter()
            .filter(|(thread, _)| *thread == id)
            .map(|(_, s)| (s.start.get(), s.end.get()))
            .collect();
    assert_eq!(runs, vec![(6, 11)]);
    assert_eq!(comment::all(&state.doc, &state.roots), vec![id]);
    let t = thread(&state, id);
    assert_eq!(t.anchor_block, Some(block));
    assert_eq!(
        (t.orphaned, t.resolved),
        (
            crate::message::AnchorState::Anchored,
            ambre_core::ThreadState::Open
        )
    );
    assert_eq!(texts(&state, id), vec!["Why brave?".to_owned()]);
}

/// `PROSE-FEAT-502`: each comment command answers the threads as the document
/// holds them once it ran, so its author sees what they just did.
#[test]
fn each_command_answers_the_threads_it_leaves() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "the quick fox");
    let now = Instant::<Authored>::new(10);
    let range = index::Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(3));
    let mut run = |command: &dyn Fn(Option<CommentThread>) -> ProseCommand| {
        let command = command(alice.comments().pop());
        let outcome = alice.handle_command(command.clone());
        let answered = outcome.display.iter().find_map(|event| match event {
            ProseEvent::CommentsUpdated { threads } => Some(threads.clone()),
            _ => None,
        });
        assert_eq!(answered, Some(alice.comments()), "{command:?}");
    };
    run(&|_| ProseCommand::AddComment {
        block_id: block,
        range,
        text: "why".to_owned(),
        now,
    });
    run(&|thread| ProseCommand::ReplyToComment {
        comment_id: thread.expect("a thread").comment_id,
        text: "because".to_owned(),
        now,
    });
    run(&|thread| {
        let thread = thread.expect("a thread");
        ProseCommand::EditCommentReply {
            comment_id: thread.comment_id,
            reply_id: thread.replies[1].reply_id,
            new_text: "it is quick".to_owned(),
            now,
        }
    });
    run(&|thread| ProseCommand::ResolveComment {
        comment_id: thread.expect("a thread").comment_id,
    });
    run(&|thread| ProseCommand::DeleteComment {
        comment_id: thread.expect("a thread").comment_id,
    });
}

/// Opening a thread leaves the text and every other thread as they were
/// (`PROSE-FEAT-189`).
#[test]
fn opening_a_thread_touches_neither_the_text_nor_another_thread() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello brave world");
    let first = open(&mut state, block, (0, 11), "First.");
    let before = thread(&state, first);
    open(&mut state, block, (6, 17), "Second.");
    assert_eq!(state.text_of(&block).as_deref(), Some("Hello brave world"));
    assert_eq!(thread(&state, first), before);
}

/// A band, an empty range, a range past the text, and a session with no
/// user are refused, and write nothing (`PROSE-FEAT-295`).
#[test]
fn a_thread_is_refused_in_a_band_on_an_empty_range_or_with_no_user() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let add = |state: &mut ProseState, block, range| {
        refusal(&state.handle_command(ProseCommand::AddComment {
            block_id: block,
            range,
            text: "x".to_owned(),
            now: Instant::<Authored>::new(0),
        }))
    };
    assert_eq!(
        add(
            &mut state,
            block,
            index::Span::<DocChar>::from_usize_range(2..2)
        ),
        Some(ProseRefusal::BadRange)
    );
    assert_eq!(
        add(
            &mut state,
            block,
            index::Span::<DocChar>::from_usize_range(2..9)
        ),
        Some(ProseRefusal::BadRange)
    );
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("a header");
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Title".to_owned(),
    });
    assert_eq!(
        add(
            &mut state,
            header,
            index::Span::<DocChar>::from_usize_range(0..2)
        ),
        Some(ProseRefusal::CommentInBand)
    );
    let mut anonymous = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
    let root = anonymous.root_blocks()[0];
    anonymous.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "Hello".to_owned(),
    });
    assert_eq!(
        add(
            &mut anonymous,
            root,
            index::Span::<DocChar>::from_usize_range(0..2)
        ),
        Some(ProseRefusal::NoIdentity)
    );
    assert!(state.comments().is_empty() && anonymous.comments().is_empty());
}

/// The author is the session's, never the command's: the command carries
/// none (`PROSE-FEAT-077`).
#[test]
fn the_author_is_stamped_from_the_session() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut state, block, (0, 5), "Mine.");
    let head = thread(&state, id).replies.remove(0);
    assert_eq!(head.user_id, ALICE);
    assert_eq!(head.author.unwrap().as_str(), "user 1");
    assert_eq!(head.created_at, Instant::<Authored>::new(10));
}

/// A reply lands last, in the list's order and not the stamp's
/// (`PROSE-FEAT-190`, `PROSE-FEAT-186`).
#[test]
fn a_reply_lands_last_whatever_its_stamp() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut state, block, (0, 5), "One.");
    reply(&mut state, id, "Two.", Instant::<Authored>::new(5));
    reply(&mut state, id, "Three.", Instant::<Authored>::new(1));
    assert_eq!(texts(&state, id), vec!["One.", "Two.", "Three."]);
}

/// A reply to a closed thread reopens it (`PROSE-FEAT-079`).
#[test]
fn a_reply_reopens_a_resolved_thread() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut state, block, (0, 5), "One.");
    state.handle_command(ProseCommand::ResolveComment { comment_id: id });
    assert_eq!(
        thread(&state, id).resolved,
        ambre_core::ThreadState::Resolved
    );
    reply(&mut state, id, "Two.", Instant::<Authored>::new(11));
    assert_eq!(thread(&state, id).resolved, ambre_core::ThreadState::Open);
}

/// `PROSE-FEAT-506`: a resolved thread names the member who resolved it, by
/// the name a message of theirs carries. It names nobody once it is open, and
/// nobody for a member who wrote no message.
#[test]
fn a_resolved_thread_names_who_resolved_it() {
    use crate::message::Resolver;
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    let name = Validated::<DisplayName>::parse("Bob").expect("a name");
    bob.set_display_name(name.clone());
    let resolve = ProseCommand::ResolveComment { comment_id: id };
    send(&mut bob, &mut alice, resolve.clone());
    assert_eq!(thread(&bob, id).resolver, Some(Resolver::Me));
    assert_eq!(thread(&alice, id).resolver, None, "no message, no name");

    let now = Instant::<Authored>::new(11);
    let outcome = reply(&mut bob, id, "Two.", now);
    alice.apply_remote(&outcome.update.expect("a delta"));
    assert_eq!(thread(&alice, id).resolver, None, "a reply reopens it");
    send(&mut bob, &mut alice, resolve);
    assert_eq!(thread(&alice, id).resolver, Some(Resolver::Another(name)));
}

/// A reply moves no mark, rewrites no earlier reply and touches no other
/// thread (`PROSE-FEAT-191`).
#[test]
fn a_reply_touches_nothing_but_its_own_list() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello world");
    let id = open(&mut state, block, (0, 5), "One.");
    let other = open(&mut state, block, (6, 11), "Other.");
    let before = thread(&state, other);
    reply(&mut state, id, "Two.", Instant::<Authored>::new(11));
    assert_eq!(span(&state, id), (0, 5));
    assert_eq!(texts(&state, id)[0], "One.");
    assert_eq!(thread(&state, other), before);
}

/// Resolving closes, reopening opens with no reply added, and neither
/// touches a span or a reply (`PROSE-FEAT-192`, `PROSE-FEAT-193`,
/// `PROSE-FEAT-194`).
#[test]
fn resolving_and_reopening_flip_the_flag_alone() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello world");
    let id = open(&mut state, block, (0, 5), "One.");
    let other = open(&mut state, block, (3, 11), "Other.");
    let before = thread(&state, other);
    state.handle_command(ProseCommand::ResolveComment { comment_id: id });
    assert_eq!(
        thread(&state, id).resolved,
        ambre_core::ThreadState::Resolved
    );
    state.handle_command(ProseCommand::ReopenComment { comment_id: id });
    let t = thread(&state, id);
    assert_eq!(t.resolved, ambre_core::ThreadState::Open);
    assert_eq!(texts(&state, id), vec!["One."]);
    assert_eq!(
        (t.anchor_start, t.anchor_end),
        (Pos::<DocChar>::ZERO, Pos::<DocChar>::new(5))
    );
    assert_eq!(thread(&state, other), before);
}

/// A thread is everyone's: another member resolves, reopens and deletes
/// it (`PROSE-FEAT-187`).
#[test]
fn another_member_may_close_reopen_and_delete_a_thread() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "Mine.");
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    for command in [
        ProseCommand::ResolveComment { comment_id: id },
        ProseCommand::ReopenComment { comment_id: id },
        ProseCommand::DeleteComment { comment_id: id },
    ] {
        assert_eq!(refusal(&bob.handle_command(command)), None);
    }
    assert!(bob.comments().is_empty());
}

/// Editing a reply rewrites its text in place, its author's alone, and
/// leaves the flag, the mark and the stamp (`PROSE-FEAT-195`,
/// `PROSE-FEAT-080`, `PROSE-FEAT-196`). It says when (`PROSE-FEAT-514`).
#[test]
fn a_reply_is_edited_in_place_by_its_author_alone() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    reply(&mut alice, id, "Two.", Instant::<Authored>::new(11));
    alice.handle_command(ProseCommand::ResolveComment { comment_id: id });
    let second = thread(&alice, id).replies[1].reply_id;
    let edit = |text: &str| ProseCommand::EditCommentReply {
        comment_id: id,
        reply_id: second,
        new_text: text.to_owned(),
        now: Instant::<Authored>::new(20),
    };
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    assert_eq!(
        refusal(&bob.handle_command(edit("Forged."))),
        Some(ProseRefusal::NotYourReply)
    );
    assert_eq!(texts(&bob, id), vec!["One.", "Two."]);
    alice.handle_command(edit("Two."));
    let same = thread(&alice, id);
    assert_eq!(
        same.replies[1].edited_at, None,
        "a text sent back as it was is no correction"
    );
    alice.handle_command(edit("Deux."));
    let t = thread(&alice, id);
    assert_eq!(texts(&alice, id), vec!["One.", "Deux."]);
    assert_eq!(t.resolved, ambre_core::ThreadState::Resolved);
    assert_eq!(
        (t.anchor_start, t.anchor_end),
        (Pos::<DocChar>::ZERO, Pos::<DocChar>::new(5))
    );
    assert_eq!(t.replies[1].user_id, ALICE);
    assert_eq!(t.replies[1].created_at, Instant::<Authored>::new(11));
    assert_eq!(
        t.replies[1].edited_at,
        Some(Instant::<Authored>::new(20)),
        "the corrected reply says when"
    );
    assert_eq!(t.replies[0].edited_at, None, "and the other says nothing");
    let read = join(&mut alice, ambre_core::PeerId::new(3), BOB);
    assert_eq!(
        thread(&read, id).replies[1].edited_at,
        Some(Instant::<Authored>::new(20)),
        "another member reads the same"
    );
}

/// Deleting a reply takes it out and keeps the order around it, its
/// author's alone, and leaves the mark and the flag (`PROSE-FEAT-197`,
/// `PROSE-FEAT-198`, `PROSE-FEAT-199`).
#[test]
fn a_reply_is_deleted_by_its_author_alone() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    for (text, at) in [("Two.", 11), ("Three.", 12)] {
        reply(&mut alice, id, text, Instant::<Authored>::new(at));
    }
    alice.handle_command(ProseCommand::ResolveComment { comment_id: id });
    let second = thread(&alice, id).replies[1].reply_id;
    let delete = ProseCommand::DeleteReply {
        comment_id: id,
        reply_id: second,
    };
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    assert_eq!(
        refusal(&bob.handle_command(delete.clone())),
        Some(ProseRefusal::NotYourReply)
    );
    alice.handle_command(delete);
    let t = thread(&alice, id);
    assert_eq!(texts(&alice, id), vec!["One.", "Three."]);
    assert_eq!(t.resolved, ambre_core::ThreadState::Resolved);
    assert_eq!(
        (t.anchor_start, t.anchor_end),
        (Pos::<DocChar>::ZERO, Pos::<DocChar>::new(5))
    );
}

/// Deleting the opening reply deletes the thread (`PROSE-FEAT-081`).
#[test]
fn deleting_the_head_deletes_the_thread() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut state, block, (0, 5), "One.");
    reply(&mut state, id, "Two.", Instant::<Authored>::new(11));
    let head = thread(&state, id).replies[0].reply_id;
    state.handle_command(ProseCommand::DeleteReply {
        comment_id: id,
        reply_id: head,
    });
    assert!(state.comments().is_empty());
    assert!(comment::runs(&state.doc, &comment::text_blocks(&state.doc, &state.roots)).is_empty());
}

/// Deleting a thread removes its entry and its mark, leaves the text, and
/// leaves another thread over the same characters whole
/// (`PROSE-FEAT-200`, `PROSE-FEAT-279`, `PROSE-FEAT-201`).
#[test]
fn deleting_a_thread_leaves_the_text_and_the_thread_beside_it() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello brave world");
    let gone = open(&mut state, block, (0, 11), "Gone.");
    let kept = open(&mut state, block, (6, 17), "Kept.");
    state.handle_command(ProseCommand::DeleteComment { comment_id: gone });
    assert_eq!(comment::all(&state.doc, &state.roots), vec![kept]);
    assert_eq!(span(&state, kept), (6, 17));
    assert_eq!(
        thread(&state, kept).orphaned,
        crate::message::AnchorState::Anchored
    );
    assert_eq!(state.text_of(&block).as_deref(), Some("Hello brave world"));
    assert!(
        comment::runs(&state.doc, &comment::text_blocks(&state.doc, &state.roots))
            .iter()
            .all(|(thread, _)| *thread == kept)
    );
}

/// The cache follows the mark on an edit to the block, and the mark wins
/// a cache that disagrees (`PROSE-FEAT-076`, `PROSE-FEAT-075`,
/// `PROSE-FEAT-185`).
#[test]
fn the_cache_follows_the_mark_and_never_overrules_it() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello world");
    let id = open(&mut state, block, (6, 11), "World.");
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Oh, ".to_owned(),
    });
    let moved = Span {
        block: crate::logic::outcome::tree_id(block),
        start: Pos::<DocChar>::new(10),
        end: Pos::<DocChar>::new(15),
    };
    assert_eq!(cache(&state, id), Some(moved));
    assert_eq!(span(&state, id), (10, 15));
    let entry = comment::entry(&state.doc, &state.roots, &id).expect("the entry");
    entry
        .insert(document::AnnotKey::AnchorStart, 0_i64)
        .expect("a write");
    assert_eq!(span(&state, id), (10, 15), "the mark wins");
}

/// Deleting the whole range keeps the thread, orphaned, at the last place
/// its mark held, with its flag and replies (`PROSE-FEAT-202`,
/// `PROSE-FEAT-203`, `PROSE-FEAT-204`).
#[test]
fn deleting_the_range_orphans_the_thread_where_it_last_was() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello brave world");
    let id = open(&mut state, block, (6, 11), "Brave?");
    let other = open(&mut state, block, (12, 17), "World.");
    state.handle_command(ProseCommand::ResolveComment { comment_id: id });
    let before = thread(&state, other);
    state.handle_command(ProseCommand::DeleteText {
        block_id: block,
        range: index::Span::<DocChar>::from_usize_range(5..11),
    });
    let t = thread(&state, id);
    assert_eq!(t.orphaned, crate::message::AnchorState::Orphaned);
    assert_eq!(t.resolved, ambre_core::ThreadState::Resolved);
    assert_eq!(texts(&state, id), vec!["Brave?"]);
    assert_eq!(
        (t.anchor_start, t.anchor_end),
        (Pos::<DocChar>::new(6), Pos::<DocChar>::new(11))
    );
    assert_eq!(span(&state, other), (6, 11));
    assert_eq!(thread(&state, other).replies, before.replies);
}

/// An edit, a reply and a remote delta leave the thread's identity
/// (`PROSE-FEAT-001`).
#[test]
fn a_thread_keeps_its_identity_through_edits_and_peers() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    send(
        &mut alice,
        &mut bob,
        ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "Oh ".to_owned(),
        },
    );
    send(
        &mut bob,
        &mut alice,
        ProseCommand::ReplyToComment {
            comment_id: id,
            text: "Two.".to_owned(),
            now: Instant::<Authored>::new(11),
        },
    );
    let ids = |state: &ProseState| -> Vec<Id<Comment>> {
        state.comments().iter().map(|t| t.comment_id).collect()
    };
    assert_eq!(ids(&alice), vec![id]);
    assert_eq!(ids(&bob), vec![id]);
}

/// Two peers commenting over shared characters at once keep two threads,
/// each on its own span; resolving one leaves the other's span
/// (`PROSE-FEAT-078`).
#[test]
fn two_threads_over_shared_characters_keep_their_own_spans() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello brave world");
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    let mine = alice.handle_command(ProseCommand::AddComment {
        block_id: block,
        range: index::Span::<DocChar>::from_usize_range(0..11),
        text: "Alice.".to_owned(),
        now: Instant::<Authored>::new(1),
    });
    let theirs = bob.handle_command(ProseCommand::AddComment {
        block_id: block,
        range: index::Span::<DocChar>::from_usize_range(6..17),
        text: "Bob.".to_owned(),
        now: Instant::<Authored>::new(1),
    });
    bob.apply_remote(&mine.update.expect("a delta"));
    alice.apply_remote(&theirs.update.expect("a delta"));
    let spans = |state: &ProseState| -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = state
            .comments()
            .iter()
            .map(|t| (t.anchor_start.get(), t.anchor_end.get()))
            .collect();
        out.sort_unstable();
        out
    };
    assert_eq!(spans(&alice), vec![(0, 11), (6, 17)]);
    assert_eq!(spans(&bob), spans(&alice));
    let alices = alice
        .comments()
        .into_iter()
        .find(|t| t.anchor_start == Pos::<DocChar>::ZERO)
        .expect("Alice's thread")
        .comment_id;
    send(
        &mut alice,
        &mut bob,
        ProseCommand::ResolveComment { comment_id: alices },
    );
    assert_eq!(spans(&bob), vec![(0, 11), (6, 17)]);
}

/// `Ctrl+Z` retracts the typing and never the comment
/// (`PROSE-FEAT-296`).
#[test]
fn an_undo_never_retracts_a_comment() {
    let (mut state, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut state, block, (0, 5), "One.");
    reply(&mut state, id, "Two.", Instant::<Authored>::new(11));
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state, id), vec!["One.", "Two."]);
    assert_eq!(state.text_of(&block).as_deref(), Some(""));
    assert_eq!(
        thread(&state, id).orphaned,
        crate::message::AnchorState::Orphaned,
        "the undone text took the mark"
    );
}

/// A reply that races the deletion of its thread is lost, on both peers
/// alike (`PROSE-FEAT-297`).
#[test]
fn a_reply_racing_the_deletion_of_its_thread_is_lost() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    let head = thread(&alice, id).replies[0].reply_id;
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    let deleted = alice.handle_command(ProseCommand::DeleteReply {
        comment_id: id,
        reply_id: head,
    });
    let replied = reply(&mut bob, id, "Two.", Instant::<Authored>::new(11));
    bob.apply_remote(&deleted.update.expect("a delta"));
    alice.apply_remote(&replied.update.expect("a delta"));
    assert!(alice.comments().is_empty());
    assert!(bob.comments().is_empty());
}

proptest! {
    /// Whatever two peers type and delete around it, a thread ends on
    /// the text it was opened on, or orphaned. It never lands on other
    /// text, and both peers agree (`PROSE-FEAT-009`).
    #[test]
    fn a_thread_stays_on_its_text_under_concurrent_edits(
        edits in proptest::collection::vec((any::<bool>(), any::<bool>(), 0_u32..40, 1_u32..4), 1..12)
    ) {
        let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "aaaa bbbb cccc");
        let id = open(&mut alice, block, (5, 9), "On b.");
        let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
        let mut pending: Vec<(bool, ambre_core::Payload<ambre_core::DeltaBytes>)> = Vec::new();
        for (by_alice, insert, at, len) in edits {
            let state = if by_alice { &mut alice } else { &mut bob };
            let body = state.text_of(&block).unwrap_or_default().chars().count() as u32;
            let command = if insert || body == 0 {
                ProseCommand::InsertText {
                    block_id: block,
                    pos: Pos::<DocChar>::new(at.min(body)),
                    text: "x".repeat(len as usize),
                }
            } else {
                let start = at.min(body - 1);
                ProseCommand::DeleteText {
                    block_id: block,
                    range: index::Span::<DocChar>::new(Pos::<DocChar>::new(start), Pos::<DocChar>::new((start + len).min(body))),
                }
            };
            if let Some(delta) = state.handle_command(command).update {
                pending.push((by_alice, delta));
            }
        }
        for (by_alice, delta) in pending {
            let other = if by_alice { &mut bob } else { &mut alice };
            other.apply_remote(&delta);
        }
        let (here, there) = (thread(&alice, id), thread(&bob, id));
        let whole = alice.text_of(&block).unwrap_or_default();
        let left = whole.chars().filter(|c| *c == 'b').count();
        prop_assert_eq!(here.orphaned, there.orphaned);
        // A thread is orphaned only once its text is gone. It may outlive
        // every `b` when a peer typed inside the passage meanwhile.
        prop_assert!(here.orphaned == crate::message::AnchorState::Anchored || left == 0);
        if here.orphaned == crate::message::AnchorState::Anchored {
            prop_assert_eq!(span(&alice, id), span(&bob, id));
            let text: String = whole.chars()
                .skip(here.anchor_start.to_usize())
                .take(here.anchor_end.len_from(here.anchor_start).to_usize())
                .collect();
            // Typing inside the passage joins it, and no text around it
            // ever does.
            prop_assert!(text.chars().all(|c| c == 'b' || c == 'x'), "on {}", text);
            prop_assert_eq!(text.chars().filter(|c| *c == 'b').count(), left);
        }
    }
}

/// What `writer` writes straight into its document, as a peer running other
/// code would, sent to `reader` as one delta.
fn forge(writer: &mut ProseState, reader: &mut ProseState, write: impl FnOnce(&ProseState)) {
    let before = writer.doc.oplog_vv();
    write(writer);
    writer.doc.commit();
    let delta = writer
        .doc
        .export(loro::ExportMode::updates(&before))
        .expect("an export");
    reader.apply_remote(&ambre_core::Payload::<ambre_core::DeltaBytes>::new(delta));
}

/// The reply list of thread `id`, as `state` holds it.
fn reply_list(state: &ProseState, id: Id<Comment>) -> LoroList {
    let entry = comment::entry(&state.doc, &state.roots, &id).expect("the thread");
    comment::replies_of(&entry).expect("a reply list")
}

const MALLORY: Id<User> = Id::from_bytes([3; 16]);

/// `PROSE-FEAT-358`: a reply Mallory writes under Alice's name and
/// identifier reads as no one's, and Alice's own reply still reads as hers.
#[test]
fn a_reply_under_the_name_of_another_member_is_shown_under_no_one() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    let mut mallory = join(&mut alice, ambre_core::PeerId::new(3), MALLORY);
    forge(&mut mallory, &mut alice, |state| {
        let reply = reply_list(state, id)
            .push_container(LoroMap::new())
            .map(document::Fields::<document::ReplyKey>::new)
            .expect("a reply map");
        reply
            .insert(document::ReplyKey::Id, Id::<Reply>::mint().to_hyphenated())
            .expect("an id");
        reply
            .insert(document::ReplyKey::Author, "user 1")
            .expect("a name");
        reply
            .insert(document::ReplyKey::User, ALICE.to_string())
            .expect("a user");
        reply
            .insert_container(document::ReplyKey::Text, LoroText::new())
            .expect("a body")
            .insert(0, "Approved.")
            .expect("a text");
    });
    assert_eq!(texts(&alice, id), vec!["One."]);
    assert_eq!(thread(&alice, id).replies[0].user_id, ALICE);
}

/// `PROSE-FEAT-358`: once Mallory types inside Alice's reply, the reply
/// reads as no one's.
#[test]
fn a_reply_another_member_wrote_inside_is_shown_under_no_one() {
    let (mut alice, block) = document(ambre_core::PeerId::new(1), ALICE, "Hello");
    let id = open(&mut alice, block, (0, 5), "One.");
    let mut mallory = join(&mut alice, ambre_core::PeerId::new(3), MALLORY);
    forge(&mut mallory, &mut alice, |state| {
        let Some(loro::ValueOrContainer::Container(loro::Container::Map(map))) =
            reply_list(state, id).get(0)
        else {
            panic!("Alice's reply");
        };
        let Some(loro::ValueOrContainer::Container(loro::Container::Text(text))) =
            map.get(document::ReplyKey::Text.as_str())
        else {
            panic!("a text body");
        };
        text.insert(0, "Not ").expect("a text");
    });
    assert!(
        texts(&alice, id).is_empty(),
        "a rewritten reply kept a name"
    );
}

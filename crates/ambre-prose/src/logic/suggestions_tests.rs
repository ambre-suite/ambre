use super::*;
use crate::logic::gestures;
use crate::message::{BlockId, ProseEvent, Suggestion, SuggestionChange};
use ambre_core::id::{self, User};
use proptest::prelude::*;

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const BOB: Id<User> = Id::from_bytes([2; 16]);

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

/// A document of one paragraph per text, written by `user` with the
/// mode off.
fn document(
    peer: ambre_core::PeerId,
    user: Id<User>,
    texts: &[&str],
) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(peer).expect("a document");
    state.set_user_id(user);
    state.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::parse(format!("user {peer}")).unwrap(),
    );
    let first = state.root_blocks()[0];
    let mut ids = vec![first];
    for _ in texts.iter().skip(1) {
        let last = *ids.last().expect("a block");
        let at = state.text_of(&last).unwrap_or_default().chars().count() as u32;
        let outcome = state.handle_command(ProseCommand::SplitBlock {
            block_id: last,
            pos: Pos::<DocChar>::new(at),
        });
        let new = outcome
            .display
            .iter()
            .find_map(|e| match e {
                ProseEvent::BlockSplit { new_block, .. } => Some(*new_block),
                _ => None,
            })
            .expect("a split");
        ids.push(new);
    }
    for (id, text) in ids.iter().zip(texts) {
        state.handle_command(ProseCommand::InsertText {
            block_id: *id,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    (state, ids)
}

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

fn suggest(state: &mut ProseState) {
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
}

fn type_at(state: &mut ProseState, block: BlockId, pos: Pos<DocChar>, text: &str) -> ProseOutcome {
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos,
        text: text.to_owned(),
    })
}

fn delete(state: &mut ProseState, block: BlockId, range: (u32, u32)) -> ProseOutcome {
    state.handle_command(ProseCommand::DeleteText {
        block_id: block,
        range: Span::<DocChar>::new(Pos::<DocChar>::new(range.0), Pos::<DocChar>::new(range.1)),
    })
}

fn text(state: &ProseState, block: BlockId) -> String {
    state.text_of(&block).unwrap_or_default()
}

fn only(state: &ProseState) -> Suggestion {
    let all = state.suggestions();
    assert_eq!(all.len(), 1, "one suggestion in {all:?}");
    all.into_iter().next().expect("one")
}

fn spans(s: &Suggestion) -> Vec<(u32, u32)> {
    s.spans
        .iter()
        .map(|span| (span.start.get(), span.end.get()))
        .collect()
}

fn exchange(a: &mut ProseState, b: &mut ProseState, from_a: &ProseOutcome, from_b: &ProseOutcome) {
    if let Some(delta) = &from_b.update {
        a.apply_remote(delta);
    }
    if let Some(delta) = &from_a.update {
        b.apply_remote(delta);
    }
}

/// Typing while suggesting lands the text, marked as an insertion by the
/// session's user (`PROSE-FEAT-263`, `PROSE-FEAT-265`, `PROSE-FEAT-262`).
#[test]
fn typed_text_becomes_a_suggested_insertion_by_its_author() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(5), " world");
    assert_eq!(text(&state, ids[0]), "Hello world");
    let s = only(&state);
    assert_eq!(s.change(), SuggestionChange::Insertion);
    assert_eq!(s.user_id, ALICE);
    assert_eq!(s.author.clone().unwrap().as_str(), "user 1");
    assert_eq!(spans(&s), vec![(5, 11)]);
}

/// A suggestion is the document's own text under a mark: the block holds
/// one copy of it, and nothing else does (`PROSE-FEAT-257`).
#[test]
fn a_suggestion_is_a_mark_over_the_text_itself() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["ab"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(1), "X");
    assert_eq!(text(&state, ids[0]), "aXb");
    assert_eq!(state.root_blocks().len(), 1);
    let marks = format!("{:?}", state.marks_of(&ids[0]));
    assert!(marks.contains("si:"), "{marks}");
}

/// With the mode off, an edit reaches the text with no mark, and turning
/// it off applies and cancels nothing (`PROSE-FEAT-264`, `PROSE-FEAT-089`).
#[test]
fn turning_the_mode_off_leaves_the_pending_ones_and_marks_nothing_new() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(5), "!");
    let before = state.suggestions();
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Editing,
    });
    assert_eq!(state.suggestions(), before);
    type_at(&mut state, ids[0], Pos::<DocChar>::ZERO, ">");
    assert_eq!(text(&state, ids[0]), ">Hello!");
    assert_eq!(state.suggestions().len(), 1);
    assert_eq!(spans(&only(&state)), vec![(6, 7)]);
}

/// Adjacent keystrokes share one identity, and a keystroke away from the
/// burst starts another (`PROSE-FEAT-086`).
#[test]
fn a_keystroke_away_from_the_burst_starts_a_new_suggestion() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello world"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(5), ",");
    type_at(&mut state, ids[0], Pos::<DocChar>::new(6), " my");
    assert_eq!(state.suggestions().len(), 1);
    type_at(&mut state, ids[0], Pos::<DocChar>::ZERO, ">");
    assert_eq!(state.suggestions().len(), 2);
}

/// Typing inside another peer's suggestion never grows it
/// (`PROSE-FEAT-266`).
#[test]
fn typing_inside_another_suggestion_leaves_its_span_alone() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["ab"]);
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    suggest(&mut alice);
    suggest(&mut bob);
    let typed = type_at(&mut alice, ids[0], Pos::<DocChar>::new(1), "XYZ");
    bob.apply_remote(&typed.update.expect("a delta"));
    type_at(&mut bob, ids[0], Pos::<DocChar>::new(2), "q");
    let all = bob.suggestions();
    let alices = all.iter().find(|s| s.user_id == ALICE).expect("Alice's");
    let bobs = all.iter().find(|s| s.user_id == BOB).expect("Bob's");
    assert_eq!(text(&bob, ids[0]), "aXqYZb");
    assert_eq!(spans(alices), vec![(1, 2), (3, 5)]);
    assert_eq!(spans(bobs), vec![(2, 3)]);
}

/// With the mode off, text typed inside a suggestion is plain text: it
/// joins no suggestion (`PROSE-FEAT-304`).
#[test]
fn plain_typing_inside_a_suggestion_joins_none() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["ab"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(1), "XY");
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Editing,
    });
    type_at(&mut state, ids[0], Pos::<DocChar>::new(2), "q");
    assert_eq!(text(&state, ids[0]), "aXqYb");
    assert_eq!(spans(&only(&state)), vec![(1, 2), (3, 4)]);
    let id = only(&state).suggestion_id;
    state.handle_command(ProseCommand::Suggestion(SuggestionVerdict::Reject {
        suggestion_id: id,
    }));
    assert_eq!(text(&state, ids[0]), "aqb");
}

/// A delete over the caller's own suggested text and over original text
/// is cut in two. The first goes, and the second is marked
/// (`PROSE-FEAT-267`, `PROSE-FEAT-087`, `PROSE-FEAT-088`).
#[test]
fn a_delete_removes_its_own_suggestion_and_marks_the_rest() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(5), "XY");
    delete(&mut state, ids[0], (3, 7));
    assert_eq!(text(&state, ids[0]), "Hello");
    let s = only(&state);
    assert_eq!(s.change(), SuggestionChange::Deletion);
    assert_eq!(spans(&s), vec![(3, 5)]);
}

/// Consecutive backspaces grow one deletion rather than several.
#[test]
fn backspaces_in_a_row_are_one_deletion() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    suggest(&mut state);
    for at in (2..5).rev() {
        delete(&mut state, ids[0], (at, at + 1));
    }
    assert_eq!(spans(&only(&state)), vec![(2, 5)]);
}

/// Deleting another peer's insertion marks it, so the span carries both
/// marks: ownership is read from the entry, never from the position
/// (`PROSE-FEAT-258`, `PROSE-FEAT-260`).
#[test]
fn deleting_another_peers_insertion_marks_it_rather_than_removing_it() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["ab"]);
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    suggest(&mut alice);
    suggest(&mut bob);
    let typed = type_at(&mut alice, ids[0], Pos::<DocChar>::new(1), "XY");
    bob.apply_remote(&typed.update.expect("a delta"));
    delete(&mut bob, ids[0], (1, 3));
    assert_eq!(text(&bob, ids[0]), "aXYb");
    let kinds: Vec<SuggestionChange> = bob.suggestions().iter().map(|s| s.change()).collect();
    assert_eq!(
        kinds,
        vec![SuggestionChange::Insertion, SuggestionChange::Deletion]
    );
    for s in bob.suggestions() {
        assert_eq!(spans(&s), vec![(1, 3)]);
    }
}

/// A delete over text already proposed for deletion leaves that mark as it
/// is (`PROSE-FEAT-268`).
#[test]
fn a_delete_never_takes_over_another_peers_deletion() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["abcd"]);
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    suggest(&mut alice);
    suggest(&mut bob);
    let marked = delete(&mut alice, ids[0], (1, 3));
    bob.apply_remote(&marked.update.expect("a delta"));
    delete(&mut bob, ids[0], (0, 4));
    let all = bob.suggestions();
    let alices = all.iter().find(|s| s.user_id == ALICE).expect("Alice's");
    let bobs = all.iter().find(|s| s.user_id == BOB).expect("Bob's");
    assert_eq!(spans(alices), vec![(1, 3)]);
    assert_eq!(spans(bobs), vec![(0, 1), (3, 4)]);
}

/// A delete across a paragraph break is one suggestion over several
/// spans, and accepting it acts on all of them
/// (`PROSE-FEAT-259`, `PROSE-FEAT-083`).
#[test]
fn a_deletion_across_a_break_is_one_suggestion_and_one_accept() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello", "world"]);
    suggest(&mut state);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(3)),
        focus: (ids[1], Pos::<DocChar>::new(2)),
    });
    let s = only(&state);
    assert_eq!(s.spans.len(), 2);
    assert_eq!(text(&state, ids[0]), "Hello");
    state.handle_command(ProseCommand::Suggestion(SuggestionVerdict::Accept {
        suggestion_id: s.suggestion_id,
    }));
    assert_eq!(text(&state, ids[0]), "Hel");
    assert_eq!(text(&state, ids[1]), "rld");
    assert!(state.suggestions().is_empty());
}

/// Rejecting a deletion across a break restores every span
/// (`PROSE-FEAT-273`, `PROSE-FEAT-272`).
#[test]
fn rejecting_a_deletion_across_a_break_keeps_every_span() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello", "world"]);
    suggest(&mut state);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[1], Pos::<DocChar>::new(2)),
        focus: (ids[0], Pos::<DocChar>::new(3)),
    });
    let id = only(&state).suggestion_id;
    state.handle_command(ProseCommand::Suggestion(SuggestionVerdict::Reject {
        suggestion_id: id,
    }));
    assert_eq!(text(&state, ids[0]), "Hello");
    assert_eq!(text(&state, ids[1]), "world");
    assert!(state.suggestions().is_empty());
    assert!(!format!("{:?}", state.marks_of(&ids[1])).contains("sd:"));
}

/// The four outcomes, each applied twice: the second changes nothing
/// (`PROSE-FEAT-269`, `PROSE-FEAT-270`, `PROSE-FEAT-004`,
/// `PROSE-FEAT-084`, `PROSE-FEAT-274`, `PROSE-FEAT-010`).
#[test]
fn each_outcome_is_the_recorded_change_and_idempotent() {
    let cases = [
        (true, true, "Hello world"),
        (true, false, "Hello"),
        (false, true, "Hel"),
        (false, false, "Hello"),
    ];
    for (insertion, accept, expected) in cases {
        let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
        suggest(&mut state);
        if insertion {
            type_at(&mut state, ids[0], Pos::<DocChar>::new(5), " world");
        } else {
            delete(&mut state, ids[0], (3, 5));
        }
        let id = only(&state).suggestion_id;
        let command = || {
            if accept {
                ProseCommand::Suggestion(SuggestionVerdict::Accept { suggestion_id: id })
            } else {
                ProseCommand::Suggestion(SuggestionVerdict::Reject { suggestion_id: id })
            }
        };
        state.handle_command(command());
        assert_eq!(text(&state, ids[0]), expected);
        assert!(state.suggestions().is_empty());
        let again = state.handle_command(command());
        assert!(again.update.is_none(), "a second resolve writes nothing");
        assert_eq!(text(&state, ids[0]), expected);
        let marks = format!("{:?}", state.marks_of(&ids[0]));
        assert!(!marks.contains("si:") && !marks.contains("sd:"), "{marks}");
    }
}

/// Resolving one suggestion leaves another over the same text
/// untouched (`PROSE-FEAT-271`, `PROSE-FEAT-275`).
#[test]
fn resolving_one_suggestion_leaves_the_other_one_its_span() {
    for accept in [true, false] {
        let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["abcd"]);
        let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
        suggest(&mut alice);
        suggest(&mut bob);
        let a = delete(&mut alice, ids[0], (0, 1));
        let b = delete(&mut bob, ids[0], (2, 4));
        exchange(&mut alice, &mut bob, &a, &b);
        let alices = alice
            .suggestions()
            .into_iter()
            .find(|s| s.user_id == ALICE)
            .expect("Alice's")
            .suggestion_id;
        alice.handle_command(if accept {
            ProseCommand::Suggestion(SuggestionVerdict::Accept {
                suggestion_id: alices,
            })
        } else {
            ProseCommand::Suggestion(SuggestionVerdict::Reject {
                suggestion_id: alices,
            })
        });
        let left = only(&alice);
        assert_eq!(left.user_id, BOB);
        let shift = u32::from(accept);
        assert_eq!(spans(&left), vec![(2 - shift, 4 - shift)]);
    }
}

/// A verdict answers the suggestions that are left, each with its author.
#[test]
fn a_verdict_answers_the_suggestions_it_leaves() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["the quick fox"]);
    let block = ids[0];
    suggest(&mut state);
    type_at(&mut state, block, Pos::<DocChar>::ZERO, "see ");
    delete(&mut state, block, (8, 13));
    let first = state.suggestions()[0].suggestion_id;
    for verdict in [
        SuggestionVerdict::Accept {
            suggestion_id: first,
        },
        SuggestionVerdict::RejectAll,
    ] {
        let outcome = state.handle_command(ProseCommand::Suggestion(verdict));
        let answered = outcome.display.iter().find_map(|event| match event {
            ProseEvent::SuggestionsUpdated { suggestions, .. } => Some(suggestions.clone()),
            _ => None,
        });
        assert_eq!(answered, Some(state.suggestions()), "{verdict:?}");
    }
    assert!(state.suggestions().is_empty());
}

/// A span carrying both marks loses its text when the insertion is
/// rejected, or when the deletion is accepted.
#[test]
fn a_span_under_both_marks_goes_when_either_side_removes_it() {
    for (resolve_insertion, accept) in [(true, false), (false, true)] {
        let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["ab"]);
        let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
        suggest(&mut alice);
        suggest(&mut bob);
        let typed = type_at(&mut alice, ids[0], Pos::<DocChar>::new(1), "XY");
        bob.apply_remote(&typed.update.expect("a delta"));
        delete(&mut bob, ids[0], (1, 3));
        let kind = if resolve_insertion {
            SuggestionChange::Insertion
        } else {
            SuggestionChange::Deletion
        };
        let id = bob
            .suggestions()
            .into_iter()
            .find(|s| s.change() == kind)
            .expect("the suggestion")
            .suggestion_id;
        bob.handle_command(if accept {
            ProseCommand::Suggestion(SuggestionVerdict::Accept { suggestion_id: id })
        } else {
            ProseCommand::Suggestion(SuggestionVerdict::Reject { suggestion_id: id })
        });
        assert_eq!(text(&bob, ids[0]), "ab");
    }
}

/// Accept-all and reject-all resolve each pending suggestion as its own
/// command would, and touch no other text
/// (`PROSE-FEAT-276`, `PROSE-FEAT-277`).
#[test]
fn resolving_all_is_each_resolved_alone() {
    for accept in [true, false] {
        let build = || {
            let (mut state, ids) = document(
                ambre_core::PeerId::new(1),
                ALICE,
                &["one two three", "four"],
            );
            suggest(&mut state);
            type_at(&mut state, ids[0], Pos::<DocChar>::ZERO, ">");
            delete(&mut state, ids[0], (5, 8));
            type_at(&mut state, ids[1], Pos::<DocChar>::new(4), "!");
            (state, ids)
        };
        let (mut all, ids) = build();
        all.handle_command(if accept {
            ProseCommand::Suggestion(SuggestionVerdict::AcceptAll)
        } else {
            ProseCommand::Suggestion(SuggestionVerdict::RejectAll)
        });
        let (mut each, _) = build();
        for s in each.suggestions() {
            each.handle_command(if accept {
                ProseCommand::Suggestion(SuggestionVerdict::Accept {
                    suggestion_id: s.suggestion_id,
                })
            } else {
                ProseCommand::Suggestion(SuggestionVerdict::Reject {
                    suggestion_id: s.suggestion_id,
                })
            });
        }
        for id in &ids {
            assert_eq!(text(&all, *id), text(&each, *id));
        }
        let expected = if accept {
            [">one  three", "four!"]
        } else {
            ["one two three", "four"]
        };
        assert_eq!([text(&all, ids[0]), text(&all, ids[1])], expected);
        assert!(all.suggestions().is_empty());
    }
}

/// A suggestion keeps its identity across a remote delta and a peer's
/// edit inside it (`PROSE-FEAT-082`).
#[test]
fn a_suggestion_keeps_its_identity_on_every_peer() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
    suggest(&mut alice);
    let typed = type_at(&mut alice, ids[0], Pos::<DocChar>::new(5), " world");
    bob.apply_remote(&typed.update.expect("a delta"));
    let id = only(&alice).suggestion_id;
    assert_eq!(only(&bob).suggestion_id, id);
    let edit = type_at(&mut bob, ids[0], Pos::<DocChar>::ZERO, ">");
    alice.apply_remote(&edit.update.expect("a delta"));
    assert_eq!(only(&alice).suggestion_id, id);
}

/// One peer accepts while the other rejects the same suggestion: both end
/// on one document, the change applied whole or not at all
/// (`PROSE-FEAT-011`).
#[test]
fn a_concurrent_accept_and_reject_converge_on_one_outcome() {
    for insertion in [true, false] {
        let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
        suggest(&mut alice);
        if insertion {
            type_at(&mut alice, ids[0], Pos::<DocChar>::new(5), " world");
        } else {
            delete(&mut alice, ids[0], (1, 4));
        }
        let mut bob = join(&mut alice, ambre_core::PeerId::new(2), BOB);
        let id = only(&alice).suggestion_id;
        let a = alice.handle_command(ProseCommand::Suggestion(SuggestionVerdict::Accept {
            suggestion_id: id,
        }));
        let b = bob.handle_command(ProseCommand::Suggestion(SuggestionVerdict::Reject {
            suggestion_id: id,
        }));
        exchange(&mut alice, &mut bob, &a, &b);
        assert_eq!(text(&alice, ids[0]), text(&bob, ids[0]));
        let expected = if insertion { "Hello" } else { "Ho" };
        assert_eq!(text(&alice, ids[0]), expected, "the removal wins");
        assert!(alice.suggestions().is_empty() && bob.suggestions().is_empty());
    }
}

/// Structure and format commands wait for the mode to be off.
#[test]
fn a_structure_command_is_refused_while_suggesting() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    suggest(&mut state);
    for command in [
        ProseCommand::SplitBlock {
            block_id: ids[0],
            pos: Pos::<DocChar>::new(2),
        },
        gestures::mark(
            ids[0],
            Span::<DocChar>::from_usize_range(0..2),
            "b".into(),
            None,
        ),
    ] {
        let outcome = state.handle_command(command);
        assert_eq!(refusal(&outcome), Some(ProseRefusal::NotWhileSuggesting));
    }
    assert_eq!(state.root_blocks().len(), 1);
}

/// `PROSE-FEAT-456`: a marker typed while suggesting is suggested text. The
/// paragraph stays one, and no refusal shows.
#[test]
fn a_typed_marker_stays_text_while_suggesting() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &[""]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::ZERO, "- ");
    let outcome = state.handle_command(ProseCommand::StartTypedList {
        block_id: ids[0],
        marker: crate::message::TypedMarker::Hyphen,
    });
    assert!(outcome.display.is_empty() && outcome.update.is_none());
    assert_eq!(text(&state, ids[0]), "- ");
    assert_eq!(
        state.block_type_of(&ids[0]),
        Some(crate::message::BlockType::Paragraph)
    );
    assert_eq!(state.suggestions().len(), 1);
}

/// A session with no user cannot suggest: an edit it made would name no
/// author (`PROSE-FEAT-262`).
#[test]
fn a_session_with_no_user_cannot_suggest() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let outcome = state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::NoIdentity));
    assert!(!state.is_suggesting());
}

/// One undo takes back the text, its mark and its entry together.
#[test]
fn an_undo_takes_back_the_whole_suggestion() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    suggest(&mut state);
    type_at(&mut state, ids[0], Pos::<DocChar>::new(5), "!");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(text(&state, ids[0]), "Hello");
    assert!(state.suggestions().is_empty());
    assert!(
        crate::logic::document::suggest::entry(
            &state.doc,
            &state.roots,
            &Id::<id::Suggestion>::mint()
        )
        .is_none()
    );
    assert_eq!(document::annots(&state.doc).len(), 0);
}

proptest! {
    /// Type and delete in any order while suggesting, then accept all.
    /// The text is what plain edits would have left, and no suggestion
    /// mark stays behind (`PROSE-FEAT-010`).
    #[test]
    fn accepting_everything_is_the_edits_made_plainly(
        edits in proptest::collection::vec((any::<bool>(), 0_u32..20, 1_u32..4), 1..16)
    ) {
        let (mut tracked, ids) = document(ambre_core::PeerId::new(1), ALICE, &["abcdefghij"]);
        let (mut plain, plain_ids) = document(ambre_core::PeerId::new(1), ALICE, &["abcdefghij"]);
        suggest(&mut tracked);
        for (insert, at, len) in edits {
            // The tracked text still holds what it proposes to delete, so
            // positions are taken on the plain text and mapped over.
            let visible = visible_positions(&tracked, ids[0]);
            let body = visible.len() as u32;
            if insert || body == 0 {
                let at = at.min(body);
                let real = visible.get(at as usize).copied()
                    .unwrap_or_else(|| text(&tracked, ids[0]).chars().count() as u32);
                let typed = "x".repeat(len as usize);
                type_at(&mut tracked, ids[0], Pos::<DocChar>::new(real), &typed);
                type_at(&mut plain, plain_ids[0], Pos::<DocChar>::new(at), &typed);
            } else {
                let start = at.min(body - 1);
                let end = (start + 1).min(body);
                let real = visible[start as usize];
                delete(&mut tracked, ids[0], (real, real + 1));
                delete(&mut plain, plain_ids[0], (start, end));
            }
        }
        tracked.handle_command(ProseCommand::Suggestion(SuggestionVerdict::AcceptAll));
        prop_assert_eq!(text(&tracked, ids[0]), text(&plain, plain_ids[0]));
        let marks = format!("{:?}", tracked.marks_of(&ids[0]));
        prop_assert!(!marks.contains("si:") && !marks.contains("sd:"), "{}", marks);
    }
}

/// The offsets of the characters no deletion covers, in order.
fn visible_positions(state: &ProseState, block: BlockId) -> Vec<u32> {
    crate::logic::document::suggest::runs(
        &state.doc,
        &crate::logic::outcome::tree_id(block),
        Pos::<DocChar>::ZERO,
        Pos::<DocChar>::MAX,
    )
    .into_iter()
    .filter(|run| {
        run.marks
            .iter()
            .all(|(kind, _)| *kind != SuggestionKind::Deletion)
    })
    .flat_map(|run| run.start.get()..run.end.get())
    .collect()
}

const MALLORY: Id<User> = Id::from_bytes([3; 16]);

/// `PROSE-FEAT-359`: a suggestion whose entry Mallory rewrote to name Alice
/// is no one's. Alice's delete over its text marks the text, and never
/// takes it out as a withdrawal of her own suggestion.
#[test]
fn a_suggestion_rewritten_to_name_another_member_is_no_ones() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), ALICE, &["Hello"]);
    let mut mallory = join(&mut alice, ambre_core::PeerId::new(3), MALLORY);
    suggest(&mut mallory);
    let typed = type_at(&mut mallory, ids[0], Pos::<DocChar>::new(5), " world");
    alice.apply_remote(&typed.update.expect("a delta"));
    let id = only(&alice).suggestion_id;
    let before = mallory.doc.oplog_vv();
    crate::logic::document::suggest::entry(&mallory.doc, &mallory.roots, &id)
        .expect("the entry")
        .insert(crate::logic::document::AnnotKey::User, ALICE.to_string())
        .expect("a rewrite");
    mallory.doc.commit();
    let rewrite = mallory
        .doc
        .export(loro::ExportMode::updates(&before))
        .expect("an export");
    alice.apply_remote(&ambre_core::Payload::<ambre_core::DeltaBytes>::new(rewrite));
    assert!(
        alice.suggestions().is_empty(),
        "a rewritten entry kept an owner"
    );
    suggest(&mut alice);
    delete(&mut alice, ids[0], (5, 11));
    assert_eq!(text(&alice, ids[0]), "Hello world");
}

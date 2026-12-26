use super::*;
use crate::message::DocChar;
use ambre_core::index::Pos;
use ambre_core::{Authored, Instant};

fn message(owner: ReplyOwner, text: &str) -> CommentReply {
    CommentReply {
        reply_id: Id::<Reply>::mint(),
        author: None,
        user_id: Id::<User>::from_bytes([u8::from(owner == ReplyOwner::Me); 16]),
        owner,
        created_at: Instant::<Authored>::new(0),
        edited_at: None,
        text: text.to_owned(),
    }
}

/// An open thread: another member opened it, and the user answered.
fn thread() -> CommentThread {
    CommentThread {
        comment_id: Id::<Comment>::mint(),
        anchor_block: None,
        anchor_start: Pos::<DocChar>::ZERO,
        anchor_end: Pos::<DocChar>::new(3),
        orphaned: AnchorState::Anchored,
        resolved: ThreadState::Open,
        resolver: None,
        replies: vec![
            message(ReplyOwner::Another, "Say where."),
            message(ReplyOwner::Me, "Always red?"),
        ],
    }
}

/// The open view over `threads`.
fn shown(threads: &[&CommentThread]) -> ReviewState {
    let mut state = ReviewState::default();
    state.update(ReviewMsg::Show);
    state.update(ReviewMsg::Threads(
        threads.iter().copied().cloned().collect(),
    ));
    state
}

fn sent(asks: Vec<ReviewAsk>) -> Option<AnnotationIntent> {
    match asks.as_slice() {
        [ReviewAsk::Send(intent)] => Some(intent.clone()),
        [] => None,
        more => panic!("one intent at most: {more:?}"),
    }
}

/// `PROSE-UI-665`: a thread is in one of the three lists.
#[test]
fn each_thread_is_in_one_list() {
    let (open, mut done, mut lost, mut both) = (thread(), thread(), thread(), thread());
    done.resolved = ThreadState::Resolved;
    lost.orphaned = AnchorState::Orphaned;
    (both.resolved, both.orphaned) = (ThreadState::Resolved, AnchorState::Orphaned);
    let state = shown(&[&open, &done, &lost, &both]);
    let ids = |list| -> Vec<_> { state.listed(list).map(|t| t.comment_id).collect() };
    assert_eq!(ids(ThreadList::Open), [open.comment_id]);
    assert_eq!(
        ids(ThreadList::Resolved),
        [done.comment_id, both.comment_id]
    );
    assert_eq!(ids(ThreadList::Lost), [lost.comment_id]);
    assert_eq!(state.people().get(), 2);
}

/// `PROSE-UI-231`: a draft holds while its thread moves and gets a reply, and
/// while the view is closed. Posting it empties the field.
#[test]
fn a_draft_outlives_its_thread_moving_and_the_view_closing() {
    let (mut one, other) = (thread(), thread());
    let id = one.comment_id;
    let mut state = shown(&[&one, &other]);
    state.update(ReviewMsg::Draft(id, "half".to_owned()));
    one.replies.push(message(ReplyOwner::Another, "Yes."));
    one.anchor_start = Pos::<DocChar>::new(9);
    assert_eq!(state.update(ReviewMsg::Threads(vec![other, one])), []);
    state.update(ReviewMsg::Close);
    state.update(ReviewMsg::Show);
    assert_eq!(state.draft(id), "half");
    let posted = sent(state.update(ReviewMsg::Post(id)));
    let text = "half".to_owned();
    assert_eq!(
        posted,
        Some(AnnotationIntent::Reply {
            comment_id: id,
            text
        })
    );
    assert_eq!(state.draft(id), "");
    state.update(ReviewMsg::Draft(id, "  ".to_owned()));
    assert_eq!(sent(state.update(ReviewMsg::Post(id))), None);
}

/// `PROSE-UI-232`: a text whose thread takes no reply any more is kept with
/// its reason. A closed view tells each loss, and an empty field tells none.
#[test]
fn a_text_that_was_not_posted_is_kept_and_told() {
    for shows in [ReviewMsg::Show, ReviewMsg::Close] {
        let [gone, mut done, mut cut, blank] = [thread(), thread(), thread(), thread()];
        let mut state = shown(&[&gone, &done, &cut, &blank]);
        for (one, text) in [(&gone, "a"), (&done, "b"), (&cut, "c"), (&blank, " ")] {
            state.update(ReviewMsg::Draft(one.comment_id, text.to_owned()));
        }
        state.update(shows.clone());
        done.resolved = ThreadState::Resolved;
        cut.orphaned = AnchorState::Orphaned;
        let mut told = state.update(ReviewMsg::Threads(vec![done, cut]));
        let why = [LostReply::Deleted, LostReply::Resolved, LostReply::Orphaned];
        let mut kept = state.kept().to_vec();
        kept.sort_by(|a, b| a.text.cmp(&b.text));
        assert_eq!(kept.iter().map(|k| k.why).collect::<Vec<_>>(), why);
        assert_eq!(
            kept.iter().map(|k| k.text.as_str()).collect::<String>(),
            "abc"
        );
        told.sort_by_key(|ask| why.iter().position(|w| *ask == ReviewAsk::Tell(*w)));
        let expected: Vec<_> = match state.shown() {
            ReviewShown::Shown => Vec::new(),
            ReviewShown::Closed => why.map(ReviewAsk::Tell).into(),
        };
        assert_eq!(told, expected);
        state.update(ReviewMsg::Dismiss(kept[0].clone()));
        assert_eq!(state.kept().len(), 2);
    }
}

/// `PROSE-UI-667`: the author edits their message in place. A message of
/// another member turns into no field, and an unchanged text writes nothing.
#[test]
fn the_author_edits_their_message_alone() {
    let one = thread();
    let (id, theirs, mine) = (
        one.comment_id,
        one.replies[0].reply_id,
        one.replies[1].reply_id,
    );
    let mut state = shown(&[&one]);
    state.update(ReviewMsg::Edit(id, theirs));
    assert_eq!(state.act(id), None);
    for (text, change) in [("Always red?", false), ("  ", false), ("Red?", true)] {
        state.update(ReviewMsg::Edit(id, mine));
        assert_eq!(state.field(), "Always red?");
        state.update(ReviewMsg::EditText(text.to_owned()));
        let saved = sent(state.update(ReviewMsg::Save));
        let expected = change.then(|| AnnotationIntent::EditReply {
            comment_id: id,
            reply_id: mine,
            text: text.to_owned(),
        });
        assert_eq!(saved, expected);
        let blank = text.trim().is_empty();
        assert_eq!(state.act(id).is_some(), blank, "an empty field stays open");
        state.update(ReviewMsg::Cancel);
    }
}

/// `PROSE-UI-666`, `PROSE-UI-661`: a deletion leaves after one confirmation, and Keep sends
/// none.
#[test]
fn a_deletion_is_asked_once() {
    let one = thread();
    let (id, mine) = (one.comment_id, one.replies[1].reply_id);
    let mut state = shown(&[&one]);
    for erase in [Erase::Message(mine), Erase::Thread] {
        assert_eq!(sent(state.update(ReviewMsg::Ask(id, erase))), None);
        state.update(ReviewMsg::Cancel);
        assert_eq!(sent(state.update(ReviewMsg::Erase)), None);
        state.update(ReviewMsg::Ask(id, erase));
        let expected = match erase {
            Erase::Thread => AnnotationIntent::DeleteThread { comment_id: id },
            Erase::Message(reply_id) => AnnotationIntent::DeleteReply {
                comment_id: id,
                reply_id,
            },
        };
        assert_eq!(sent(state.update(ReviewMsg::Erase)), Some(expected));
        assert_eq!(state.act(id), None);
    }
}

/// An edit whose message a peer deletes keeps its text, and a menu closes.
#[test]
fn an_act_on_a_message_that_is_gone_closes() {
    let one = thread();
    let (id, mine) = (one.comment_id, one.replies[1].reply_id);
    let mut state = shown(&[&one]);
    state.update(ReviewMsg::Edit(id, mine));
    state.update(ReviewMsg::Threads(Vec::new()));
    assert_eq!(state.act(id), None);
    assert_eq!(state.kept()[0].text, "Always red?");
    let mut state = shown(&[&one]);
    state.update(ReviewMsg::Menu(id, mine));
    state.update(ReviewMsg::Threads(vec![one.clone()]));
    assert_eq!(state.act(id), Some(CardAct::Menu(mine)));
    state.update(ReviewMsg::Menu(id, mine));
    assert_eq!(state.act(id), None, "a second press closes the menu");
    state.update(ReviewMsg::Menu(id, mine));
    state.update(ReviewMsg::Threads(Vec::new()));
    assert_eq!((state.act(id), state.kept().len()), (None, 0));
}

/// `PROSE-UI-664`, `PROSE-UI-657`: each other act of the view leaves as one
/// intent, and a resolve drops the draft without a word.
#[test]
fn each_act_leaves_as_one_intent() {
    let one = thread();
    let id = one.comment_id;
    let mut state = shown(&[&one]);
    state.update(ReviewMsg::Draft(id, "half".to_owned()));
    for (msg, intent) in [
        (
            ReviewMsg::Focus(id),
            AnnotationIntent::Focus { comment_id: id },
        ),
        (
            ReviewMsg::Resolve(id),
            AnnotationIntent::Resolve { comment_id: id },
        ),
        (
            ReviewMsg::Reopen(id),
            AnnotationIntent::Reopen { comment_id: id },
        ),
        (
            ReviewMsg::AcceptAll,
            AnnotationIntent::DecideAll(SuggestionVerdict::AcceptAll),
        ),
        (
            ReviewMsg::RejectAll,
            AnnotationIntent::DecideAll(SuggestionVerdict::RejectAll),
        ),
    ] {
        assert_eq!(sent(state.update(msg)), Some(intent));
    }
    assert!(state.is_current(id));
    assert_eq!(state.update(ReviewMsg::Threads(Vec::new())), []);
    assert!(state.kept().is_empty());
}

/// `PROSE-UI-658`: nothing is left to review once every change is decided
/// and every thread resolved.
#[test]
fn a_review_ends_with_no_change_and_no_open_thread() {
    let mut one = thread();
    let mut state = shown(&[&one]);
    assert!(!state.is_decided());
    one.resolved = ThreadState::Resolved;
    state.update(ReviewMsg::Threads(vec![one]));
    assert!(state.is_decided() && state.has_threads());
    state.update(ReviewMsg::Changes(vec![Id::<User>::mint()]));
    assert!(!state.is_decided());
    assert_eq!(state.changes().get(), 1);
}

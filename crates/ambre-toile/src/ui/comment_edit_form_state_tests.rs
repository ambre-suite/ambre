//! The correction of a comment, one rule at a time, then under random messages.

use super::*;
use ambre_core::id::User;

fn thread(name: &str) -> Id<Thread> {
    Id::<Thread>::from_text(name.to_owned())
}

fn message(by: WrittenBy, ts: u64, body: &str) -> CommentMessage {
    CommentMessage {
        author: Id::<User>::mint(),
        by,
        ts: Instant::<Authored>::new(ts),
        edited: None,
        body: body.to_owned(),
    }
}

fn open(state: &mut State, ts: u64, body: &str) {
    let asks = state.update(Msg::EditPressed {
        thread: thread("t"),
        ts: Instant::<Authored>::new(ts),
        body: body.to_owned(),
    });
    assert_eq!(asks, []);
}

/// `TOILE-UI-566`: a save writes the difference to the message as the thread
/// holds it now, wherever a peer's reply moved it.
#[test]
fn a_save_corrects_the_message_where_it_stands_now() {
    let mut state = State::default();
    open(&mut state, 5, "Ship it monday");
    assert_eq!(state.draft(), "Ship it monday");
    assert!(state.edits(&thread("t"), Instant::<Authored>::new(5)));
    state.update(Msg::Typed("Ship it friday".to_owned()));
    let asks = state.update(Msg::SavePressed(vec![
        message(WrittenBy::Another, 5, "Ship it monday"),
        message(WrittenBy::Me, 4, "Hello"),
        message(WrittenBy::Me, 5, "Ship it monday"),
    ]));
    assert_eq!(
        asks,
        [Ask::Edit {
            thread: thread("t"),
            message: Pos::from_usize(2),
            delta: TextDelta {
                at: Pos::from_usize(8),
                delete: ambre_core::index::Len::of(3),
                insert: "fri".to_owned(),
            },
        }]
    );
    assert!(state == State::default(), "the field closes");
}

/// `TOILE-UI-570`: an empty field saves nothing and stays open, and a text
/// that did not change saves nothing and closes.
#[test]
fn an_empty_or_unchanged_text_writes_nothing() {
    let held = || vec![message(WrittenBy::Me, 5, "Hello")];
    let mut state = State::default();
    open(&mut state, 5, "Hello");
    state.update(Msg::Typed("  \n".to_owned()));
    assert_eq!(state.update(Msg::SavePressed(held())), []);
    assert!(state.edits(&thread("t"), Instant::<Authored>::new(5)));
    state.update(Msg::Typed("Hello".to_owned()));
    assert_eq!(state.update(Msg::SavePressed(held())), []);
    assert!(state == State::default());
}

/// `TOILE-UI-570`: the panel that shows another thread, or none, gives the
/// correction up. A read of the same thread keeps it.
#[test]
fn another_thread_gives_the_correction_up() {
    let mut state = State::default();
    open(&mut state, 5, "Hello");
    state.update(Msg::ThreadShown(Some(thread("t"))));
    assert!(state.edits(&thread("t"), Instant::<Authored>::new(5)));
    state.update(Msg::ThreadShown(Some(thread("u"))));
    assert!(state == State::default());
    open(&mut state, 5, "Hello");
    state.update(Msg::ThreadShown(None));
    assert!(state == State::default());
}

#[cfg(not(target_arch = "wasm32"))]
mod random {
    use super::*;
    use ambre_core::Flag;
    use proptest::prelude::*;

    fn any_message() -> impl Strategy<Value = CommentMessage> {
        (any::<bool>(), 0..3u64, "[ab ]{0,4}")
            .prop_map(|(mine, ts, body)| message(WrittenBy::from_bool(mine), ts, &body))
    }

    fn any_msg() -> impl Strategy<Value = Msg> {
        let id = prop_oneof![Just(thread("t")), Just(thread("u"))];
        prop_oneof![
            (id.clone(), 0..3u64, "[ab ]{0,4}").prop_map(|(thread, ts, body)| Msg::EditPressed {
                thread,
                ts: Instant::<Authored>::new(ts),
                body,
            }),
            "[ab ]{0,4}".prop_map(Msg::Typed),
            proptest::collection::vec(any_message(), 0..4).prop_map(Msg::SavePressed),
            Just(Msg::Dismissed),
            proptest::option::of(id).prop_map(Msg::ThreadShown),
        ]
    }

    proptest! {
        /// `TOILE-UI-566`: whatever the user does, a write aims at a message of
        /// theirs, turns it into the draft, and only a save writes.
        #[test]
        fn any_run_of_messages_corrects_the_users_own_messages_alone(
            msgs in proptest::collection::vec(any_msg(), 1..24)
        ) {
            let mut state = State::default();
            for msg in msgs {
                let draft = state.draft().to_owned();
                let held = match &msg {
                    Msg::SavePressed(messages) => messages.clone(),
                    _ => Vec::new(),
                };
                for Ask::Edit { message, delta, .. } in state.update(msg) {
                    let target = &held[message.to_usize()];
                    prop_assert_eq!(target.by, WrittenBy::Me);
                    let mut text: Vec<char> = target.body.chars().collect();
                    let at = delta.at.to_usize();
                    text.splice(at..at + delta.delete.to_usize(), delta.insert.chars());
                    prop_assert_eq!(text.into_iter().collect::<String>(), draft.clone());
                    prop_assert!(!draft.trim().is_empty());
                }
            }
        }
    }
}

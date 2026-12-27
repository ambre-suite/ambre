//! The correction of a reply, one rule at a time.

use super::*;
use ambre_core::{IdCounter, OpCounter, PeerId};

fn reply(n: i32) -> ReplyId {
    ReplyId {
        peer: PeerId::new(1),
        counter: OpCounter::new(n),
    }
}

/// A form open on `reply(n)`, which reads `text`, then holds `draft`.
fn typed(n: i32, text: &str, draft: &str) -> State {
    let mut state = State::default();
    let thread = Id::<Thread>::mint_from(PeerId::new(1), IdCounter::ZERO);
    let (reply, text) = (reply(n), text.to_owned());
    let opened = state.update(Msg::EditPressed {
        thread,
        reply,
        text,
    });
    assert!(opened.is_none());
    assert!(state.update(Msg::Typed(draft.to_owned())).is_none());
    state
}

/// `TRAME-UI-338`: Save sends the new text of the one reply under correction,
/// and closes the field.
#[test]
fn a_save_sends_the_new_text_of_that_reply() {
    let mut state = typed(4, "tipo", "typo");
    assert!(state.edits(reply(4)) && !state.edits(reply(5)));
    let sent = state.update(Msg::SavePressed);
    assert!(matches!(
        sent,
        Some(CommentIntent::Edit { reply: r, text, .. }) if r == reply(4) && text == "typo"
    ));
    assert!(state == State::default(), "the field closes");
}

/// `TRAME-UI-339`: a blank text sends nothing and leaves the field open. The
/// same text and a correction given up send nothing and close it.
#[test]
fn a_blank_unchanged_or_dismissed_correction_sends_nothing() {
    let mut blank = typed(4, "typo", "  ");
    assert!(blank.update(Msg::SavePressed).is_none());
    assert!(blank.edits(reply(4)));
    assert_eq!(blank.draft(), "  ");
    for (draft, end) in [("typo", Msg::SavePressed), ("other", Msg::Dismissed)] {
        let mut state = typed(4, "typo", draft);
        assert!(state.update(end).is_none());
        assert!(state == State::default());
    }
}

/// No message prints what the user typed.
#[test]
fn a_message_prints_no_text() {
    let printed = format!("{:?}", Msg::Typed("secret".to_owned()));
    assert!(!printed.contains("secret"), "{printed}");
}

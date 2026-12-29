use super::*;
use proptest::prelude::*;

fn channel() -> Id<Channel> {
    Id::from_bytes([7; 16])
}

fn opened(name: Option<&str>) -> State {
    let mut state = State::default();
    let name = name.map(|n| Validated::<Name>::parse(n).expect("a name"));
    let ask = state.update(Msg::Opened {
        channel: channel(),
        name,
    });
    assert_eq!(ask, None);
    state
}

/// A name leaves trimmed, and the dialog closes.
#[test]
fn a_name_is_asked_trimmed_and_the_dialog_closes() {
    let mut state = opened(Some("Budget"));
    assert_eq!(state.text(), "Budget", "the name it has");
    state.update(Msg::Typed("  Lunch ".to_owned()));
    let Some(Ask::Name { channel: on, name }) = state.update(Msg::Submitted) else {
        panic!("a name to write");
    };
    assert_eq!(on, channel());
    assert_eq!(name.expect("a name").as_str(), "Lunch");
    assert_eq!(state, State::default());
}

/// An empty text takes the name away, so the people show again.
#[test]
fn an_empty_text_takes_the_name_away() {
    let mut state = opened(Some("Budget"));
    state.update(Msg::Typed("   ".to_owned()));
    let channel = channel();
    assert_eq!(
        state.update(Msg::Submitted),
        Some(Ask::Name {
            channel,
            name: None
        })
    );
}

proptest! {
    /// `MURMURE-579`: a text past the budget of a name asks nothing, and stays
    /// in the field with the reason. Any other text is asked.
    #[test]
    fn a_text_past_the_budget_stays_and_says_so(text in ".{0,400}") {
        let mut state = opened(None);
        state.update(Msg::Typed(text.clone()));
        let long = state.is_too_long();
        let ask = state.update(Msg::Submitted);
        prop_assert_eq!(long, ask.is_none());
        if long {
            prop_assert_eq!(state.text(), text.as_str());
        }
    }
}

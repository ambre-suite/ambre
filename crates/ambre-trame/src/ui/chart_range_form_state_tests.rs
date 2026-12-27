use proptest::prelude::*;

use super::*;

fn chart(id: &str) -> Id<Floating> {
    Id::from_text(id.to_owned())
}

fn listed(text: &str) -> State {
    let mut state = State::default();
    assert_eq!(
        state.update(Msg::Listed(chart("c1"), typed_range(text))),
        None
    );
    state
}

/// Proves: TRAME-UI-329
#[test]
fn cells_the_user_types_are_read_once_the_field_is_left() {
    let mut state = listed("A1:B4");
    assert_eq!(state.text(), "A1:B4");
    assert_eq!(state.update(Msg::Typed("a1:c6".to_owned())), None);
    assert_eq!(state.update(Msg::Left), typed_range("A1:C6"));
    let mut same = listed("A1:B4");
    assert_eq!(same.update(Msg::Left), None, "the same cells write nothing");
}

/// Proves: TRAME-UI-329
#[test]
fn a_text_that_names_no_cells_is_refused_and_kept() {
    let mut state = listed("A1:B4");
    state.update(Msg::Typed("somewhere".to_owned()));
    assert_eq!(state.update(Msg::Left), None);
    assert_eq!(state.refused(), Refused::Yes);
    assert_eq!(state.text(), "somewhere");
    state.update(Msg::Listed(chart("c1"), typed_range("A1:B9")));
    assert_eq!((state.text(), state.refused()), ("A1:B9", Refused::No));
}

proptest! {
    /// Proves: TRAME-UI-329
    ///
    /// The document saying the same thing again never touches the field.
    #[test]
    fn a_repeat_of_the_document_keeps_the_field(texts in prop::collection::vec("[a-c1-9:]{0,6}", 0..8)) {
        let mut state = listed("A1:B4");
        for text in texts {
            state.update(Msg::Typed(text));
            state.update(Msg::Left);
            let before = state.clone();
            state.update(Msg::Listed(chart("c1"), typed_range("A1:B4")));
            prop_assert_eq!(&state, &before);
        }
    }
}

use super::*;
use crate::ui::names::tests::{listed, name};

/// Enter on `text`, over the selection B2:B4.
fn enter(state: &mut State, text: &str, writes: Writes) -> Option<TrameCommand> {
    state.update(Msg::Typed(text.to_owned()));
    state.update(Msg::Entered(Around {
        names: listed(),
        selection: "B2:B4".to_owned(),
        writes,
    }))
}

/// `TRAME-UI-312`: a reference and a known name go to their cells, for a
/// reader too.
#[test]
fn a_reference_and_a_known_name_go_to_their_cells() {
    let mut state = State::default();
    let cells = typed_range("D10").expect("a cell");
    for writes in [Writes::No, Writes::Yes] {
        assert!(matches!(
            enter(&mut state, " d10 ", writes),
            Some(TrameCommand::GoTo(GoTo::Cells(range))) if range == cells
        ));
        assert!(matches!(
            enter(&mut state, "TOTAL", writes),
            Some(TrameCommand::GoTo(GoTo::Name(to))) if to == name("TOTAL")
        ));
        assert_eq!(state.text("C2:C8".to_owned()), "C2:C8", "the box is free");
    }
}

/// `TRAME-UI-312`: a new name names the selection, for a writer alone.
#[test]
fn a_new_name_names_the_selection() {
    let mut state = State::default();
    assert!(matches!(
        enter(&mut state, "Sales", Writes::Yes),
        Some(TrameCommand::DefineName { name: new, reference })
            if new == name("Sales") && reference == "B2:B4"
    ));
    assert!(enter(&mut state, "Sales", Writes::No).is_none());
    assert_eq!(state.read(), Read::Unknown);
}

/// `TRAME-UI-312`: a text that leads nowhere stays, marked, until the user
/// types again or leaves the box.
#[test]
fn a_text_that_leads_nowhere_stays_marked() {
    let mut state = State::default();
    assert!(enter(&mut state, "two words", Writes::Yes).is_none());
    assert_eq!(state.text("B2".to_owned()), "two words");
    assert_eq!(state.read(), Read::Unknown);
    state.update(Msg::Typed("two_words".to_owned()));
    assert_eq!(state.read(), Read::Fine);
    state.update(Msg::Left);
    assert_eq!(state.text("B2".to_owned()), "B2");
}

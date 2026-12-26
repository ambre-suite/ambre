use super::*;
use crate::ui::names::tests::{listed, name};

fn over_the_list() -> State {
    let mut state = State::default();
    state.update(Msg::Listed(listed()));
    state
}

/// The commands `state` answers a save of `typed` with.
fn save(state: &mut State, typed: &str, cells: &str) -> Vec<TrameCommand> {
    state.update(Msg::NameTyped(typed.to_owned()));
    state.update(Msg::CellsTyped(cells.to_owned()));
    state.update(Msg::SavePressed)
}

fn counted(text: &str, formulas: u32) -> NameList {
    NameList {
        uses: Some((name(text), Count::new(formulas))),
        ..listed()
    }
}

/// `TRAME-UI-313`: a new name starts from the selection, and one save defines
/// it.
#[test]
fn a_new_name_starts_from_the_selection() {
    let mut state = over_the_list();
    state.update(Msg::AddPressed("B2:B4".to_owned()));
    assert_eq!(state.draft().map(|d| d.cells.as_str()), Some("B2:B4"));
    let sent = save(&mut state, "Sales", "b2:b5");
    assert!(matches!(
        &sent[..],
        [TrameCommand::DefineName { name: new, reference }]
            if *new == name("Sales") && reference == "B2:B5"
    ));
    assert_eq!(*state.open(), Open::Nothing);
}

/// `TRAME-UI-313`: a change of the spelling renames, a change of the cells
/// defines again, and no change sends nothing.
#[test]
fn a_change_sends_what_changed_alone() {
    let mut state = over_the_list();
    let edit = |state: &mut State| {
        state.update(Msg::EditPressed(name("TOTAL")));
    };
    edit(&mut state);
    assert_eq!(state.lines().len(), 2, "its line gives way to the form");
    assert!(save(&mut state, "TOTAL", "C2:C8").is_empty());
    edit(&mut state);
    let sent = save(&mut state, "SUM_C", "C2:C8");
    assert!(matches!(
        &sent[..],
        [TrameCommand::RenameName { from, to }] if *from == name("TOTAL") && *to == name("SUM_C")
    ));
    edit(&mut state);
    let sent = save(&mut state, "SUM_C", "Rates!C2");
    assert!(matches!(
        &sent[..],
        [TrameCommand::RenameName { .. }, TrameCommand::DefineName { name: to, reference }]
            if *to == name("SUM_C") && reference == "Rates!C2"
    ));
}

/// `TRAME-UI-314`: a name no formula reads, one another range has, and a text
/// that names no cells write nothing, and the form says which.
#[test]
fn an_unreadable_form_stays_open_and_says_why() {
    let mut state = over_the_list();
    state.update(Msg::AddPressed("B2".to_owned()));
    for (typed, cells, refused) in [
        ("A1", "B2", Refused::Name),
        ("TOTAL", "B2", Refused::Taken),
        ("Sales", "somewhere", Refused::Cells),
        ("Sales", "", Refused::Cells),
    ] {
        assert!(save(&mut state, typed, cells).is_empty());
        let draft = state.draft().expect("the form stays");
        assert_eq!((draft.name.as_str(), draft.refused), (typed, refused));
    }
    state.update(Msg::CellsTyped("B3".to_owned()));
    assert_eq!(state.draft().map(|d| d.refused), Some(Refused::No));
}

/// `TRAME-UI-315`: a delete says how many formulas use the name, then waits
/// for the user.
#[test]
fn a_delete_says_how_many_formulas_use_the_name() {
    let mut state = over_the_list();
    let sent = state.update(Msg::DeletePressed(name("TOTAL")));
    assert!(matches!(
        &sent[..],
        [TrameCommand::CountNameUses { name: of }] if *of == name("TOTAL")
    ));
    assert!(state.update(Msg::Listed(counted("RATE", 9))).is_empty());
    assert!(state.update(Msg::Listed(counted("TOTAL", 3))).is_empty());
    assert_eq!(
        *state.open(),
        Open::Leaving(name("TOTAL"), Some(Count::new(3)))
    );
    let sent = state.update(Msg::DeleteConfirmed);
    assert!(matches!(
        &sent[..],
        [TrameCommand::DeleteName { name: of }] if *of == name("TOTAL")
    ));
    state.update(Msg::DeletePressed(name("RATE")));
    state.update(Msg::CancelPressed);
    assert!(state.update(Msg::DeleteConfirmed).is_empty());
}

/// `TRAME-UI-315`: a name nothing uses leaves with no question, on the first
/// press as on the next one.
#[test]
fn a_name_nothing_uses_leaves_at_once() {
    let mut state = over_the_list();
    for _ in 0..2 {
        state.update(Msg::DeletePressed(name("TOTAL")));
        let sent = state.update(Msg::Listed(counted("TOTAL", 0)));
        assert!(matches!(&sent[..], [TrameCommand::DeleteName { .. }]));
    }
}

/// `CHROME-695`: a peer who deletes the name being changed takes nothing the
/// user typed, and the save makes a new name.
#[test]
fn a_peer_takes_nothing_the_user_typed() {
    let mut state = over_the_list();
    state.update(Msg::EditPressed(name("TOTAL")));
    state.update(Msg::NameTyped("Sales".to_owned()));
    state.update(Msg::Listed(NameList::default()));
    assert_eq!(state.draft().map(|d| d.name.as_str()), Some("Sales"));
    let sent = state.update(Msg::SavePressed);
    assert!(matches!(&sent[..], [TrameCommand::DefineName { .. }]));
}

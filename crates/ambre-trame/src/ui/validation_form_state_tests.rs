use super::*;
use crate::message::ValidationKind;
use ambre_bus::CellPos;
use ambre_core::index::Pos;

fn at(row: u32) -> Option<CellRect> {
    Some(CellRect::cell(CellPos::new(Pos::new(row), Pos::ZERO)))
}

fn paid_or_due(on_invalid: ValidationOnInvalid) -> ValidationEntry {
    ValidationEntry {
        range: CellRect::cell(CellPos::ORIGIN),
        kind: ValidationKind::List(vec!["Paid".to_owned(), "Due".to_owned()]),
        on_invalid,
        message: "Paid or due".to_owned(),
    }
}

/// `TRAME-UI-305`: the list names each behaviour the engine stores, once.
#[test]
fn the_list_offers_each_behaviour_of_an_invalid_entry() {
    use ValidationOnInvalid as V;
    assert_eq!(
        ON_INVALID.map(|(v, words)| (v, words.en)),
        [
            (V::Reject, "Refuse it"),
            (V::Warn, "Show a warning"),
            (V::Info, "Accept it"),
        ]
    );
}

/// `TRAME-UI-306`: a stored rule that accepts an invalid entry shows as such,
/// and a save keeps it.
#[test]
fn a_rule_that_accepts_an_invalid_entry_fills_the_form_and_saves_the_same() {
    let mut state = State::default();
    state.update(Msg::Listed(
        at(0),
        Some(paid_or_due(ValidationOnInvalid::Info)),
    ));
    assert_eq!(state.form().on_invalid, ValidationOnInvalid::Info);
    let saved = ValidationForm {
        kind: RuleKind::List,
        first: "Paid, Due".to_owned(),
        second: String::new(),
        on_invalid: ValidationOnInvalid::Info,
        message: "Paid or due".to_owned(),
    };
    assert_eq!(state.update(Msg::SavePressed), Some(Ask::Save(saved)));
}

/// `TRAME-UI-239`: the section sends each value the user gave it.
#[test]
fn a_save_asks_for_each_value_the_user_gave() {
    let mut state = State::default();
    for msg in [
        Msg::KindPicked(RuleKind::Whole),
        Msg::FirstTyped("1".to_owned()),
        Msg::SecondTyped("9".to_owned()),
        Msg::OnInvalidPicked(ValidationOnInvalid::Warn),
        Msg::MessageTyped("One digit".to_owned()),
    ] {
        assert_eq!(state.update(msg), None);
    }
    let saved = ValidationForm {
        kind: RuleKind::Whole,
        first: "1".to_owned(),
        second: "9".to_owned(),
        on_invalid: ValidationOnInvalid::Warn,
        message: "One digit".to_owned(),
    };
    assert_eq!(state.update(Msg::SavePressed), Some(Ask::Save(saved)));
}

/// `TRAME-UI-239`: an answer that repeats itself keeps what the user types. A
/// new selection starts from its own rule.
#[test]
fn a_repeated_answer_keeps_the_typed_values_and_a_new_selection_drops_them() {
    let mut state = State::default();
    let stored = Some(paid_or_due(ValidationOnInvalid::Reject));
    state.update(Msg::Listed(at(0), stored.clone()));
    state.update(Msg::FirstTyped("Paid".to_owned()));
    state.update(Msg::Listed(at(0), stored));
    assert_eq!(state.form().first, "Paid");
    state.update(Msg::Listed(at(1), None));
    assert_eq!(state, {
        let mut blank = State::default();
        blank.update(Msg::Listed(at(1), None));
        blank
    });
    assert_eq!(state.form().first, "");
}

/// `CHROME-695`: a rule a peer writes, moves or removes over the same
/// selection leaves what the user types.
#[test]
fn a_rule_a_peer_changes_keeps_the_typed_values() {
    let mut state = State::default();
    let stored = paid_or_due(ValidationOnInvalid::Reject);
    state.update(Msg::Listed(at(0), Some(stored.clone())));
    state.update(Msg::FirstTyped("Paid, Due, Late".to_owned()));
    let moved = ValidationEntry {
        range: CellRect::spanning(CellPos::ORIGIN, CellPos::new(Pos::new(4), Pos::ZERO)),
        ..stored
    };
    for answer in [
        Some(moved),
        Some(paid_or_due(ValidationOnInvalid::Warn)),
        None,
    ] {
        state.update(Msg::Listed(at(0), answer));
        assert_eq!(state.form().first, "Paid, Due, Late");
    }
}

/// A form the user left as it was follows the rule a peer writes.
#[test]
fn an_untouched_form_follows_the_rule_of_a_peer() {
    let mut state = State::default();
    state.update(Msg::Listed(
        at(0),
        Some(paid_or_due(ValidationOnInvalid::Reject)),
    ));
    state.update(Msg::Listed(
        at(0),
        Some(paid_or_due(ValidationOnInvalid::Warn)),
    ));
    assert_eq!(state.form().on_invalid, ValidationOnInvalid::Warn);
    state.update(Msg::MessageTyped("Pick one".to_owned()));
    state.update(Msg::SavePressed);
    state.update(Msg::Listed(at(0), None));
    assert_eq!(state.form().message, "", "a saved form follows again");
}

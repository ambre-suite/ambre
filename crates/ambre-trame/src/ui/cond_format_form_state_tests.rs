use super::*;
use crate::logic::test_support::rect;
use ambre_core::{IdCounter, PeerId};

fn id(n: u32) -> Id<CondFormat> {
    Id::mint_from(PeerId::new(1), IdCounter::new(n))
}

fn sheet(name: &str) -> Option<Id<Sheet>> {
    Some(Id::from_text(name.to_owned()))
}

fn entry(n: u32, rule: CondFormatKind) -> CondFormatEntry {
    CondFormatEntry {
        id: id(n),
        range: rect(1, 2, 7, 2),
        rule,
        style: STYLE_PRESETS[1].style,
    }
}

fn between(low: &str, high: &str) -> CondFormatKind {
    CondFormatKind::Between {
        low: low.to_owned(),
        high: high.to_owned(),
    }
}

/// The section over three formats, the last a bar.
fn over_three() -> State {
    let mut state = State::default();
    let bar = CondFormatKind::DataBar {
        color: Rgb::from_bits(1),
    };
    state.update(Msg::Listed(
        sheet("s0"),
        vec![
            entry(1, between("1", "9")),
            entry(2, CondFormatKind::IsEmpty),
            entry(3, bar),
        ],
    ));
    state
}

/// `TRAME-UI-316`: a press opens a format in its place, with what it holds,
/// and a save changes that one.
#[test]
fn a_press_opens_a_format_in_its_place() {
    let mut state = over_three();
    assert!(state.update(Msg::EditPressed(id(1))).is_none());
    assert_eq!(
        state.rows(),
        [Row::Form, Row::Line(id(2)), Row::Line(id(3))]
    );
    let draft = state.draft().expect("the form");
    assert_eq!(draft.cells, "C2:C8");
    assert_eq!(draft.values, ["1", "9"]);
    assert_eq!(draft.choice, StyleChoice::Preset(STYLE_PRESETS[1]));
    state.update(Msg::ValueTyped(Operand::Second, "12".to_owned()));
    state.update(Msg::StylePicked(StyleChoice::Custom));
    state.update(Msg::BoldToggled);
    let Some(TrameCommand::UpdateCondFormat {
        id: changed,
        range,
        rule,
        style,
        ..
    }) = state.update(Msg::SavePressed)
    else {
        panic!("one change");
    };
    assert_eq!((changed, range), (id(1), rect(1, 2, 7, 2)));
    assert_eq!(rule, between("1", "12"));
    assert_eq!(style.bg, STYLE_PRESETS[1].style.bg);
    assert_eq!(style.bold, Weight::Bold);
    assert!(state.draft().is_none());
}

/// `TRAME-UI-316`: a new format starts from the selection, last in the list.
/// A condition the form does not offer opens nothing.
#[test]
fn a_new_format_starts_from_the_selection() {
    let mut state = over_three();
    state.update(Msg::AddPressed(rect(0, 0, 0, 0)));
    assert_eq!(state.rows().last(), Some(&Row::Form));
    state.update(Msg::ValueTyped(Operand::First, "3".to_owned()));
    assert!(matches!(
        state.update(Msg::SavePressed),
        Some(TrameCommand::AddCondFormat { range, rule, .. })
            if range == rect(0, 0, 0, 0) && rule == CondFormatKind::GreaterThan("3".to_owned())
    ));
}

/// `TRAME-UI-317`: a form that does not read stays open and says which part.
#[test]
fn a_form_that_does_not_read_says_why() {
    let mut state = over_three();
    state.update(Msg::AddPressed(rect(0, 0, 0, 0)));
    let refused = |state: &mut State| {
        assert!(state.update(Msg::SavePressed).is_none());
        state.draft().expect("still open").refused
    };
    assert_eq!(refused(&mut state), Refused::Values);
    state.update(Msg::ValueTyped(Operand::First, "3".to_owned()));
    assert_eq!(state.draft().expect("open").refused, Refused::No);
    state.update(Msg::StylePicked(StyleChoice::Custom));
    assert_eq!(refused(&mut state), Refused::Style);
    state.update(Msg::CellsTyped("nowhere".to_owned()));
    assert_eq!(refused(&mut state), Refused::Cells);
}

/// `TRAME-UI-332`: a bar opens with its colour, takes another one, and becomes
/// a scale, which writes its colours and no style.
#[test]
fn a_scale_and_a_bar_take_their_colours() {
    let mut state = over_three();
    state.update(Msg::EditPressed(id(3)));
    let held = |state: &State, stop| state.draft().expect("open").colours.at(stop);
    assert_eq!(held(&state, Stop::Bar), Rgb::from_bits(1));
    state.update(Msg::ColourPicked(Stop::Bar, None));
    assert_eq!(held(&state, Stop::Bar), Colours::default().at(Stop::Bar));
    state.update(Msg::ConditionPicked(Condition::ScaleTwo));
    state.update(Msg::ColourPicked(Stop::Lowest, Some(Rgb::from_bits(5))));
    let Some(TrameCommand::UpdateCondFormat { rule, style, .. }) = state.update(Msg::SavePressed)
    else {
        panic!("one change");
    };
    assert_eq!(
        rule,
        CondFormatKind::ColorScale2 {
            min_color: Rgb::from_bits(5),
            max_color: Colours::default().at(Stop::Highest),
        }
    );
    assert_eq!(style, PLAIN);
}

/// `TRAME-UI-333`: a ranking takes a whole number above zero, or a percentage
/// above zero and at most a hundred. It opens again as typed.
#[test]
fn a_ranking_refuses_a_number_it_cannot_mark() {
    let mut state = over_three();
    let mut save = |condition, text: &str| {
        state.update(Msg::AddPressed(rect(0, 0, 0, 0)));
        state.update(Msg::ConditionPicked(condition));
        state.update(Msg::ValueTyped(Operand::First, text.to_owned()));
        match state.update(Msg::SavePressed) {
            Some(TrameCommand::AddCondFormat { rule, .. }) => Ok(rule),
            _ => Err(state.draft().expect("still open").refused),
        }
    };
    for text in ["", "0", "-1", "2.5", "ten"] {
        assert_eq!(
            save(Condition::Highest, text),
            Err(Refused::Ranks),
            "{text}"
        );
    }
    for text in ["", "0", "101", "NaN", "ten"] {
        assert_eq!(
            save(Condition::LowestPercent, text),
            Err(Refused::Share),
            "{text}"
        );
    }
    let count = CondFormatKind::TopN(ambre_core::Count::new(3));
    assert_eq!(save(Condition::Highest, " 3 "), Ok(count));
    let rule = save(Condition::LowestPercent, "12,5 %").expect("a share");
    let draft = filled(&entry(9, rule));
    assert_eq!(draft.values[0], "12.5");
    assert_eq!(draft.condition, Condition::LowestPercent);
}

/// `TRAME-UI-318`: an arrow moves a format past its neighbour of the list, and
/// one at an end goes no further.
#[test]
fn an_arrow_moves_a_format_past_its_neighbour() {
    let mut state = over_three();
    let mut press = |n, toward| match state.update(Msg::MovePressed(id(n), toward)) {
        Some(TrameCommand::MoveCondFormat { side, other, .. }) => Some((side, other)),
        None => None,
        other => panic!("no move: {other:?}"),
    };
    assert_eq!(press(2, Toward::First), Some((RuleSide::Before, id(1))));
    assert_eq!(press(2, Toward::Last), Some((RuleSide::After, id(3))));
    assert_eq!(press(1, Toward::First), None);
    assert_eq!(press(3, Toward::Last), None);
    let places = [1, 2, 3].map(|n| state.line(&id(n)).expect("a line").place);
    assert_eq!(places, [Place::First, Place::Between, Place::Last]);
}

/// `CHROME-695`: a list that lost the format being changed takes nothing the
/// user typed, and another sheet closes the form.
#[test]
fn a_peer_takes_nothing_the_user_typed() {
    let mut state = over_three();
    state.update(Msg::EditPressed(id(1)));
    state.update(Msg::ValueTyped(Operand::First, "5".to_owned()));
    state.update(Msg::Listed(sheet("s0"), Vec::new()));
    assert_eq!(state.rows(), [Row::Form]);
    let mut saved = state.clone();
    assert!(matches!(
        saved.update(Msg::SavePressed),
        Some(TrameCommand::UpdateCondFormat { rule, .. }) if rule == between("5", "9")
    ));
    state.update(Msg::Listed(sheet("s1"), Vec::new()));
    assert!(state.draft().is_none());
}

use ambre_core::LangTag;
use ambre_core::Validated;
use proptest::prelude::*;

use super::*;

fn forms() -> NumberForms {
    NumberForms::NEUTRAL
}

fn heard(chart: &str, look: AxisLook) -> Heard {
    Heard {
        chart: Id::from_text(chart.to_owned()),
        look,
        forms: forms(),
    }
}

fn at(value: f64) -> Option<Bounded<CellFloat>> {
    Bounded::<CellFloat>::new(value)
}

fn typed(state: &mut State, end: End, text: &str) -> Option<ChartSetting> {
    assert_eq!(
        state.update(AxisRole::Main, Msg::Typed(end, text.to_owned())),
        None
    );
    state.update(AxisRole::Main, Msg::Left(end))
}

fn listed(look: AxisLook) -> State {
    let mut state = State::default();
    state.update(AxisRole::Main, Msg::Listed(heard("c1", look)));
    state
}

/// Proves: TRAME-UI-330
#[test]
fn an_end_the_user_leaves_is_written_and_an_empty_one_is_automatic() {
    let mut state = listed(AxisLook {
        highest: at(50.0),
        ..AxisLook::default()
    });
    assert_eq!(state.text(End::Highest), "50");
    let low = typed(&mut state, End::Lowest, " 10 ");
    let wanted = AxisSetting::Lowest(at(10.0));
    assert_eq!(low, Some(ChartSetting::Axis(AxisRole::Main, wanted)));
    let high = typed(&mut state, End::Highest, "");
    let wanted = AxisSetting::Highest(None);
    assert_eq!(high, Some(ChartSetting::Axis(AxisRole::Main, wanted)));
}

/// Proves: TRAME-UI-330
#[test]
fn a_field_that_reads_wrong_says_why_and_writes_nothing() {
    let mut state = listed(AxisLook {
        highest: at(50.0),
        ..AxisLook::default()
    });
    for (end, text, refused) in [
        (End::Lowest, "ten", Refused::Number(End::Lowest)),
        (End::Lowest, "50", Refused::Ends(End::Lowest)),
        (End::Step, "0", Refused::Step),
        (End::Step, "-2", Refused::Step),
    ] {
        assert_eq!(typed(&mut state, end, text), None, "{text}");
        assert_eq!(state.refused(), refused, "{text}");
    }
    assert!(typed(&mut state, End::Step, "5").is_some());
    assert_eq!(state.refused(), Refused::No);
}

/// Proves: TRAME-UI-330
#[test]
fn a_value_of_another_user_leaves_the_field_being_filled() {
    let mut state = listed(AxisLook::default());
    state.update(AxisRole::Main, Msg::Typed(End::Lowest, "1".to_owned()));
    let theirs = AxisLook {
        highest: at(9.0),
        ..AxisLook::default()
    };
    state.update(AxisRole::Main, Msg::Listed(heard("c1", theirs.clone())));
    assert_eq!(state.text(End::Lowest), "1");
    assert_eq!(state.text(End::Highest), "9");
    // Another chart starts from what it holds.
    state.update(AxisRole::Main, Msg::Listed(heard("c2", theirs)));
    assert_eq!(state.text(End::Lowest), "");
}

/// Proves: TRAME-UI-330
#[test]
fn an_end_reads_and_shows_in_the_number_form_of_the_document() {
    let mut state = State::default();
    state.update(
        AxisRole::Main,
        Msg::Listed(Heard {
            chart: Id::from_text("c1".to_owned()),
            look: AxisLook {
                lowest: at(1.5),
                ..AxisLook::default()
            },
            forms: NumberForms::of(&Validated::<LangTag>::parse("fr").expect("a tag")),
        }),
    );
    assert_eq!(state.text(End::Lowest), "1,5");
    let wanted = AxisSetting::Lowest(at(2.5));
    assert_eq!(
        typed(&mut state, End::Lowest, "2,5"),
        Some(ChartSetting::Axis(AxisRole::Main, wanted))
    );
}

fn end() -> impl Strategy<Value = End> {
    prop::sample::select(End::ALL.to_vec())
}

fn message() -> impl Strategy<Value = Msg> {
    let value = || prop::option::of(-20_i32..20).prop_map(|v| v.and_then(|v| at(f64::from(v))));
    prop_oneof![
        (value(), value(), "c[12]").prop_map(|(lowest, highest, chart)| Msg::Listed(heard(
            &chart,
            AxisLook {
                lowest,
                highest,
                ..AxisLook::default()
            }
        ))),
        (end(), "[-0-9. x]{0,4}").prop_map(|(end, text)| Msg::Typed(end, text)),
        end().prop_map(Msg::Left),
    ]
}

proptest! {
    /// Proves: TRAME-UI-330
    ///
    /// Whatever the order of the events, no written end crosses the other
    /// and no step is zero or less.
    #[test]
    fn the_form_never_writes_an_axis_nobody_can_draw(msgs in prop::collection::vec(message(), 0..24)) {
        let mut state = State::default();
        let mut look = AxisLook::default();
        for msg in msgs {
            if let Msg::Listed(heard) = &msg {
                look = heard.look.clone();
            }
            let Some(ChartSetting::Axis(_, setting)) = state.update(AxisRole::Main, msg) else {
                continue;
            };
            let (lowest, highest) = match setting {
                AxisSetting::Lowest(value) => (value, look.highest),
                AxisSetting::Highest(value) => (look.lowest, value),
                AxisSetting::Step(step) => {
                    prop_assert!(step.is_none_or(|step| step.get() > 0.0));
                    continue;
                }
                _ => continue,
            };
            if let (Some(lowest), Some(highest)) = (lowest, highest) {
                prop_assert!(lowest.get() < highest.get());
            }
        }
    }
}

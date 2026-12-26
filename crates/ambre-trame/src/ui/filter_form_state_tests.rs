use super::*;

fn place(col: u32, left: f32) -> Option<FilterPopoverState> {
    Some(FilterPopoverState {
        col: Pos::new(col),
        at: Point::new(Px::new(left), Px::ZERO),
    })
}

fn listed(values: &[&str]) -> Msg {
    Msg::Listed(values.iter().map(ToString::to_string).collect())
}

/// A popover open on column B over three values.
fn open() -> State {
    let mut state = State::placed(place(1, 10.0));
    state.update(listed(&["b", "a", "c"]));
    state
}

fn applied(state: &mut State) -> FilterKind {
    let mut asks = state
        .update(Msg::ApplyPressed(Audience::Everyone))
        .into_iter();
    match (asks.next(), asks.next(), asks.next()) {
        (Some(Ask::Apply(Audience::Everyone, kind)), Some(Ask::Close), None) => kind,
        _ => panic!("Apply asks one filter, then the close"),
    }
}

fn values(kept: &[&str]) -> FilterKind {
    FilterKind::Values(kept.iter().map(ToString::to_string).collect())
}

fn condition(op: FilterOp, value: &str) -> FilterKind {
    FilterKind::Condition {
        op,
        value: value.into(),
    }
}

#[test]
fn a_new_list_starts_with_every_value_checked_and_applies_in_order() {
    assert!(applied(&mut open()) == values(&["a", "b", "c"]));
}

#[test]
fn a_value_unchecked_leaves_the_filter_and_checked_again_comes_back() {
    let mut state = open();
    state.update(Msg::ValueToggled("b".into()));
    assert!(!state.is_checked("b"));
    assert!(applied(&mut state) == values(&["a", "c"]));
    state.update(Msg::ValueToggled("b".into()));
    assert!(applied(&mut state) == values(&["a", "b", "c"]));
}

#[test]
fn a_value_the_column_does_not_list_never_enters_the_filter() {
    let mut state = open();
    state.update(Msg::ValueToggled("z".into()));
    assert!(state == open());
}

#[test]
fn a_condition_applies_its_operator_and_its_operand() {
    let mut state = open();
    state.update(Msg::ModePicked(FilterMode::Condition));
    state.update(Msg::OperatorPicked(FilterOp::Contains));
    state.update(Msg::OperandTyped("ab".into()));
    assert!(applied(&mut state) == condition(FilterOp::Contains, "ab"));
}

/// `CHROME-695`: a peer moves the column under an open popover.
#[test]
fn a_moved_column_keeps_what_the_user_wrote() {
    let mut state = open();
    state.update(Msg::ValueToggled("b".into()));
    state.update(Msg::OperatorPicked(FilterOp::Gt));
    state.update(Msg::OperandTyped("12".into()));
    state.update(Msg::Placed(place(2, 10.0)));
    assert_eq!((state.op(), state.operand()), (FilterOp::Gt, "12"));
    assert!(!state.is_checked("b"));
}

/// `CHROME-695`: the same values told again are no news.
#[test]
fn a_list_told_again_keeps_the_unchecked_values() {
    let mut state = open();
    state.update(Msg::ValueToggled("b".into()));
    state.update(listed(&["b", "a", "c"]));
    assert!(!state.is_checked("b"));
    state.update(listed(&["b", "a"]));
    assert!(state.is_checked("b"));
}

#[test]
fn a_popover_opened_again_starts_from_no_condition() {
    for next in [None, place(3, 90.0)] {
        let mut state = open();
        state.update(Msg::ValueToggled("b".into()));
        state.update(Msg::OperatorPicked(FilterOp::Gt));
        state.update(Msg::OperandTyped("12".into()));
        state.update(Msg::Placed(next));
        state.update(Msg::Placed(place(3, 90.0)));
        assert_eq!((state.op(), state.operand()), (FilterOp::Eq, ""));
        assert!(state.is_checked("b"));
    }
}

/// `TRAME-UI-328`: the same filter goes to everyone, or to this user alone.
#[test]
fn a_filter_goes_to_everyone_or_to_this_user() {
    let mut state = open();
    state.update(Msg::ValueToggled("b".into()));
    assert!(
        state.update(Msg::ApplyPressed(Audience::Me))
            == [Ask::Apply(Audience::Me, values(&["a", "c"])), Ask::Close]
    );
    assert!(applied(&mut state) == values(&["a", "c"]));
}

#[test]
fn clear_and_cancel_ask_no_filter() {
    assert!(open().update(Msg::ClearPressed) == [Ask::Clear, Ask::Close]);
    assert!(open().update(Msg::CancelPressed) == [Ask::Close]);
}

// `proptest` is a host-only dev-dependency (see `Cargo.toml`).
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use super::*;
    use proptest::prelude::*;

    fn any_place() -> impl Strategy<Value = Option<FilterPopoverState>> {
        proptest::option::of((0u32..4, 0u8..3))
            .prop_map(|at| at.and_then(|(col, left)| place(col, f32::from(left))))
    }

    fn any_op() -> impl Strategy<Value = FilterOp> {
        prop_oneof![
            Just(FilterOp::Eq),
            Just(FilterOp::Contains),
            Just(FilterOp::IsEmpty)
        ]
    }

    fn any_msg() -> impl Strategy<Value = Msg> {
        prop_oneof![
            any_place().prop_map(Msg::Placed),
            proptest::collection::btree_set("[a-e]", 0..5)
                .prop_map(|set| Msg::Listed(set.into_iter().collect())),
            prop_oneof![Just(FilterMode::Values), Just(FilterMode::Condition)]
                .prop_map(Msg::ModePicked),
            "[a-g]".prop_map(Msg::ValueToggled),
            any_op().prop_map(Msg::OperatorPicked),
            "[a-z]{0,3}".prop_map(Msg::OperandTyped),
            Just(Msg::ApplyPressed(Audience::Everyone)),
            Just(Msg::ApplyPressed(Audience::Me)),
            Just(Msg::ClearPressed),
            Just(Msg::CancelPressed),
        ]
    }

    proptest! {
        /// Whatever happened, Apply sends exactly what the popover shows, and only
        /// a press asks the outside for anything.
        #[test]
        fn apply_sends_what_the_popover_shows(msgs in proptest::collection::vec(any_msg(), 0..40)) {
            let mut state = State::default();
            for msg in msgs {
                let pressed = matches!(msg, Msg::ApplyPressed(_) | Msg::ClearPressed | Msg::CancelPressed);
                let asks = state.update(msg);
                prop_assert_eq!(!asks.is_empty(), pressed);
            }
            let shown = match state.mode() {
                FilterMode::Values => {
                    let mut kept: Vec<String> = state.listed().to_vec();
                    kept.retain(|v| state.is_checked(v));
                    kept.sort();
                    FilterKind::Values(kept)
                }
                FilterMode::Condition => condition(state.op(), state.operand()),
            };
            prop_assert!(applied(&mut state) == shown);
        }

        /// The outside never changes the condition of a popover that stays open.
        #[test]
        fn an_open_popover_keeps_its_condition(
            cols in proptest::collection::vec(0u32..9, 1..6),
            lists in proptest::collection::vec(proptest::collection::vec("[a-e]", 0..4), 1..6),
            text in "[a-z]{0,5}",
        ) {
            let mut state = open();
            state.update(Msg::OperandTyped(text.clone()));
            for (col, list) in cols.into_iter().zip(lists) {
                state.update(Msg::Placed(place(col, 10.0)));
                state.update(Msg::Listed(list));
            }
            prop_assert_eq!(state.operand(), text.as_str());
        }
    }
}

use super::*;

/// A range of `width` columns whose first one is `left`.
fn range(left: u32, width: u32) -> Option<SortDialogState> {
    Some(SortDialogState {
        r1: Pos::new(0),
        c1: Pos::new(left),
        r2: Pos::new(9),
        c2: Pos::new(left + width - 1),
    })
}

fn open(width: u32) -> State {
    State::placed(range(3, width))
}

fn key(col: u32, order: SortOrder) -> SortKey {
    SortKey {
        col: Len::new(col),
        order,
    }
}

fn keys(state: &State) -> Vec<SortKey> {
    state.levels().iter().map(|level| level.key).collect()
}

fn sorted(state: &mut State) -> SortApply {
    match &state.update(Msg::SortPressed)[..] {
        [Ask::Sort(request), Ask::Close] => request.clone(),
        asks => panic!("Sort asks one sort, then the close: {asks:?}"),
    }
}

#[test]
fn a_dialog_opens_on_one_ascending_level_over_no_header() {
    let mut state = open(3);
    assert_eq!(
        sorted(&mut state),
        SortApply {
            sort_keys: vec![key(0, SortOrder::Ascending)],
            header: HeaderRow::Absent,
        }
    );
}

#[test]
fn a_level_added_takes_the_first_column_no_level_names() {
    let mut state = open(3);
    let first = state.levels()[0].id;
    state.update(Msg::ColumnPicked(first, Len::new(1)));
    state.update(Msg::AddPressed);
    state.update(Msg::AddPressed);
    let cols: Vec<Len<Col>> = keys(&state).iter().map(|key| key.col).collect();
    assert_eq!(cols, [Len::new(1), Len::new(0), Len::new(2)]);
}

/// `TRAME-UI-150`: both bounds hold, whatever is pressed past them.
#[test]
fn the_levels_stay_between_one_and_one_per_column() {
    let mut state = open(2);
    for _ in 0..4 {
        state.update(Msg::AddPressed);
    }
    assert_eq!(state.levels().len(), 2);
    assert!(!state.can_add());
    for _ in 0..4 {
        let id = state.levels()[0].id;
        state.update(Msg::RemovePressed(id));
    }
    assert_eq!(state.levels().len(), 1);
    assert!(!state.can_remove());
}

#[test]
fn a_level_keeps_its_picks_when_the_one_above_it_goes() {
    let mut state = open(3);
    state.update(Msg::AddPressed);
    let [first, second] = [state.levels()[0].id, state.levels()[1].id];
    state.update(Msg::RemovePressed(first));
    state.update(Msg::OrderPicked(second, SortOrder::Descending));
    state.update(Msg::OrderPicked(first, SortOrder::Ascending));
    assert_eq!(keys(&state), [key(1, SortOrder::Descending)]);
}

#[test]
fn a_column_named_twice_sorts_at_its_first_level_alone() {
    let mut state = open(3);
    state.update(Msg::AddPressed);
    let second = state.levels()[1].id;
    state.update(Msg::ColumnPicked(second, Len::ZERO));
    state.update(Msg::OrderPicked(second, SortOrder::Descending));
    assert_eq!(sorted(&mut state).sort_keys, [key(0, SortOrder::Ascending)]);
}

/// `CHROME-695`: a peer moves the lines of the range under an open dialog.
#[test]
fn a_moved_range_keeps_the_levels_and_the_header() {
    let mut state = open(3);
    state.update(Msg::AddPressed);
    state.update(Msg::HeaderToggled);
    let before = (keys(&state), state.header());
    state.update(Msg::Placed(range(4, 3)));
    assert_eq!((keys(&state), state.header()), before);
}

#[test]
fn a_dialog_opened_again_forgets_its_levels() {
    let mut state = open(3);
    state.update(Msg::AddPressed);
    state.update(Msg::HeaderToggled);
    state.update(Msg::Placed(None));
    state.update(Msg::Placed(range(3, 3)));
    assert_eq!(keys(&state), [key(0, SortOrder::Ascending)]);
    assert_eq!(state.header(), HeaderRow::Absent);
}

#[test]
fn a_dismissed_or_a_closed_dialog_sorts_nothing() {
    assert_eq!(open(2).update(Msg::Dismissed), [Ask::Close]);
    assert_eq!(State::default().update(Msg::SortPressed), []);
}

// `proptest` is a host-only dev-dependency (see `Cargo.toml`).
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use super::*;
    use proptest::prelude::*;

    /// A message, its levels named by their rank among the ones ever added.
    fn any_msg() -> impl Strategy<Value = Msg> {
        let id = (0usize..8).prop_map(|n| (0..n).fold(Seq::ZERO, |id, _| id.next()));
        let order = prop_oneof![Just(SortOrder::Ascending), Just(SortOrder::Descending)];
        prop_oneof![
            proptest::option::of((0u32..5, 1u32..4))
                .prop_map(|at| Msg::Placed(at.and_then(|(left, width)| range(left, width)))),
            Just(Msg::HeaderToggled),
            (id.clone(), 0u32..5).prop_map(|(id, col)| Msg::ColumnPicked(id, Len::new(col))),
            (id.clone(), order).prop_map(|(id, order)| Msg::OrderPicked(id, order)),
            Just(Msg::AddPressed),
            Just(Msg::AddPressed),
            id.prop_map(Msg::RemovePressed),
            Just(Msg::SortPressed),
            Just(Msg::Dismissed),
        ]
    }

    proptest! {
        /// Whatever happened, the levels stay between one and one per column. Each
        /// has its own number and a column of the range. The sort names each column
        /// once.
        #[test]
        fn an_open_dialog_always_holds_a_sort_of_its_range(
            msgs in proptest::collection::vec(any_msg(), 0..60),
        ) {
            let mut state = State::default();
            let mut place = None;
            for msg in msgs {
                if let Msg::Placed(next) = msg {
                    place = next;
                }
                state.update(msg);
                let Some(range) = place else { continue };
                let width = range.columns().count();
                prop_assert!((1..=width).contains(&state.levels().len()));
                for (at, level) in state.levels().iter().enumerate() {
                    prop_assert!(range.columns().any(|(offset, _)| offset == level.key.col));
                    prop_assert!(state.levels()[..at].iter().all(|other| other.id != level.id));
                }
                let request = sorted(&mut state.clone());
                for (at, key) in request.sort_keys.iter().enumerate() {
                    prop_assert!(request.sort_keys[..at].iter().all(|other| other.col != key.col));
                }
                prop_assert_eq!(request.sort_keys[0], state.levels()[0].key);
            }
        }
    }
}

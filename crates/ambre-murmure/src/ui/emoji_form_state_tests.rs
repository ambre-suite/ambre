use super::*;
use crate::Region;
use crate::ui::emoji::EMOJI;

const THREAD: Option<Picking> = Some(Picking::Composer {
    region: Region::Thread,
});
const CHANNEL: Option<Picking> = Some(Picking::Composer {
    region: Region::Channel,
});

/// A picker open on the composer of the thread, with `query` typed.
fn typed(query: &str) -> State {
    let mut state = State::default();
    state.update(Msg::Placed(THREAD));
    state.update(Msg::Typed(query.into()));
    state
}

#[test]
fn enter_picks_the_first_emoji_the_grid_shows() {
    let mut state = typed("Thumbs");
    assert_eq!(state.matches().len(), 2);
    assert_eq!(
        state.update(Msg::EnterPressed),
        vec![Ask::Pick(Emoji::from("\u{1F44D}"))]
    );
}

#[test]
fn enter_over_an_empty_grid_picks_nothing_and_keeps_the_picker() {
    assert_eq!(typed("no such emoji").update(Msg::EnterPressed), vec![]);
}

#[test]
fn each_opening_starts_on_the_whole_table() {
    for next in [None, CHANNEL] {
        let mut state = typed("rocket");
        state.update(Msg::Placed(next));
        state.update(Msg::Placed(CHANNEL));
        assert_eq!((state.picking(), state.query()), (CHANNEL, ""));
        assert_eq!(state.matches().len(), EMOJI.len());
    }
}

#[test]
fn a_picker_told_again_of_its_place_keeps_the_query() {
    let mut state = typed("rocket");
    state.update(Msg::Placed(THREAD));
    assert_eq!(state.query(), "rocket");
}

#[test]
fn a_dismissed_picker_picks_nothing() {
    assert_eq!(typed("rocket").update(Msg::Dismissed), vec![Ask::Close]);
}

// `proptest` is a host-only dev-dependency (see `Cargo.toml`).
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use super::*;
    use proptest::prelude::*;

    fn any_msg() -> impl Strategy<Value = Msg> {
        prop_oneof![
            prop_oneof![Just(None), Just(THREAD), Just(CHANNEL)].prop_map(Msg::Placed),
            "(rocket|heart|face|[a-z ]{0,3})".prop_map(Msg::Typed),
            Just(Msg::EnterPressed),
            (0..EMOJI.len()).prop_map(|at| Msg::Picked(EMOJI[at].emoji.clone())),
            Just(Msg::Dismissed),
        ]
    }

    proptest! {
        /// Whatever happened, Enter picks the first emoji of the grid. Only a
        /// new place empties the query.
        #[test]
        fn enter_follows_the_grid_and_the_query_follows_the_member(
            msgs in proptest::collection::vec(any_msg(), 0..30),
        ) {
            let mut state = State::default();
            for msg in msgs {
                let before = state.clone();
                let ask = state.update(msg.clone());
                match msg {
                    Msg::Typed(text) => prop_assert_eq!(state.query(), text.as_str()),
                    Msg::Placed(place) if place != before.picking() => {
                        prop_assert_eq!(state.query(), "");
                    }
                    Msg::EnterPressed => {
                        let shown = before.matches();
                        let first: Vec<Ask> =
                            shown.iter().take(1).map(|e| Ask::Pick(e.emoji.clone())).collect();
                        prop_assert_eq!(ask, first);
                        prop_assert_eq!(&state, &before);
                    }
                    _ => prop_assert_eq!(&state, &before),
                }
            }
        }
    }
}

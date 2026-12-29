use super::*;
use proptest::prelude::*;

fn target(visibility: Visibility) -> Target {
    Target {
        channel: Id::from_bytes([7; 16]),
        space: Id::from_bytes([8; 16]),
        visibility,
    }
}

fn product() -> CategoryView {
    CategoryView {
        id: Id::from_bytes([1; 16]),
        name: Validated::<Name>::parse("Product").expect("a name"),
        position: ambre_bus::Rank::FIRST,
    }
}

const FRESH: [u8; 16] = [9; 16];

fn opened(visibility: Visibility, placing: ChannelPlacing) -> State {
    let mut state = State::default();
    let ask = state.update(Msg::Opened {
        target: target(visibility),
        placing,
        held: vec![product()],
    });
    assert_eq!(ask, None);
    state
}

fn submit(state: &mut State) -> Option<Ask> {
    state.update(Msg::Submitted {
        category: Id::from_bytes(FRESH),
    })
}

/// The dialog shows what the channel has, and saves it back unchanged.
#[test]
fn the_dialog_opens_on_what_the_channel_has() {
    let placing = ChannelPlacing {
        topic: Validated::<ChannelTopic>::parse("Reviews").ok(),
        category: Some(product().id),
    };
    let mut state = opened(Visibility::Public, placing.clone());
    assert_eq!(state.topic(), "Reviews");
    assert_eq!(state.pick(), Pick::Held(product().id));
    let ask = submit(&mut state);
    assert_eq!(
        ask,
        Some(Ask::Place {
            target: target(Visibility::Public),
            placing,
            new: None
        })
    );
    assert_eq!(state, State::default(), "the dialog closes");
}

/// A category its space holds no more is none.
#[test]
fn a_category_that_is_gone_reads_as_none() {
    let placing = ChannelPlacing {
        topic: None,
        category: Some(Id::from_bytes([3; 16])),
    };
    assert_eq!(opened(Visibility::Private, placing).pick(), Pick::Outside);
}

/// A new category needs a name, and leaves with the channel in it.
#[test]
fn a_new_category_is_created_with_its_channel_in_it() {
    let mut state = opened(Visibility::Public, ChannelPlacing::default());
    state.update(Msg::Picked(Pick::New));
    assert!(!state.can_submit(), "it has no name");
    assert_eq!(submit(&mut state), None);
    state.update(Msg::CategoryTyped(" Brand ".to_owned()));
    assert!(state.can_submit());
    let Some(Ask::Place { placing, new, .. }) = submit(&mut state) else {
        panic!("a channel to place");
    };
    let (id, name) = new.expect("a category to create");
    assert_eq!((placing.category, name.as_str()), (Some(id), "Brand"));
}

/// `MURMURE-997`: a private channel is offered no new category, whose name the
/// whole space would read.
#[test]
fn a_private_channel_is_offered_no_new_category() {
    let mut state = opened(Visibility::Private, ChannelPlacing::default());
    let held = Pick::Held(product().id);
    assert_eq!(state.choices(), [held, Pick::Outside]);
    state.update(Msg::Picked(Pick::New));
    assert_eq!(state.pick(), Pick::Outside);
    state.update(Msg::Picked(held));
    assert_eq!(state.pick(), held);
}

proptest! {
    /// `MURMURE-999`: a topic past its budget asks nothing, and stays in the
    /// field. Any other topic leaves trimmed, and an empty one clears it.
    #[test]
    fn a_topic_past_the_budget_stays(text in ".{0,300}") {
        let mut state = opened(Visibility::Private, ChannelPlacing::default());
        state.update(Msg::TopicTyped(text.clone()));
        let long = text.trim().chars().count() > ambre_bus::TOPIC_MAX_CHARS;
        prop_assert_eq!(state.is_too_long(), long);
        match submit(&mut state) {
            None => {
                prop_assert!(long);
                prop_assert_eq!(state.topic(), text.as_str());
            }
            Some(Ask::Place { placing, .. }) => {
                let topic = placing.topic.map(Validated::into_string).unwrap_or_default();
                prop_assert_eq!(topic.as_str(), text.trim());
            }
        }
    }
}
